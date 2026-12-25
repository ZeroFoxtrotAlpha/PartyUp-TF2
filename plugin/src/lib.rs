#![allow(non_snake_case)]
//! PartyUp: Steam lobby parties for Northstar.
//!
//! The plugin never loads Steam itself: doing that inside the game process freezes the
//! game's input. It starts the PartyUpSteam helper (bin/PartyUpSteam.exe) and relays
//! the PartyUp_* script functions to it over a pipe. See src/bin/PartyUpSteam.rs.

#[path = "copies.rs"]
mod copies;
mod window;

use parking_lot::Mutex;
use rrplug::prelude::*;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

const QUEUE_CAP: usize = 64;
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
    state: String,
    error: String,
    chat: VecDeque<String>,
    events: VecDeque<String>,
    notices: VecDeque<String>,
    friends: String,
    level: i32,
}

static BRIDGE: Mutex<Bridge> = Mutex::new(Bridge {
    started: false,
    restarts: 0,
    restart_at: None,
    ready_at: None,
    child: None,
    stdin: None,
    ready: false,
    state: String::new(),
    error: String::new(),
    chat: VecDeque::new(),
    events: VecDeque::new(),
    notices: VecDeque::new(),
    friends: String::new(),
    level: 0,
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

/// The Northstar folder this plugin is in: <Northstar>/packages/<PartyUp>/plugins.
fn northstar_dir() -> Option<PathBuf> {
    let dir = plugin_dir()?;
    let packages = dir.ancestors().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("packages")))?;
    packages.parent().map(|p| p.to_path_buf())
}

fn module_loaded(name: &str) -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { !GetModuleHandleW(wide.as_ptr()).is_null() }
}

fn start_helper(b: &mut Bridge) {
    let again = b.restart_at.map(|t| Instant::now() >= t).unwrap_or(false);
    if b.started && !again {
        return;
    }
    b.started = true;
    b.restart_at = None;

    let Some(exe) = plugin_dir().map(|d| d.join("..").join("bin").join("PartyUpSteam.exe")) else {
        b.error = "Couldn't find the PartyUp folder.".into();
        return;
    };
    if !exe.exists() {
        b.error = format!("Missing {}. Reinstall PartyUp.", exe.display());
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
            b.error = format!("Couldn't start the Steam helper: {e}");
            log::error!("{}", b.error);
        }
    }
}

fn read_helper(stdout: std::process::ChildStdout) {
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let (kind, body) = line.split_once('\t').unwrap_or((line.as_str(), ""));
        let mut b = BRIDGE.lock();
        match kind {
            "READY" => {
                b.ready = true;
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
            _ => {}
        }
    }
    let mut b = BRIDGE.lock();
    b.ready = false;
    b.state.clear();
    b.stdin = None;
    let how = b.child.take().and_then(|mut c| c.wait().ok()).map(|s| s.to_string()).unwrap_or_default();
    log::warn!("Steam helper exited ({how})");
    // It ran fine for a good while: that's a new problem, not the same one again.
    if b.ready_at.take().map(|t| t.elapsed() > Duration::from_secs(600)).unwrap_or(false) {
        b.restarts = 0;
    }
    if b.restarts < MAX_RESTARTS {
        b.restarts += 1;
        b.restart_at = Some(Instant::now() + RESTART_WAIT);
        b.error = "Reconnecting to Steam...".into();
        local_notice(&mut b, "PartyUp lost its Steam connection and is reconnecting. If you were in a party, Rejoin Last Party on the Party page gets you back in.");
    } else {
        b.error = "PartyUp lost its Steam connection. Restart the game to reconnect.".into();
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

fn state_has(flag: &str) -> bool {
    BRIDGE.lock().state.contains(flag)
}

pub struct PartyUpPlugin;

impl Plugin for PartyUpPlugin {
    const PLUGIN_INFO: PluginInfo = PluginInfo::new(c"PartyUp", c"PARTYUP  ", c"PARTYUP", PluginContext::CLIENT);

    fn new(_reloaded: bool) -> Self {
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
        window::start();
        Self
    }

    fn runframe(&self, _engine_token: EngineToken) {
        let mut b = BRIDGE.lock();
        start_helper(&mut b);
    }
}

entry!(PartyUpPlugin);

/// JSON snapshot of the party for Squirrel's DecodeJSON.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Status")]
fn partyup_status() -> Result<String, String> {
    let mut b = BRIDGE.lock();
    start_helper(&mut b);
    if b.ready && !b.state.is_empty() {
        return Ok(b.state.clone());
    }
    let error = if !b.error.is_empty() { b.error.clone() } else { "Connecting to Steam...".to_string() };
    Ok(format!("{{\"steam\":false,\"error\":{}}}", json_str(&error)))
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
        "MANAGER" => return Ok(open_manager()),
        // Has to be done before the script goes on.
        "MODCOPIES" => return Ok(northstar_dir().is_some_and(|r2| copies::step_aside(&r2))),
        _ => {}
    }
    Ok(send("CMD", &[name.trim(), &argument]))
}

/// The PartyUp Manager, wherever it was when it was last open. An open one comes to the front.
/// False if it isn't there.
fn open_manager() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide("Software\\ZeroFoxtrotAlpha\\PartyUp").as_ptr(), wide("ManagerPath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) };
    if r != 0 {
        return false;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    if !path.is_absolute() || !path.is_file() || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        return false;
    }
    // Through Explorer, so it's a program of its own: Steam would count one started here as part of
    // the game, and wait for it when you quit.
    let explorer = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("explorer.exe")).unwrap_or_else(|| "explorer.exe".into());
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    match Command::new(explorer).raw_arg(format!("\"{}\"", path.display())).spawn() {
        Ok(_) => true,
        Err(e) => {
            log::warn!("Couldn't open the PartyUp Manager: {e}");
            false
        }
    }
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
/// "fullscreen" to change it, "fit <width> <height>" once the picture has its size. Always answers
/// "<mode> <monitor width> <monitor height> <scaled>".
#[rrplug::sqfunction(VM = "UI", ExportName = "PartyUp_Window")]
fn partyup_window(change: String) -> Result<String, String> {
    let words: Vec<&str> = change.split_whitespace().collect();
    match words[..] {
        [mode @ ("borderless" | "windowed" | "fullscreen")] => window::set(mode),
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
fn image_size(base: usize) -> Option<usize> {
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
const HOST_CONVARS: [&str; 5] = [
    "ns_auth_allow_insecure",
    "ns_report_server_to_masterserver",
    "ns_server_password",
    "ns_server_name",
    "ns_private_match_only_host_can_start",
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
