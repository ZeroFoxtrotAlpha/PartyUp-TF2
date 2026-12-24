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
//!    INVITERECENT, STEAMINVITE, NETCHECK, RELAYRESET, HOST (Steam relay), HOSTSTOP, IGN,
//!    PLACE, MARK, VOICE 0/1/2/3, VOLUME, GAIN, THRESHOLD, MIC, SPEAKER, VOICETEST 0/1/2, TALK, AFK,
//!    SONG, JAM, DISCORD)
//! Helper -> game:
//!   READY\t<persona> | ERROR\t<text> | STATE\t<json> | NOTICE\t<text> | CHAT\t<json>
//!   EVENT\t<json> (pings and callouts)
//!   FRIENDS\t<json> | LEVEL\t<microphone level 0-100, 1000 more if it would be sent>
//! The helper exits when the game closes its stdin (the game exited or unloaded the plugin).
#![windows_subsystem = "windows"]

#[path = "../audio.rs"]
mod audio;
#[path = "../net.rs"]
mod net;
#[path = "../overlay.rs"]
mod overlay;
#[path = "../party.rs"]
mod party;
#[path = "../presence.rs"]
mod presence;
#[path = "../steam.rs"]
mod steam;
#[path = "../voice.rs"]
mod voice;

use std::io::{BufRead, Write};
use std::sync::mpsc::{self, TryRecvError};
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

/// Handle to the game process, from "--parent <pid>".
struct ParentWatch(windows_sys::Win32::Foundation::HANDLE);

impl ParentWatch {
    fn gone(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

fn parent_watch(args: &str) -> Option<ParentWatch> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
    let mut words = args.split_whitespace();
    while let Some(w) = words.next() {
        if w == "--parent" {
            let pid: u32 = words.next()?.parse().ok()?;
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
            return if handle.is_null() { None } else { Some(ParentWatch(handle)) };
        }
    }
    None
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
    if let Some(i) = args.iter().position(|a| a == "--invite-window") {
        let lobby = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0);
        std::process::exit(overlay::invite_window(lobby));
    }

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
    party::load_saved(&mut p);

    // Started by a Steam invite while the game was closed.
    let args = args.join(" ");
    if let Some(lobby) = party::parse_lobby_arg(&args) {
        steam.join_lobby(lobby);
    }

    // Leave the party right away if the game dies without closing our stdin (crash, kill).
    let parent = parent_watch(&args);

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

        while let Some(n) = p.notices.pop_front() {
            out.send("NOTICE", &n);
        }
        while let Some(c) = p.chat.pop_front() {
            out.send("CHAT", &c);
        }
        while let Some(e) = p.events.pop_front() {
            out.send("EVENT", &e);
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
