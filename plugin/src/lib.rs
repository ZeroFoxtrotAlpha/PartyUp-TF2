#![allow(non_snake_case)]
//! PartyUp: Steam lobby parties for Northstar.
//!
//! The plugin never loads Steam itself: doing that inside the game process freezes the
//! game's input. It starts the PartyUpSteam helper (bin/PartyUpSteam.exe) and relays
//! the PartyUp_* script functions to it over a pipe. See src/bin/PartyUpSteam.rs.

#[macro_use]
mod text;
#[path = "copies.rs"]
mod copies;
mod files;
mod gate;
mod log;
mod manager;
mod older;
mod pc;
mod shared;
mod split;
mod window;

use parking_lot::Mutex;
use rrplug::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

const QUEUE_CAP: usize = 64;
/// More than fit in a party, so a member who joins again finds room.
const GUESTS_CAP: usize = 16;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// A helper that stops is started again this many times, after a short wait.
const MAX_RESTARTS: u32 = 3;
const RESTART_WAIT: Duration = Duration::from_secs(3);

struct Bridge {
    started: bool,
    restarts: u32,
    restart_at: Option<Instant>,
    ready_at: Option<Instant>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    ready: bool,
    nonsense: bool,
    state: String,
    error: String,
    chat: VecDeque<String>,
    events: VecDeque<String>,
    notices: VecDeque<String>,
    friends: String,
    level: i32,
    /// While we host: party members' loadouts, by the code their game shows the match.
    guests: VecDeque<(String, String)>,
}

static BRIDGE: Mutex<Bridge> = Mutex::new(Bridge {
    started: false,
    restarts: 0,
    restart_at: None,
    ready_at: None,
    child: None,
    stdin: None,
    ready: false,
    nonsense: false,
    state: String::new(),
    error: String::new(),
    chat: VecDeque::new(),
    events: VecDeque::new(),
    notices: VecDeque::new(),
    friends: String::new(),
    level: 0,
    guests: VecDeque::new(),
});

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn push(q: &mut VecDeque<String>, item: String) {
    if q.len() >= QUEUE_CAP {
        q.pop_front();
    }
    q.push_back(item);
}

fn local_notice(b: &mut Bridge, text: &str) {
    log::info!("{text}");
    push(&mut b.notices, text.to_string());
    push(&mut b.chat, format!("{{\"system\":true,\"name\":\"\",\"msg\":{}}}", json_str(text)));
}

/// Folder that holds PartyUp.dll.
fn plugin_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::LibraryLoader::*;
    unsafe {
        let mut module = std::ptr::null_mut();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if GetModuleHandleExW(flags, plugin_dir as *const u16, &mut module) == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let len = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) as usize;
        PathBuf::from(String::from_utf16_lossy(&buf[..len])).parent().map(|p| p.to_path_buf())
    }
}

/// The Northstar folder this plugin is in.
fn northstar_dir() -> Option<PathBuf> {
    northstar_of(&plugin_dir()?)
}

/// <Northstar>/packages/<PartyUp>/plugins, or <Northstar>/plugins if a mod manager doesn't keep packages.
fn northstar_of(plugins: &Path) -> Option<PathBuf> {
    let named = |p: &Path, name: &str| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let packages = plugins.ancestors().nth(2).filter(|p| named(p, "packages"));
    packages.or(Some(plugins).filter(|p| named(p, "plugins")))?.parent().map(PathBuf::from)
}

/// Where your own match listens: 37015, unless the launch options say something else.
fn game_port() -> u16 {
    static PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *PORT.get_or_init(|| port_in(std::env::args()))
}

fn port_in(args: impl Iterator<Item = String>) -> u16 {
    let mut args = args.skip_while(|a| !a.eq_ignore_ascii_case("-port"));
    args.nth(1).and_then(|p| p.parse().ok()).filter(|p| *p != 0).unwrap_or(37015)
}

fn module_loaded(name: &str) -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { !GetModuleHandleW(wide.as_ptr()).is_null() }
}

