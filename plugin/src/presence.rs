//! What this PC is up to, for the party (helper only): away from the keyboard, the Spotify song,
//! and Discord's "playing" status with a join button.

use std::ffi::c_void;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};

// ---------------------------------------------------------------- away from the keyboard

/// Seconds since the last key press, mouse move or controller input on this PC.
pub struct Idle {
    pad_state: Option<unsafe extern "system" fn(u32, *mut [u32; 4]) -> u32>,
    packets: [u32; 4],
    pad_at: Instant,
}

impl Default for Idle {
    fn default() -> Idle {
        // XInputGetState, loaded by hand so a PC without it still runs the helper.
        let pad_state = unsafe {
            let lib = LoadLibraryA(b"xinput1_4.dll\0".as_ptr());
            if lib.is_null() { None } else { GetProcAddress(lib, b"XInputGetState\0".as_ptr()).map(|f| std::mem::transmute(f)) }
        };
        Idle { pad_state, packets: [0; 4], pad_at: Instant::now() }
    }
}

impl Idle {
    pub fn seconds(&mut self) -> u64 {
        if let Some(get) = self.pad_state {
            for i in 0..4 {
                // XINPUT_STATE: a packet number that changes with any input, then the pad (12 bytes).
                let mut state = [0u32; 4];
                if unsafe { get(i as u32, &mut state) } == 0 && state[0] != self.packets[i] {
                    self.packets[i] = state[0];
                    self.pad_at = Instant::now();
                }
            }
        }
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let keys = if unsafe { GetLastInputInfo(&mut info) } != 0 { unsafe { GetTickCount() }.wrapping_sub(info.dwTime) as u64 / 1000 } else { 0 };
        keys.min(self.pad_at.elapsed().as_secs())
    }
}

// ---------------------------------------------------------------- Spotify

/// "Artist - Song" from the Spotify app's window title, or "" when it's paused or closed.
/// The title is all PartyUp reads: no Spotify sign-in, no account access.
pub fn spotify_song() -> String {
    if crate::outside::proton() {
        return tidy(&crate::outside::song());
    }
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let out = &mut *(out as *mut String);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        let title = String::from_utf16_lossy(&buf[..n]);
        if !title.contains(" - ") {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if process_name(pid).eq_ignore_ascii_case("spotify.exe") {
            *out = title;
            return 0;
        }
        1
    }
    let mut song = String::new();
    unsafe { EnumWindows(Some(each), &mut song as *mut String as LPARAM) };
    tidy(&song)
}

fn tidy(song: &str) -> String {
    song.chars().filter(|c| !c.is_control()).take(80).collect()
}

fn process_name(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().unwrap_or("").to_string()
    }
}

/// The Jam link in whatever was copied last. Only looked at when the player clicks Share Spotify Jam.
pub fn copied_jam_link() -> Option<String> {
    jam_link_in(&copied_text()?)
}

/// Spotify copies some links with a line of text around them.
fn jam_link_in(text: &str) -> Option<String> {
    text.split_whitespace().take(60).find_map(jam_link)
}

fn copied_text() -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        // Another program can be holding the clipboard for a moment.
        let open = (0..5).any(|i| {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(10));
            }
            OpenClipboard(std::ptr::null_mut()) != 0
        });
        if !open {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let mut text = None;
        if !handle.is_null() {
            let start = GlobalLock(handle as _) as *const u16;
            if !start.is_null() {
                let most = (GlobalSize(handle as _) / 2).min(4096);
                let all = std::slice::from_raw_parts(start, most);
                let end = all.iter().position(|c| *c == 0).unwrap_or(most);
                text = Some(String::from_utf16_lossy(&all[..end]));
                GlobalUnlock(handle as _);
            }
        }
        CloseClipboard();
        text
    }
}

/// A Spotify Jam link, and nothing else: it's opened in people's browsers.
pub fn jam_link(text: &str) -> Option<String> {
    let t = text.trim();
    let ok = ["https://spotify.link/", "https://open.spotify.com/"].iter().any(|p| t.len() > p.len() && t.starts_with(p));
    let not_jam = ["/track/", "/album/", "/artist/", "/playlist/", "/episode/", "/show/", "/user/"].iter().any(|p| t.contains(p));
    let clean = !not_jam && t.len() <= 200 && t.chars().all(|c| c.is_ascii_alphanumeric() || "/:.?=&-_%".contains(c));
    (ok && clean).then(|| t.to_string())
}

