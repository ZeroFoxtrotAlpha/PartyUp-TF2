//! PartyUpSteam: holds the Steam connection outside the game.
//!
//! Connecting Steam inside Titanfall 2's own process freezes the game's input, so the
//! PartyUp plugin starts this helper instead and talks to it over stdin/stdout.
//!
//! Game -> helper (one command per line, fields separated by tabs):
//!   CREATE | LEAVE | ACCEPT | SERVER\t<name>\t<password> | SAY\t<text>
//!   FRIENDS | INVITEUSER\t<steamid> | CMD\t<name>\t<argument>
//!   (CMD names: LEAD, READY, KICK, NAME, MUTE, UNMUTE, MUTELIST, BLOCK, UNBLOCK, BLOCKLIST,
//!    FAV, UNFAV, FAVLIST, DND 0/1/2, STREAMER, PRIVATE, SERVERID, REJOIN, UNREADY, WAIT,
//!    INVITERECENT, STEAMINVITE, KEYBOARD, NETCHECK, RELAYRESET, HOST (Steam relay), HOSTSTOP, IGN,
//!    PLACE, MARK, VOICE 0/1/2/3, VOLUME, GAIN, THRESHOLD, MIC, SPEAKER, VOICETEST 0/1/2, TALK, AFK,
//!    SONG, JAM, DISCORD, NEEDS, MODLIST, SYNC, SYNCCANCEL, MODSWITCHED,
//!    OUTPUTS, OUTPUT (the game's own speakers), DISCORDONLY, LETIN, LOADOUT)
//! Helper -> game:
//!   READY\t<persona> | ERROR\t<text> | STATE\t<json> | NOTICE\t<text> | CHAT\t<json>
//!   EVENT\t<json> (pings and callouts)
//!   MEMBER\t<code> <loadouts> (someone on their way into the match we host; empty: forget them all)
//!   SEAT\t<player> (the party leader removed this player from our couch)
//!   LOG\t<text> (for the game's log only)
//!   FRIENDS\t<json> | LEVEL\t<microphone level 0-100, 1000 more if it would be sent>
//! The helper exits when the game closes its stdin (the game exited or unloaded the plugin).
#![windows_subsystem = "windows"]

#[macro_use]
#[path = "../text.rs"]
mod text;
#[path = "../audio.rs"]
mod audio;
#[path = "../copies.rs"]
mod copies;
#[path = "../split/folders.rs"]
mod folders;
#[path = "../outside.rs"]
mod outside;
#[path = "../loadouts.rs"]
mod loadouts;
#[path = "../mods.rs"]
mod mods;
#[path = "../net.rs"]
mod net;
#[path = "../output.rs"]
mod output;
#[path = "../overlay.rs"]
mod overlay;
#[path = "../party.rs"]
mod party;
#[path = "../presence.rs"]
mod presence;
#[path = "../seats.rs"]
mod seats;
#[path = "../steam.rs"]
mod steam;
#[path = "../voice.rs"]
mod voice;

// What it shares with the plugin says `crate::log`: there, that's src/log.rs.
extern crate log;

use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

fn clean(text: &str) -> String {
    text.replace(['\r', '\n', '\t'], " ")
}

struct Out(std::io::Stdout);

impl Out {
    fn send(&mut self, kind: &str, body: &str) -> bool {
        let mut lock = self.0.lock();
        writeln!(lock, "{kind}\t{}", clean(body)).and_then(|_| lock.flush()).is_ok()
    }
}

/// Log lines on their way to the game's log.
struct Log;

static LOG: Log = Log;
static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

impl log::Log for Log {
    fn enabled(&self, about: &log::Metadata) -> bool {
        // Not the libraries' own.
        about.target().starts_with("PartyUpSteam")
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            if let Ok(mut lines) = LINES.lock() {
                if lines.len() < 200 {
                    lines.push_back(record.args().to_string());
                }
            }
        }
    }
    fn flush(&self) {}
}

/// Handle to the game process, from "--parent <pid>".
struct ParentWatch(windows_sys::Win32::Foundation::HANDLE);

impl ParentWatch {
    fn gone(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

fn parent_watch(pid: u32) -> Option<ParentWatch> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    (pid != 0 && !handle.is_null()).then_some(ParentWatch(handle))
}

/// The state without the "relayStats" text.
fn without_stats(state: &str) -> String {
    const KEY: &str = "\"relayStats\":\"";
    let Some(at) = state.find(KEY).map(|i| i + KEY.len()) else { return state.to_string() };
    let end = state[at..].find('"').map(|i| at + i).unwrap_or(at);
    format!("{}{}", &state[..at], &state[end..])
}

fn main() {
    // Steam's own invite window runs as a second copy of this program (see overlay.rs).
    let args: Vec<String> = std::env::args().collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    if let Some(i) = args.iter().position(|a| a == "--invite-window") {
        let lobby = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0);
        std::process::exit(overlay::invite_window(lobby));
    }
    // So does changing the game's speakers (see output.rs).
    let game: u32 = after("--parent").parse().unwrap_or(0);
    if let Ok(pid) = after("--game-output").parse() {
        std::process::exit(output::main(pid, args.last().map(|a| a.as_str()).unwrap_or("?")));
    }
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }

    // The game may have crashed in split screen the last time, or been removed from the outside.
    let r2 = mods::packages_root().ok();
    let tidy = |wait| r2.as_ref().is_none_or(|r2| folders::tidy(r2, wait));
    tidy(Duration::ZERO);
    helper(args, game);
    // The game is closed. Its hidden copies close with it, and what they used goes, too.
    tidy(Duration::from_secs(20));
}

