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

/// The kinds of status Discord knows. It shows only one game at a time, and Northstar's own status
/// is one ("Playing Titanfall 2 Northstar"), so the party would be hidden behind it. The other kind
/// is shown next to it, and first: "Competing in PartyUp Northstar".
const PLAYING: u32 = 0;
const COMPETING: u32 = 5;

/// What Discord should show.
#[derive(Clone, PartialEq, Default)]
pub struct Activity {
    pub details: String,
    pub state: String,
    /// (id, people, most)
    pub party: Option<(String, usize, usize)>,
    /// Lets friends join from Discord; None for a private or full party.
    pub join: Option<u64>,
}

/// Talks to the Discord app on this PC over its local pipe. Needs a Discord application ID.
#[derive(Default)]
pub struct Discord {
    app: String,
    pipe: Option<std::fs::File>,
    ready: bool,
    next_try: Option<Instant>,
    sent: Option<Activity>,
    sent_at: Option<Instant>,
    inbox: Vec<u8>,
    /// This Discord refused the kind of status we'd like, so it gets the ordinary one.
    plain: bool,
    /// When the shown party started, in seconds since 1970: (its ID, when).
    since: (String, u64),
}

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
    }

    fn write(&mut self, op: u32, json: &str) {
        let mut frame = Vec::with_capacity(json.len() + 8);
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(json.len() as u32).to_le_bytes());
        frame.extend_from_slice(json.as_bytes());
        if self.pipe.as_mut().map(|p| p.write_all(&frame).is_err()).unwrap_or(false) {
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
            self.pipe = (0..4).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok());
            if self.pipe.is_some() {
                let hello = format!("{{\"v\":1,\"client_id\":\"{}\"}}", self.app);
                self.write(0, &hello);
            }
            return None;
        }
        let join = self.read();
        // Discord allows about one update every few seconds.
        let due = self.sent_at.map(|t| t.elapsed() >= Duration::from_secs(5)).unwrap_or(true);
        if self.ready && due && self.sent.as_ref() != want {
            let id = want.and_then(|w| w.party.as_ref()).map(|p| p.0.clone()).unwrap_or_default();
            if self.since.0 != id {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_secs()).unwrap_or(0);
                self.since = (id, now);
            }
            let kind = if self.plain { PLAYING } else { COMPETING };
            let body = activity_json(want, kind, self.since.1);
            self.write(1, &body);
            self.sent = want.cloned();
            self.sent_at = Some(Instant::now());
        }
        join
    }

    fn read(&mut self) -> Option<u64> {
        let mut waiting = 0u32;
        let pipe = self.pipe.as_mut()?;
        // Only read what's already there: a blocking read would stall the helper.
        let ok = unsafe { PeekNamedPipe(pipe.as_raw_handle() as *mut c_void as _, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut waiting, std::ptr::null_mut()) };
        if ok == 0 {
            self.close();
            return None;
        }
        if waiting > 0 {
            let mut buf = vec![0u8; waiting as usize];
            if pipe.read_exact(&mut buf).is_err() {
                self.close();
                return None;
            }
            self.inbox.extend(buf);
        }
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
                    self.write(1, "{\"cmd\":\"SUBSCRIBE\",\"evt\":\"ACTIVITY_JOIN\",\"args\":{},\"nonce\":\"join\"}");
                }
                _ if body.contains("\"evt\":\"ACTIVITY_JOIN\"") => join = secret_lobby(&body),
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

fn activity_json(a: Option<&Activity>, kind: u32, since: u64) -> String {
    let q = crate::party::json_str;
    let activity = match a {
        None => "null".to_string(),
        Some(a) => {
            let mut parts = vec![format!("\"type\":{kind}")];
            if since > 0 {
                parts.push(format!("\"timestamps\":{{\"start\":{since}}}"));
            }
            // Discord refuses texts shorter than two characters.
            for (key, text) in [("details", &a.details), ("state", &a.state)] {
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
    format!("{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{},\"activity\":{activity}}},\"nonce\":\"activity\"}}", std::process::id())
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
        let json = activity_json(Some(&Activity { details: "In a \"party\"".into(), state: "x".into(), party: Some(("p".into(), 2, 8)), join: Some(109775) }), COMPETING, 1798150000);
        assert!(json.contains("\\\"party\\\"") && json.contains("\"size\":[2,8]") && json.contains("\"type\":5") && json.contains("\"start\":1798150000") && !json.contains("\"state\""));
        assert_eq!(secret_lobby(&json), Some(109775));
        assert_eq!(secret_lobby("{}"), None);
    }
}