fn start_helper(b: &mut Bridge) {
    // Discord, the party, voice chat and Spotify belong to player one's game alone.
    if split::seat::player().is_some() {
        return;
    }
    let again = b.restart_at.map(|t| Instant::now() >= t).unwrap_or(false);
    if b.started && !again {
        return;
    }
    b.started = true;
    b.restart_at = None;

    let Some(exe) = plugin_dir().map(|d| d.join("..").join("bin").join("PartyUpSteam.exe")) else {
        b.error = t!("lib.couldnt_find_the_partyup_folder").into();
        return;
    };
    if !exe.exists() {
        b.error = t!("lib.missing_reinstall_partyup", exe = exe.display());
        log::error!("{}", b.error);
        return;
    }

    let mut cmd = Command::new(&exe);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    // Lets the helper notice if the game dies without closing the pipe.
    cmd.arg("--parent").arg(std::process::id().to_string());
    cmd.env("PARTYUP_GAME_PORT", game_port().to_string());
    // Discord only shows one game, so it has to know whether Northstar's own status is running.
    if module_loaded("DiscordRPC.dll") {
        cmd.arg("--northstar-discord");
    }
    // Hand over a lobby from a Steam invite that launched the game. Only once: after that, going
    // back to a party is up to the player.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "+connect_lobby" || a == "+partyup_lobby").filter(|_| !again) {
        if let Some(lobby) = args.get(i + 1) {
            cmd.arg("+partyup_lobby").arg(lobby);
        }
    }

    gate::keep_ports();
    match cmd.spawn() {
        Ok(mut child) => {
            b.stdin = child.stdin.take();
            let stdout = child.stdout.take();
            b.child = Some(child);
            log::info!("Started Steam helper");
            if let Some(stdout) = stdout {
                std::thread::spawn(move || read_helper(stdout));
            }
        }
        Err(e) => {
            b.error = t!("lib.couldnt_start_the_steam_helper", e);
            log::error!("{}", b.error);
        }
    }
}

/// Anything a script reads as JSON has to be a whole object: a script stops at the first mistake in
/// one, and the menus start over, again and again.
fn whole(body: &str) -> bool {
    body.starts_with('{') && serde_json::from_str::<serde::de::IgnoredAny>(body).is_ok()
}

fn read_helper(stdout: std::process::ChildStdout) {
    for line in BufReader::new(stdout).split(b'\n') {
        let Ok(line) = line else { break };
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end_matches('\r');
        let (kind, body) = line.split_once('\t').unwrap_or((line, ""));
        let mut b = BRIDGE.lock();
        if matches!(kind, "STATE" | "CHAT" | "EVENT" | "FRIENDS") && !whole(body) {
            if kind == "STATE" {
                b.state.clear();
                b.error = t!("lib.partyups_steam_helper_is_damaged").into();
            }
            if !b.nonsense {
                b.nonsense = true;
                log::error!("The Steam helper sent a {kind} line that isn't valid");
            }
            continue;
        }
        match kind {
            "READY" => {
                b.ready = true;
                HELPERS.fetch_add(1, Ordering::Relaxed);
                b.ready_at = Some(Instant::now());
                b.error.clear();
                log::info!("Steam ready as {body}");
            }
            "ERROR" => {
                b.error = body.to_string();
                log::error!("{body}");
            }
            "STATE" => b.state = body.to_string(),
            "NOTICE" => {
                log::info!("{body}");
                push(&mut b.notices, body.to_string());
            }
            "CHAT" => push(&mut b.chat, body.to_string()),
            "EVENT" => push(&mut b.events, body.to_string()),
            "FRIENDS" => b.friends = body.to_string(),
            "LOG" => log::info!("{body}"),
            "LEVEL" => b.level = body.trim().parse().unwrap_or(0),
            "MEMBER" => match body.split_once(' ') {
                Some((code, loadouts)) => {
                    b.guests.retain(|(c, _)| c != code);
                    if b.guests.len() >= GUESTS_CAP {
                        b.guests.pop_front();
                    }
                    b.guests.push_back((code.to_string(), loadouts.to_string()));
                }
                None => b.guests.clear(),
            },
            "SEAT" => {
                drop(b); // the couch asks for the helper's state itself
                split::remove(body.trim());
            }
            _ => {}
        }
    }
    let mut b = BRIDGE.lock();
    b.ready = false;
    b.state.clear();
    b.stdin = None;
    b.guests.clear();
    let how = b
        .child
        .take()
        .and_then(|mut c| {
            let _ = c.kill(); // or waiting for one that only closed its output would never end
            c.wait().ok()
        })
        .map(|s| s.to_string())
        .unwrap_or_default();
    log::warn!("Steam helper exited ({how})");
    // It ran fine for a good while: that's a new problem, not the same one again.
    if b.ready_at.take().map(|t| t.elapsed() > Duration::from_secs(600)).unwrap_or(false) {
        b.restarts = 0;
    }
    if b.restarts < MAX_RESTARTS {
        b.restarts += 1;
        b.restart_at = Some(Instant::now() + RESTART_WAIT);
        b.error = t!("lib.reconnecting_to_steam").into();
        local_notice(&mut b, t!("lib.partyup_lost_its_steam_connection"));
    } else {
        b.error = t!("lib.partyup_lost_its_steam_connection_restart_the_game_to").into();
    }
}