// ---------------------------------------------------------------- Discord

/// Northstar's own Discord status is this plugin of its. Northstar only loads files that end in
/// ".dll", so under the other name it stays where it is and does nothing.
const NORTHSTAR_ON: &str = "DiscordRPC.dll";
const NORTHSTAR_OFF: &str = "DiscordRPC.dll.off";

/// Turns Northstar's own status off or back on, from the next time the game starts. True if that
/// changed anything. `r2` is the Northstar folder.
pub fn northstar_status(r2: &std::path::Path, on: bool) -> std::io::Result<bool> {
    let (a, b) = (r2.join("plugins").join(NORTHSTAR_ON), r2.join("plugins").join(NORTHSTAR_OFF));
    // Turning it off again after a Northstar update replaces the older copy. Turning it on never
    // touches one that's there already.
    let (from, to) = if on { (b, a) } else { (a, b) };
    if !from.is_file() || (on && to.exists()) {
        return Ok(false);
    }
    std::fs::rename(from, to).map(|_| true)
}

/// The kinds of status Discord knows. It shows only one game at a time, and Northstar's own status
/// is one ("Playing Titanfall 2 Northstar"), so the party would be hidden behind it. The other kind
/// is shown next to it, and first: "Competing in PartyUp Northstar".
const PLAYING: u32 = 0;
const COMPETING: u32 = 5;

/// What Discord should show.
#[derive(Clone, PartialEq, Default)]
pub struct Activity {
    /// "Attrition on Kodai", "In the Lobby".
    pub place: String,
    /// "Score 212 to 187", or "".
    pub score: String,
    /// (id, people, most)
    pub party: Option<(String, usize, usize)>,
    /// Lets friends join from Discord; None for a private or full party.
    pub join: Option<u64>,
}

/// The way to the Discord app on this PC.
enum Way {
    Pipe(std::fs::File),
    /// Under Proton, by way of the PartyUp Manager.
    Outside(std::net::TcpStream),
}

impl Way {
    /// And the number of the program that Discord shows this for.
    fn open() -> Option<(Way, u32)> {
        let pipe = (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok());
        match pipe {
            Some(p) => Some((Way::Pipe(p), std::process::id())),
            None if crate::outside::proton() => crate::outside::connect("discord").map(|(line, id)| (Way::Outside(line), id)),
            None => None,
        }
    }

    fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        match self {
            Way::Pipe(p) => p.write_all(data),
            Way::Outside(line) => line.write_all(data),
        }
    }

    /// Only what's already there: waiting for more would stall the helper. None once Discord is gone.
    fn arrived(&mut self) -> Option<Vec<u8>> {
        let pipe = match self {
            Way::Outside(line) => return crate::outside::arrived(line),
            Way::Pipe(p) => p,
        };
        let mut waiting = 0u32;
        let ok = unsafe { PeekNamedPipe(pipe.as_raw_handle() as *mut c_void as _, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut waiting, std::ptr::null_mut()) };
        let mut buf = vec![0u8; waiting as usize];
        (ok != 0 && pipe.read_exact(&mut buf).is_ok()).then_some(buf)
    }
}

/// Talks to the Discord app on this PC over its local pipe. Needs a Discord application ID.
#[derive(Default)]
pub struct Discord {
    app: String,
    pipe: Option<Way>,
    /// The program that Discord shows this for.
    program: u32,
    ready: bool,
    next_try: Option<Instant>,
    sent: Option<Activity>,
    sent_at: Option<Instant>,
    inbox: Vec<u8>,
    /// This Discord refused the kind of status we'd like, so it gets the ordinary one.
    plain: bool,
    /// Northstar's own status isn't running, so ours can be the game.
    pub alone: bool,
    /// What the clock counts from, in seconds since 1970, and for what.
    since: Option<(String, u64)>,
    /// Who asked to join, newest last: (Discord ID, name, when).
    asks: Vec<(String, String, Instant)>,
    /// Someone asked since this was last looked at.
    pub news: bool,
}

/// Someone who asked to join gets an answer within this time or not at all.
const ASK_LASTS: Duration = Duration::from_secs(10 * 60);
const MOST_ASKS: usize = 8;

impl Discord {
    pub fn set_app(&mut self, app: &str) {
        let app = if app.len() >= 15 && app.chars().all(|c| c.is_ascii_digit()) { app } else { "" };
        if self.app != app {
            self.app = app.to_string();
            self.close();
            self.next_try = None;
        }
    }

