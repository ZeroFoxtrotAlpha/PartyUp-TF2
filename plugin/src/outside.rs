//! Discord and Spotify under Proton (helper only). They run outside of it, where this program can't get to them.
//! The PartyUp Manager for Linux passes them on (installer/src/outside.rs): it's started when this writes a
//! file into PartyUp's folder, and leaves a note next to it with where it listens, only on this PC.

use parking_lot::Mutex;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub fn proton() -> bool {
    std::env::var_os("STEAM_COMPAT_DATA_PATH").is_some()
}

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("PartyUp"))
}

/// A line to what's outside: "discord" or "song", and the number of the program that passes it on. Without one
/// it asks for one, and the next try finds it.
pub fn connect(what: &str) -> Option<(TcpStream, u32)> {
    let folder = folder()?;
    let line = open(&folder.join("outside.json"), what);
    if line.is_none() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis()).unwrap_or(0);
        let _ = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(folder.join("outside.ask"), now.to_string()));
    }
    line
}

fn open(note: &std::path::Path, what: &str) -> Option<(TcpStream, u32)> {
    let note: serde_json::Value = serde_json::from_slice(&std::fs::read(note).ok()?).ok()?;
    let port = u16::try_from(note["port"].as_u64()?).ok()?;
    let key = note["key"].as_str().filter(|k| k.len() == 32)?;
    let mut line = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(300)).ok()?;
    line.set_nodelay(true).ok()?;
    line.set_read_timeout(Some(Duration::from_millis(700))).ok()?;
    line.write_all(format!("{key} {what}\n").as_bytes()).ok()?;
    let (mut id, mut one) = (String::new(), [0u8]);
    while id.len() < 12 && line.read_exact(&mut one).is_ok() && one[0] != b'\n' {
        id.push(one[0] as char);
    }
    let id = id.parse().ok()?;
    line.set_nonblocking(true).ok()?;
    Some((line, id))
}

/// What has arrived. None once the other side is gone.
pub fn arrived(line: &mut TcpStream) -> Option<Vec<u8>> {
    let (mut all, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        match line.read(&mut buf) {
            Ok(0) => return None,
            Ok(n) => all.extend(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Some(all),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

#[derive(Default)]
struct Songs {
    line: Option<TcpStream>,
    inbox: Vec<u8>,
    song: String,
    next: Option<Instant>,
}

/// What Spotify plays, or "".
pub fn song() -> String {
    static SONGS: Mutex<Option<Songs>> = Mutex::new(None);
    let mut s = SONGS.lock();
    let s = s.get_or_insert_with(Songs::default);
    if s.line.is_none() && s.next.is_none_or(|t| Instant::now() >= t) {
        s.next = Some(Instant::now() + Duration::from_secs(15));
        s.line = connect("song").map(|(line, _)| line);
    }
    let Some(line) = s.line.as_mut() else { return String::new() };
    match arrived(line) {
        Some(new) => s.inbox.extend(new),
        None => *s = Songs { next: s.next, ..Songs::default() },
    }
    while let Some(end) = s.inbox.iter().position(|b| *b == b'\n') {
        s.song = String::from_utf8_lossy(&s.inbox[..end]).into_owned();
        s.inbox.drain(..=end);
    }
    s.song.clone()
}