/// Sends one command line to the helper. False if it isn't running.
fn send(command: &str, args: &[&str]) -> bool {
    let mut b = BRIDGE.lock();
    start_helper(&mut b);
    if !b.ready {
        return false;
    }
    let mut line = command.to_string();
    for a in args {
        line.push('\t');
        line.push_str(&a.replace(['\r', '\n', '\t'], " "));
    }
    line.push('\n');
    let ok = b.stdin.as_mut().map(|s| s.write_all(line.as_bytes()).and_then(|_| s.flush()).is_ok()).unwrap_or(false);
    if !ok {
        b.stdin = None;
    }
    ok
}

/// How often the helper has started. It knows nothing then.
pub static HELPERS: AtomicU32 = AtomicU32::new(0);

/// One of the helper's own commands. False if it isn't running.
pub fn to_helper(name: &str, arg: &str) -> bool {
    send("CMD", &[name, arg])
}

pub fn party_state() -> String {
    BRIDGE.lock().state.clone()
}

fn state_has(flag: &str) -> bool {
    BRIDGE.lock().state.contains(flag)
}

/// There's a newer PartyUp next to this one, so this one does nothing.
static OLDER: AtomicBool = AtomicBool::new(false);

pub struct PartyUpPlugin;

impl Plugin for PartyUpPlugin {
    const PLUGIN_INFO: PluginInfo = PluginInfo::new(c"PartyUp", c"PARTYUP  ", c"PARTYUP", PluginContext::CLIENT);

    fn new(_reloaded: bool) -> Self {
        log::begin();
        std::panic::set_hook(Box::new(|p| log::error!("something broke inside PartyUp: {p}")));
        // Before anything else, and before the mods are loaded. Hidden copies share your own game's.
        if let Some(own) = plugin_dir().filter(|_| split::seat::player().is_none()).and_then(|d| d.parent().map(PathBuf::from)) {
            match older::put_away(&own) {
                older::Here::Older => {
                    log::info!("There's a newer PartyUp in this Northstar folder, so this one does nothing.");
                    OLDER.store(true, Ordering::Relaxed);
                    return Self;
                }
                older::Here::Newest(gone) if !gone.is_empty() => {
                    let old = gone.join(", ");
                    local_notice(&mut BRIDGE.lock(), &t!("lib.an_older_partyup_was_there", old));
                }
                _ => {}
            }
        }
        split::begin();
        register_sq_functions(partyup_status);
        register_sq_functions(partyup_create);
        register_sq_functions(partyup_leave);
        register_sq_functions(partyup_command);
        register_sq_functions(partyup_request_friends);
        register_sq_functions(partyup_get_friends);
        register_sq_functions(partyup_invite_user);
        register_sq_functions(partyup_accept);
        register_sq_functions(partyup_set_server);
        register_sq_functions(partyup_say);
        register_sq_functions(partyup_poll_chat);
        register_sq_functions(partyup_poll_event);
        register_sq_functions(partyup_poll_notice);
        register_sq_functions(partyup_mic_level);
        register_sq_functions(partyup_local_notice);
        register_sq_functions(partyup_set_server_convar);
        register_sq_functions(partyup_get_server_convar);
        register_sq_functions(partyup_window);
        register_sq_functions(partyup_own_server);
        register_sq_functions(partyup_keep);
        register_sq_functions(partyup_kept);
        register_sq_functions(partyup_member_loadouts);
        register_sq_functions(partyup_shared);
        register_sq_functions(partyup_couch);
        register_sq_functions(partyup_proton);
        register_sq_functions(partyup_split);
        register_sq_functions(partyup_can_split);
        register_sq_functions(partyup_only_the_party);
        // A hidden copy for split screen uses what your own game has checked, and has no window to look after.
        if split::seat::player().is_some() {
            return Self;
        }
        if let Some(mods) = plugin_dir().map(|d| d.join("..").join("mods")) {
            match files::repair(&mods) {
                0 => {}
                1 => local_notice(&mut BRIDGE.lock(), t!("lib.1_of_partyups_files_was")),
                n => local_notice(&mut BRIDGE.lock(), &t!("lib.of_partyups_files_were_damaged", n)),
            }
        }
        window::start();
        Self
    }