    pub fn status(&self) -> &'static str {
        if self.app.is_empty() {
            "off"
        } else if self.ready {
            "connected"
        } else {
            "waiting"
        }
    }

    fn close(&mut self) {
        self.pipe = None;
        self.ready = false;
        self.sent = None;
        self.inbox.clear();
        self.asks.clear();
    }

    /// The name of who has been waiting longest for an answer, or "".
    pub fn asking(&self) -> &str {
        self.asks.first().map(|a| a.1.as_str()).unwrap_or("")
    }

    pub fn answer(&mut self, yes: bool) -> Option<String> {
        if self.asks.is_empty() {
            return None;
        }
        let (user, name, _) = self.asks.remove(0);
        let command = if yes { "SEND_ACTIVITY_JOIN_INVITE" } else { "CLOSE_ACTIVITY_REQUEST" };
        self.write(1, &format!("{{\"cmd\":\"{command}\",\"args\":{{\"user_id\":\"{user}\"}},\"nonce\":\"answer\"}}"));
        Some(name)
    }

    /// Someone clicked Ask to Join. True if that's news.
    fn asked(&mut self, body: &str) -> bool {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return false };
        let user = &v["data"]["user"];
        let id = user["id"].as_str().unwrap_or("");
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) || self.asks.len() >= MOST_ASKS || self.asks.iter().any(|a| a.0 == id) {
            return false;
        }
        let name = ["global_name", "username"].iter().filter_map(|k| user[*k].as_str()).map(str::trim).find(|n| !n.is_empty()).unwrap_or(t!("common.someone"));
        let name: String = name.chars().filter(|c| !c.is_control()).take(32).collect();
        self.asks.push((id.to_string(), name, Instant::now()));
        true
    }

    fn write(&mut self, op: u32, json: &str) {
        let mut frame = Vec::with_capacity(json.len() + 8);
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(json.len() as u32).to_le_bytes());
        frame.extend_from_slice(json.as_bytes());
        if self.pipe.as_mut().map(|p| p.write(&frame).is_err()).unwrap_or(false) {
            self.close();
        }
    }

    /// Every helper loop. Returns the lobby to join when the player accepted a Discord invite.
    pub fn tick(&mut self, want: Option<&Activity>) -> Option<u64> {
        if self.app.is_empty() {
            return None;
        }
        if self.pipe.is_none() {
            if self.next_try.map(|t| Instant::now() < t).unwrap_or(false) {
                return None;
            }
            self.next_try = Some(Instant::now() + Duration::from_secs(15));
            if let Some((pipe, program)) = Way::open() {
                (self.pipe, self.program) = (Some(pipe), program);
                let hello = format!("{{\"v\":1,\"client_id\":\"{}\"}}", self.app);
                self.write(0, &hello);
            }
            return None;
        }
        let join = self.read();
        // Nobody can join a party that's gone, full or private.
        if want.map(|w| w.join.is_none()).unwrap_or(true) {
            self.asks.clear();
        }
        self.asks.retain(|a| a.2.elapsed() < ASK_LASTS);
        // Discord allows about one update every few seconds.
        let due = self.sent_at.map(|t| t.elapsed() >= Duration::from_secs(5)).unwrap_or(true);
        if self.ready && due && self.sent.as_ref() != want {
            // As a game, how long this match or lobby has been going. Next to one, how long the
            // party has.
            let what = want.map(|w| if self.alone { w.place.clone() } else { w.party.as_ref().map(|p| p.0.clone()).unwrap_or_default() }).unwrap_or_default();
            if self.since.as_ref().map(|s| s.0 != what).unwrap_or(true) {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_secs()).unwrap_or(0);
                self.since = Some((what, now));
            }
            let kind = if self.plain || self.alone { PLAYING } else { COMPETING };
            let body = activity_json(want, kind, self.since.as_ref().map(|s| s.1).unwrap_or(0), self.program);
            self.write(1, &body);
            self.sent = want.cloned();
            self.sent_at = Some(Instant::now());
        }
        join
    }

    fn read(&mut self) -> Option<u64> {
        let Some(new) = self.pipe.as_mut()?.arrived() else {
            self.close();
            return None;
        };
        self.inbox.extend(new);
        let mut join = None;
        while let Some((op, body)) = take_frame(&mut self.inbox) {
            match op {
                2 => {
                    log::info!("[discord] closed: {}", body.chars().take(300).collect::<String>());
                    self.close();
                    return join;
                }
                3 => self.write(4, &body),
                _ if body.contains("\"evt\":\"READY\"") => {
                    self.ready = true;
                    log::info!("[discord] connected");
                    for event in ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"] {
                        self.write(1, &format!("{{\"cmd\":\"SUBSCRIBE\",\"evt\":\"{event}\",\"args\":{{}},\"nonce\":\"{event}\"}}"));
                    }
                }
                // Its answer to a SUBSCRIBE names the event, too, but has no secret and no user.
                _ if body.contains("\"evt\":\"ACTIVITY_JOIN\"") => join = secret_lobby(&body).or(join),
                _ if body.contains("\"evt\":\"ACTIVITY_JOIN_REQUEST\"") => {
                    if self.asked(&body) {
                        self.news = true;
                    }
                }
                _ if body.contains("\"evt\":\"ERROR\"") => {
                    log::info!("[discord] refused: {}", body.chars().take(300).collect::<String>());
                    if body.contains("\"nonce\":\"activity\"") && !self.plain {
                        self.plain = true;
                        self.sent = None;
                    }
                }
                _ => {}
            }
        }
        join
    }
}