/// Until the game is closed.
fn helper(args: Vec<String>, game: u32) {
    let mut out = Out(std::io::stdout());

    // Commands arrive on a reader thread so the Steam loop never blocks.
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        return;
                    }
                }
                Err(_) => return,
            }
        }
        // EOF: dropping tx tells the main loop the game is gone.
    });

    // Steam can be started, or finish signing in, after the game: keep trying.
    let mut told = String::new();
    let steam = loop {
        match steam::Steam::init() {
            Ok(s) => break s,
            Err(e) => {
                if e != told && !out.send("ERROR", &e) {
                    return;
                }
                told = e;
            }
        }
        let next = Instant::now() + Duration::from_secs(5);
        while let Some(left) = next.checked_duration_since(Instant::now()) {
            // Whatever the game asks for meanwhile can't be done. It says everything again later.
            match rx.recv_timeout(left) {
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    };
    out.send("READY", &steam.my_name());

    let mut p = party::Party::default();
    p.game = game;
    p.discord.alone = !args.iter().any(|a| a == "--northstar-discord");
    party::load_saved(&mut p);

    // Started by a Steam invite while the game was closed.
    let args = args.join(" ");
    if let Some(lobby) = party::parse_lobby_arg(&args) {
        party::join(&steam, &mut p, lobby, None);
    }

    // Leave the party right away if the game dies without closing our stdin (crash, kill).
    let parent = parent_watch(game);

    let mut last_state = String::new();
    let mut last_key = String::new();
    let mut sent_at = Instant::now();
    let mut last_level = None;
    loop {
        if parent.as_ref().map(|w| w.gone()).unwrap_or(false) {
            party::leave(&steam, &mut p);
            return;
        }
        steam.dispatch(|s, id, data| party::on_callback(s, &mut p, id, data));

        loop {
            match rx.try_recv() {
                Ok(line) => {
                    let mut fields = line.split('\t');
                    match fields.next().unwrap_or("") {
                        "CREATE" => party::create(&steam, &mut p),
                        "LEAVE" => party::leave_cmd(&steam, &mut p),
                        "ACCEPT" => party::accept(&steam, &mut p),
                        "SERVER" => {
                            let server = fields.next().unwrap_or("");
                            let password = fields.next().unwrap_or("");
                            party::set_server(&steam, &mut p, server, password);
                        }
                        "SAY" => party::say(&steam, &mut p, fields.next().unwrap_or("")),
                        "FRIENDS" => {
                            out.send("FRIENDS", &party::friends_json(&steam, &mut p));
                        }
                        "CMD" => {
                            let name = fields.next().unwrap_or("").to_string();
                            let arg = fields.next().unwrap_or("").to_string();
                            party::command(&steam, &mut p, &name, &arg);
                        }
                        "INVITEUSER" => {
                            let user = fields.next().unwrap_or("").trim().parse::<u64>().unwrap_or(0);
                            party::invite_user(&steam, &mut p, user);
                        }
                        _ => {}
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    party::leave(&steam, &mut p);
                    return;
                }
            }
        }

        party::tick(&steam, &mut p);

        let lines: Vec<String> = LINES.lock().map(|mut l| l.drain(..).collect()).unwrap_or_default();
        for l in lines {
            out.send("LOG", &l);
        }
        while let Some(n) = p.notices.pop_front() {
            out.send("NOTICE", &n);
        }
        while let Some(c) = p.chat.pop_front() {
            out.send("CHAT", &c);
        }
        while let Some(e) = p.events.pop_front() {
            out.send("EVENT", &e);
        }
        while let Some(m) = p.guests.pop_front() {
            out.send("MEMBER", &m);
        }
        while let Some(player) = p.stand_up.pop_front() {
            out.send("SEAT", &player.to_string());
        }

        // For the Voice Chat page's meter. On its own, so the state isn't sent again for it.
        let level = p.voice.level();
        if level != last_level {
            if let Some((l, open)) = level {
                out.send("LEVEL", &(l + if open { 1000 } else { 0 }).to_string());
            }
            last_level = level;
        }

        // The relay's packet counts change on every pass during a match. On their own they're
        // only worth sending once a second, so the game isn't handed the whole state 20 times.
        let state = party::status_json(&steam, &p);
        let key = without_stats(&state);
        if key != last_key || (state != last_state && sent_at.elapsed() >= Duration::from_secs(1)) {
            if !out.send("STATE", &state) {
                // Game closed the pipe.
                party::leave(&steam, &mut p);
                return;
            }
            last_key = key;
            last_state = state;
            sent_at = Instant::now();
        }

        // Voice chat and the relay have their own threads; everything here is fine at 50 ms.
        std::thread::sleep(Duration::from_millis(50));
    }
}