    fn on_dll_load(&self, _engine: Option<&EngineData>, library: &DLLPointer, _engine_token: EngineToken) {
        if OLDER.load(Ordering::Relaxed) {
            return;
        }
        let name = match library.which_dll() {
            WhichDll::Engine => "engine.dll",
            WhichDll::Client => "client.dll",
            WhichDll::Server => "server.dll",
            WhichDll::Other(name) => name,
        };
        split::seat::loaded(name, library.get_dll_ptr() as usize);
    }

    fn on_sqvm_destroyed(&self, vm: &CSquirrelVMHandle, _engine_token: EngineToken) {
        if vm.get_context() == ScriptContext::UI && !OLDER.load(Ordering::Relaxed) {
            split::menus_gone();
        }
    }

    fn runframe(&self, _engine_token: EngineToken) {
        log::pass_on();
        if OLDER.load(Ordering::Relaxed) {
            return;
        }
        let mut b = BRIDGE.lock();
        start_helper(&mut b);
    }
}

entry!(PartyUpPlugin);

/// JSON snapshot of the party for Squirrel's DecodeJSON.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Status")]
fn partyup_status() -> Result<String, String> {
    if let Some(s) = split::status() {
        return Ok(s);
    }
    let mut b = BRIDGE.lock();
    start_helper(&mut b);
    if b.ready && !b.state.is_empty() {
        return Ok(b.state.clone());
    }
    // Normal for the first moments, so the menus don't report it.
    let connecting = b.error.is_empty();
    let error = if connecting { t!("lib.connecting_to_steam").to_string() } else { b.error.clone() };
    Ok(format!("{{\"steam\":false,\"connecting\":{connecting},\"error\":{}}}", json_str(&error)))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Create")]
fn partyup_create() -> Result<bool, String> {
    Ok(!state_has("\"inParty\":true") && send("CREATE", &[]))
}

/// Asks Steam for the friends list; PartyUp_GetFriends returns it once it arrives.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_RequestFriends")]
fn partyup_request_friends() -> Result<bool, String> {
    BRIDGE.lock().friends.clear();
    Ok(send("FRIENDS", &[]))
}

/// Friends list JSON ({"friends":[{id,name,state,tf2,game,inParty}]}), or "" while loading.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_GetFriends")]
fn partyup_get_friends() -> Result<String, String> {
    Ok(BRIDGE.lock().friends.clone())
}

/// Invites one friend by Steam ID (as text), starting a party first if needed.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_InviteUser")]
fn partyup_invite_user(steam_id: String) -> Result<bool, String> {
    Ok(steam_id.trim().parse::<u64>().is_ok() && send("INVITEUSER", &[steam_id.trim()]))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Leave")]
fn partyup_leave() -> Result<(), String> {
    send("LEAVE", &[]);
    Ok(())
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_AcceptInvite")]
fn partyup_accept() -> Result<bool, String> {
    Ok(!state_has("\"invite\":\"\"") && send("ACCEPT", &[]))
}

/// Leader only: publishes the server the party should follow ("" = none).
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_SetServer")]
fn partyup_set_server(server: String, password: String) -> Result<bool, String> {
    Ok(state_has("\"leader\":true") && send("SERVER", &[&server, &password]))
}

/// Party commands that need no reply (listed in src/bin/PartyUpSteam.rs). Results come back as notices.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Command")]
fn partyup_command(name: String, argument: String) -> Result<bool, String> {
    match name.trim() {
        // Works without Steam, too, so it doesn't go through the helper.
        "MANAGER" => return Ok(manager::open()),
        "MANAGERHERE" => return Ok(manager::here()),
        "MANAGERUPDATES" => return Ok(manager::updates()),
        // Has to be done before the script goes on.
        "MODCOPIES" => return Ok(northstar_dir().is_some_and(|r2| copies::step_aside(&r2))),
        _ => {}
    }
    Ok(send("CMD", &[name.trim(), &argument]))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Say")]
fn partyup_say(message: String) -> Result<bool, String> {
    Ok(state_has("\"inParty\":true") && !message.trim().is_empty() && send("SAY", &[&message]))
}

/// Next party chat line as JSON, or "" when empty. Polled by the CLIENT vm.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_PollChat")]
fn partyup_poll_chat() -> Result<String, String> {
    Ok(BRIDGE.lock().chat.pop_front().unwrap_or_default())
}

/// Next party ping or callout as JSON, or "" when empty. Polled by the CLIENT vm.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_PollEvent")]
fn partyup_poll_event() -> Result<String, String> {
    Ok(BRIDGE.lock().events.pop_front().unwrap_or_default())
}

/// Next party notice as plain text, or "" when empty. Polled by the UI vm.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_PollNotice")]
fn partyup_poll_notice() -> Result<String, String> {
    Ok(BRIDGE.lock().notices.pop_front().unwrap_or_default())
}

/// The microphone's level while the Voice Chat page is open: 0 to 100, and 1000 more if it's loud
/// enough to be sent.
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_MicLevel")]
fn partyup_mic_level() -> Result<i32, String> {
    Ok(BRIDGE.lock().level)
}

/// Lets scripts post a party notice (shown in console and in game chat).
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_LocalNotice")]
fn partyup_local_notice(text: String) -> Result<(), String> {
    local_notice(&mut BRIDGE.lock(), &text);
    Ok(())
}

/// The display mode the game doesn't offer itself (see window.rs): "borderless", "windowed" or
/// "fullscreen" to change it, "fit <width> <height>" once the picture has its size, "loaded" once the
/// main menu is there. Always answers
/// "<mode> <monitor width> <monitor height> <scaled>".
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Window")]
fn partyup_window(change: String) -> Result<String, String> {
    let words: Vec<&str> = change.split_whitespace().collect();
    match words[..] {
        [mode @ ("borderless" | "windowed" | "fullscreen")] => window::set(mode),
        ["loaded"] => window::loaded(),
        ["fit", w, h] => window::fit(w.parse().unwrap_or(0), h.parse().unwrap_or(0)),
        _ => {}
    }
    Ok(window::status())
}

/// Is the server you're on, or that's just starting, one that runs on this PC? The lobby is, too.
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_OwnServer")]
fn partyup_own_server() -> Result<bool, String> {
    Ok(own_server())
}

/// Texts the menu scripts keep here, because loading mods starts them over.
static KEPT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
const KEPT_NAMES: [&str; 3] = ["loadouts", "pending", "server"];
const KEPT_BYTES: usize = 64 * 1024;

#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Keep")]
fn partyup_keep(name: String, text: String) -> Result<bool, String> {
    let fits = KEPT_NAMES.contains(&name.as_str()) && text.len() <= KEPT_BYTES;
    if fits && name == "loadouts" {
        split::seat::keep_loadouts(&text);
    }
    if fits {
        KEPT.lock().get_or_insert_with(HashMap::new).insert(name, text);
    }
    Ok(fits)
}

#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Kept")]
fn partyup_kept(name: String) -> Result<String, String> {
    if let Some(seat) = split::seat::mine().filter(|_| name == "loadouts") {
        return Ok(seat.loadouts.get());
    }
    Ok(kept(&name))
}

fn kept(name: &str) -> String {
    KEPT.lock().as_ref().and_then(|k| k.get(name).cloned()).unwrap_or_default()
}

/// One of the settings the PartyUp Manager has, too (see shared.rs). With a value, it's changed first.
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Shared")]
fn partyup_shared(name: String, value: String) -> Result<String, String> {
    if !value.is_empty() {
        shared::set(&name, &value);
    }
    Ok(shared::get(&name))
}

/// Are you on a Steam Deck, or in Steam's Game Mode?
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Couch")]
fn partyup_couch() -> Result<bool, String> {
    Ok(shared::couch())
}

#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Proton")]
fn partyup_proton() -> Result<bool, String> {
    Ok(shared::proton())
}

/// Split screen (see split/mod.rs): a few words in, JSON out.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Split")]
fn partyup_split(words: String) -> Result<String, String> {
    Ok(split::ask(&words))
}

/// For the match we host: the loadouts of the party member who shows this code, or "".
#[rrplug::sqfunction(VM = "SERVER", ExportName = "PartyUp_MemberLoadouts")]
fn partyup_member_loadouts(code: String) -> Result<String, String> {
    if let Some(l) = split::loadouts(&code).filter(|_| !code.is_empty()) {
        return Ok(l);
    }
    Ok(BRIDGE.lock().guests.iter().find(|(c, _)| !code.is_empty() && *c == code).map(|(_, l)| l.clone()).unwrap_or_default())
}

/// Where the engine keeps the state of a server it runs itself: 0 when there's none, then loading,
/// running and paused. Northstar reads the same place, for the only version of the game it runs on.
const SERVER_STATE: usize = 0x12A5_3D48;

fn own_server() -> bool {
    use std::sync::OnceLock;
    static STATE: OnceLock<Option<usize>> = OnceLock::new();
    let find = || {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        let name: Vec<u16> = "engine.dll".encode_utf16().chain([0]).collect();
        let base = unsafe { GetModuleHandleW(name.as_ptr()) } as usize;
        let size = image_size(base)?;
        (SERVER_STATE + 4 <= size).then_some(base + SERVER_STATE)
    };
    match STATE.get_or_init(find) {
        Some(at) => (1..=3).contains(&unsafe { std::ptr::read_volatile(*at as *const i32) }),
        None => false,
    }
}

/// How much memory a loaded program file takes, from its own header.
pub(crate) fn image_size(base: usize) -> Option<usize> {
    if base == 0 {
        return None;
    }
    unsafe {
        let read = |at: usize| std::ptr::read_unaligned((base + at) as *const u32) as usize;
        if read(0) & 0xFFFF != 0x5A4D {
            return None;
        }
        let pe = read(0x3C);
        (read(pe) == 0x4550).then(|| read(pe + 0x50))
    }
}

/// The server settings PartyUp may change while hosting a private match.
const HOST_CONVARS: [&str; 6] = [
    "ns_auth_allow_insecure",
    "ns_report_server_to_masterserver",
    "ns_server_password",
    "ns_server_name",
    "ns_private_match_only_host_can_start",
    "idleKick_enable",
];

/// Sets one of the hosting server settings directly in the engine. A console command from
/// the menu scripts is sent to the running lobby server instead, so it never took effect.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_SetServerConVar")]
fn partyup_set_server_convar(name: String, value: String) -> Result<bool, String> {
    if !HOST_CONVARS.contains(&name.as_str()) {
        return Ok(false);
    }
    // Squirrel functions run on the engine thread.
    let token = unsafe { rrplug::high::engine::EngineToken::new_unchecked() };
    match rrplug::high::engine::convars::ConVarStruct::find_convar_by_name(&name, token) {
        Ok(cvar) => {
            cvar.set_value_string(&value, token);
            log::info!("{name} set for hosting");
            Ok(true)
        }
        Err(_) => {
            log::warn!("{name} not found");
            Ok(false)
        }
    }
}

/// While sign-in is off for your party: nobody else gets into your match. False if that can't be done.
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_OnlyTheParty")]
fn partyup_only_the_party(on: bool) -> Result<bool, String> {
    Ok(gate::shut(on))
}

/// Can this game split its screen at all?
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_CanSplit")]
fn partyup_can_split() -> Result<bool, String> {
    Ok(split::possible())
}

/// Reads one of the hosting server settings (for diagnostics).
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_GetServerConVar")]
fn partyup_get_server_convar(name: String) -> Result<String, String> {
    if !HOST_CONVARS.contains(&name.as_str()) {
        return Ok(String::new());
    }
    let token = unsafe { rrplug::high::engine::EngineToken::new_unchecked() };
    Ok(rrplug::high::engine::convars::ConVarStruct::find_convar_by_name(&name, token)
        .map(|c| c.get_value_string())
        .unwrap_or_else(|_| "?".into()))
}