/// The next whole frame (opcode, JSON) from the front of `inbox`.
fn take_frame(inbox: &mut Vec<u8>) -> Option<(u32, String)> {
    let op = u32::from_le_bytes(inbox.get(0..4)?.try_into().ok()?);
    let len = u32::from_le_bytes(inbox.get(4..8)?.try_into().ok()?) as usize;
    let body = String::from_utf8_lossy(inbox.get(8..8 + len)?).into_owned();
    inbox.drain(..8 + len);
    Some((op, body))
}

/// The lobby in a join secret made by `activity_json`.
fn secret_lobby(body: &str) -> Option<u64> {
    let rest = &body[body.find("partyup-join-")? + "partyup-join-".len()..];
    rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
}

/// What we're doing, then how it's going and who with: "Attrition on Kodai", "Score 212 to 187, In
/// a Party (2 of 8)". Discord only adds the size by itself for games.
fn activity_json(a: Option<&Activity>, kind: u32, since: u64, program: u32) -> String {
    let q = crate::party::json_str;
    let activity = match a {
        None => "null".to_string(),
        Some(a) => {
            let mut parts = vec![format!("\"type\":{kind}")];
            if since > 0 {
                parts.push(format!("\"timestamps\":{{\"start\":{since}}}"));
            }
            // Discord refuses texts shorter than two characters.
            let with = match &a.party {
                Some((_, n, most)) if kind != PLAYING => t!("presence.in_a_party_of", n, most),
                Some(_) => t!("presence.in_a_party").to_string(),
                None => String::new(),
            };
            let state = [a.score.as_str(), &with].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ");
            for (key, text) in [("details", &a.place), ("state", &state)] {
                if text.chars().count() >= 2 {
                    parts.push(format!("\"{key}\":{}", q(&text.chars().take(120).collect::<String>())));
                }
            }
            if let Some((id, n, most)) = &a.party {
                parts.push(format!("\"party\":{{\"id\":{},\"size\":[{n},{most}]}}", q(id)));
            }
            if let Some(lobby) = a.join {
                parts.push(format!("\"secrets\":{{\"join\":\"partyup-join-{lobby}\"}}"));
            }
            format!("{{{}}}", parts.join(","))
        }
    };
    format!("{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{},\"activity\":{activity}}},\"nonce\":\"activity\"}}", program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jam_links_are_spotify_only() {
        assert_eq!(jam_link(" https://spotify.link/abC123 ").as_deref(), Some("https://spotify.link/abC123"));
        assert!(jam_link("https://open.spotify.com/socialsession/x?si=1").is_some());
        for bad in ["https://spotify.link/", "http://spotify.link/a", "https://spotify.link.evil.com/a", "https://evil.com/?https://spotify.link/a", "https://spotify.link/a\" b", "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC", ""] {
            assert!(jam_link(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn finds_the_jam_link_in_copied_text() {
        assert_eq!(jam_link_in("Join my Jam on Spotify\r\nhttps://spotify.link/abC123").as_deref(), Some("https://spotify.link/abC123"));
        assert_eq!(jam_link_in("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"), None);
        assert_eq!(jam_link_in("hunter2"), None);
    }

    #[test]
    fn discord_frames_and_secrets() {
        let mut inbox = Vec::new();
        for (op, body) in [(1u32, "{\"evt\":\"READY\"}"), (3, "x")] {
            inbox.extend(op.to_le_bytes());
            inbox.extend((body.len() as u32).to_le_bytes());
            inbox.extend(body.as_bytes());
        }
        inbox.extend([1, 0, 0]); // the start of another
        assert_eq!(take_frame(&mut inbox).unwrap().1, "{\"evt\":\"READY\"}");
        assert_eq!(take_frame(&mut inbox).unwrap(), (3, "x".into()));
        assert!(take_frame(&mut inbox).is_none());
        let mut a = Activity { place: "On \"Kodai\"".into(), score: String::new(), party: Some(("p".into(), 2, 8)), join: Some(109775) };
        let json = activity_json(Some(&a), COMPETING, 1798150000, 7);
        assert!(json.contains("\\\"Kodai\\\"") && json.contains("\"size\":[2,8]") && json.contains("\"type\":5") && json.contains("\"start\":1798150000") && json.contains("\"state\":\"In a Party (2 of 8)\""));
        assert!(activity_json(Some(&a), PLAYING, 0, 7).contains("\"state\":\"In a Party\"")); // Discord adds the size
        a.score = "Score 2 to 1".into();
        assert!(activity_json(Some(&a), PLAYING, 0, 7).contains("\"state\":\"Score 2 to 1, In a Party\""));
        (a.party, a.score) = (None, String::new());
        a.place = "x".into(); // too short for Discord
        let alone = activity_json(Some(&a), PLAYING, 0, 7);
        assert!(!alone.contains("\"state\"") && !alone.contains("\"details\"") && !alone.contains("timestamps"));
        assert_eq!(secret_lobby(&json), Some(109775));
        assert_eq!(secret_lobby("{}"), None);
    }

    #[test]
    fn people_ask_to_join_once_each() {
        let mut d = Discord::default();
        let ask = |id: &str, name: &str| format!("{{\"cmd\":\"DISPATCH\",\"evt\":\"ACTIVITY_JOIN_REQUEST\",\"data\":{{\"user\":{{\"id\":\"{id}\",\"username\":\"{name}\",\"global_name\":null}}}}}}");
        assert!(d.asked(&ask("111", "thunder")) && !d.asked(&ask("111", "thunder")) && d.asked(&ask("222", " ")));
        for bad in ["", "{}", "{\"cmd\":\"SUBSCRIBE\",\"data\":{\"evt\":\"ACTIVITY_JOIN_REQUEST\"}}"] {
            assert!(!d.asked(bad), "{bad}");
        }
        assert!(!d.asked(&ask("1\\\",\\\"x", "evil")), "only a real ID goes back to Discord");
        assert_eq!(d.asking(), "thunder");
        assert_eq!(d.answer(true).as_deref(), Some("thunder"));
        assert_eq!(d.asking(), "Someone");
        assert_eq!(d.answer(false).as_deref(), Some("Someone"));
        assert!(d.asking().is_empty() && d.answer(true).is_none());
    }

    #[test]
    fn northstars_status_goes_off_and_on() {
        let r2 = std::env::temp_dir().join(format!("partyup-discord-{}", std::process::id()));
        let (dir, on, off) = (r2.join("plugins"), r2.join("plugins/DiscordRPC.dll"), r2.join("plugins/DiscordRPC.dll.off"));
        let _ = std::fs::remove_dir_all(&r2);
        assert!(!northstar_status(&r2, false).unwrap() && !northstar_status(&r2, true).unwrap(), "no such plugin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&on, "old").unwrap();
        assert!(!northstar_status(&r2, true).unwrap(), "on already");
        assert!(northstar_status(&r2, false).unwrap() && !on.exists() && off.exists());
        assert!(!northstar_status(&r2, false).unwrap(), "off already");
        std::fs::write(&on, "new").unwrap(); // Northstar was updated
        assert!(northstar_status(&r2, false).unwrap() && std::fs::read(&off).unwrap() == b"new" && !on.exists());
        assert!(northstar_status(&r2, true).unwrap() && on.exists() && !off.exists());
        std::fs::write(&off, "leftover").unwrap();
        assert!(!northstar_status(&r2, true).unwrap() && std::fs::read(&on).unwrap() == b"new", "never over a newer one");
        std::fs::remove_dir_all(&r2).unwrap();
    }
}
