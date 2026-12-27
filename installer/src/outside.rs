//! Linux: Discord and Spotify for the game. They run outside of Proton, where the game can't get to them. So
//! PartyUp's Steam helper asks for this, and it passes on what Discord and the helper say to each other, and
//! which song is playing. Only between programs of yours on this PC, and only while you play.
//!
//! The helper asks by writing a file into PartyUp's folder, inside the game's Proton folder. systemd waits for
//! that and starts `PartyUp-Manager /outside <folder>`, so it works from Game Mode, with the manager closed.
//! It ends soon after the game.

use crate::prefix::Prefix;
use crate::sys;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the helper writes, and what it finds. It knows these names, too (plugin/src/outside.rs).
const ASK: &str = "outside.ask";
const HERE: &str = "outside.json";
/// How long it stays without anybody.
const STAYS: Duration = Duration::from_secs(20);
const UNIT: &str = "partyup-outside";

pub const OUTSIDE: &str = "/outside";

/// PartyUp's folder in the game's Proton folder.
pub fn folder(game: &Path) -> Option<PathBuf> {
    Some(Prefix::of(game)?.roaming_data().join("PartyUp"))
}

// ---------------------------------------------------------------- systemd

fn units() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config")).join("systemd/user")
}

fn systemctl(args: &[&str]) -> bool {
    let mut cmd = Command::new("systemctl");
    cmd.arg("--user").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    sys::hidden(&mut cmd).status().is_ok_and(|s| s.success())
}

/// A path in quotes, the way systemd reads it.
fn quoted(path: &Path) -> String {
    let safe = path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    format!("\"{safe}\"")
}

/// From now on, systemd starts this manager when the game asks. True if it does.
pub fn enable(game: &Path) -> bool {
    let (Some(folder), Ok(me)) = (folder(game), sys::own_file()) else { return false };
    let plain = |p: &Path| p.to_string_lossy().replace('%', "%%");
    // With the colon, systemd leaves a $ in a path alone.
    let service = format!(
        "[Unit]\nDescription=PartyUp: Discord and Spotify for the game\nConditionPathExists={}\n\n[Service]\nType=exec\nExecStart=:{} {OUTSIDE} {}\n",
        plain(&me),
        quoted(&me),
        quoted(&folder)
    );
    let path = format!("[Unit]\nDescription=PartyUp: waits for the game\n\n[Path]\nPathChanged={}\n\n[Install]\nWantedBy=default.target\n", plain(&folder.join(ASK)));
    let mut new = false;
    for (ending, text) in [("service", service), ("path", path)] {
        let file = units().join(format!("{UNIT}.{ending}"));
        if std::fs::read_to_string(&file).ok().as_deref() != Some(&text) {
            new = true;
            if std::fs::create_dir_all(units()).and_then(|_| std::fs::write(file, text)).is_err() {
                return false;
            }
        }
    }
    let path = format!("{UNIT}.path");
    let works = if new {
        systemctl(&["daemon-reload"]) && systemctl(&["enable", &path]) && systemctl(&["restart", &path])
    } else {
        systemctl(&["is-active", "--quiet", &path]) || systemctl(&["enable", "--now", &path])
    };
    if !works {
        disable();
    }
    works
}

pub fn disable() {
    let files = ["path", "service"].map(|e| units().join(format!("{UNIT}.{e}")));
    if !files.iter().any(|f| f.exists()) {
        return;
    }
    systemctl(&["disable", "--now", &format!("{UNIT}.path")]);
    systemctl(&["stop", &format!("{UNIT}.service")]);
    for f in files {
        let _ = std::fs::remove_file(f);
    }
    // Only the ones that nobody else has anything in.
    for d in [units().join("default.target.wants").as_path(), &units()] {
        let _ = std::fs::remove_dir(d);
    }
    let _ = units().parent().map(std::fs::remove_dir);
    systemctl(&["daemon-reload"]);
}

/// Without systemd it only works while the manager is open.
pub fn stand_in(folder: PathBuf) {
    let asked = || std::fs::metadata(folder.join(ASK)).and_then(|m| m.modified()).ok();
    let mut last = asked();
    loop {
        std::thread::sleep(Duration::from_secs(3));
        let now = asked();
        if now.is_some() && now != last {
            serve(&folder);
        }
        last = now;
    }
}

// ---------------------------------------------------------------- passing on

/// Until nobody has been here for a while. There's only one at a time.
pub fn serve(folder: &Path) -> bool {
    let file = folder.join(HERE);
    let Ok(lock) = std::fs::File::create(folder.join("outside.lock")) else { return false };
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return true;
    }
    let Ok(door) = TcpListener::bind(("127.0.0.1", 0)) else { return false };
    let mut key = [0u8; 16];
    let port = door.local_addr().map(|a| a.port()).unwrap_or(0);
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut key)).is_err() {
        return false;
    }
    // Only somebody who can read your files gets in.
    let key: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let half = folder.join("outside.new");
    let _ = std::fs::remove_file(&half);
    let note = serde_json::json!({ "port": port, "key": key }).to_string();
    let open = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&half);
    if open.and_then(|mut f| f.write_all(note.as_bytes())).and_then(|_| std::fs::rename(&half, &file)).is_err() {
        return false;
    }
    let guests = Arc::new(AtomicUsize::new(0));
    let mut quiet = Instant::now();
    while quiet.elapsed() < STAYS {
        let mut wait = libc::pollfd { fd: door.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut wait, 1, 2000) } > 0 {
            if let Ok((guest, _)) = door.accept() {
                quiet = Instant::now();
                let (key, guests) = (key.clone(), guests.clone());
                guests.fetch_add(1, SeqCst);
                std::thread::spawn(move || {
                    let _ = let_in(guest, &key);
                    guests.fetch_sub(1, SeqCst);
                });
            }
        }
        if guests.load(SeqCst) > 0 {
            quiet = Instant::now();
        }
    }
    let _ = std::fs::remove_file(file);
    true
}

/// The first line has the key and what it's about.
fn let_in(mut guest: TcpStream, key: &str) -> std::io::Result<()> {
    guest.set_read_timeout(Some(Duration::from_secs(2)))?;
    guest.set_nodelay(true)?;
    let mut line = Vec::new();
    let mut one = [0u8];
    while line.len() < 64 {
        guest.read_exact(&mut one)?;
        if one[0] == b'\n' {
            break;
        }
        line.push(one[0]);
    }
    let line = String::from_utf8_lossy(&line).into_owned();
    match line.split_once(' ') {
        Some((k, "discord")) if k == key => {
            // No answer if Discord isn't open. The helper tries again later.
            let Some(discord) = discord() else { return Ok(()) };
            // Discord wants to know which program it's for, and the numbers in Proton are others.
            writeln!(guest, "{}", std::process::id())?;
            guest.set_read_timeout(None)?;
            relay(guest, discord)
        }
        Some((k, "song")) if k == key => {
            writeln!(guest, "0")?;
            songs(guest)
        }
        _ => Ok(()),
    }
}

/// Where Discord listens: the real one, and the ones in a sandbox.
fn discord() -> Option<UnixStream> {
    let tops = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(std::env::var_os).map(PathBuf::from).chain([PathBuf::from("/tmp")]);
    let boxes = ["com.discordapp.Discord", "com.discordapp.DiscordPTB", "com.discordapp.DiscordCanary", "dev.vencord.Vesktop"];
    let inside: Vec<String> = ["".into(), "snap.discord".into()].into_iter().chain(boxes.iter().flat_map(|b| [format!("app/{b}"), format!(".flatpak/{b}/xdg-run")])).collect();
    tops.flat_map(|t| inside.iter().map(move |i| t.join(i)).collect::<Vec<_>>()).flat_map(|d| (0..10).map(move |i| d.join(format!("discord-ipc-{i}")))).find_map(|p| UnixStream::connect(p).ok())
}

fn relay(guest: TcpStream, discord: UnixStream) -> std::io::Result<()> {
    let (mut from, mut to) = (guest.try_clone()?, discord.try_clone()?);
    let up = std::thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Both);
    });
    let (mut from, mut to) = (discord, guest);
    let _ = std::io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Both);
    let _ = up.join();
    Ok(())
}

/// A line each time the song changes, until the helper is gone.
fn songs(mut guest: TcpStream) -> std::io::Result<()> {
    guest.set_nonblocking(true)?;
    let bus = zbus::blocking::Connection::session().ok();
    let mut told = String::new();
    loop {
        let song = bus.as_ref().and_then(playing).unwrap_or_default();
        if song != told {
            guest.write_all(format!("{song}\n").as_bytes())?;
            told = song;
        }
        std::thread::sleep(Duration::from_secs(2));
        if guest.peek(&mut [0]).is_ok_and(|n| n == 0) {
            return Ok(());
        }
    }
}

/// "Artist - Song", the way Spotify's window has it on Windows.
fn playing(bus: &zbus::blocking::Connection) -> Option<String> {
    use zbus::zvariant::OwnedValue;
    let call = |to: &str, path: &str, kind: &str, what: &str, with: &[&str]| match with {
        [a, b] => bus.call_method(Some(to), path, Some(kind), what, &(*a, *b)).ok(),
        _ => bus.call_method(Some(to), path, Some(kind), what, &()).ok(),
    };
    let names: Vec<String> = call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", &[])?.body().deserialize().ok()?;
    names.iter().filter(|n| n.starts_with("org.mpris.MediaPlayer2.spotify")).find_map(|n| {
        let get = |what| call(n, "/org/mpris/MediaPlayer2", "org.freedesktop.DBus.Properties", "Get", &["org.mpris.MediaPlayer2.Player", what])?.body().deserialize::<OwnedValue>().ok();
        if String::try_from(get("PlaybackStatus")?).ok()? != "Playing" {
            return None;
        }
        let about: std::collections::HashMap<String, OwnedValue> = get("Metadata")?.try_into().ok()?;
        let title = String::try_from(about.get("xesam:title")?.try_clone().ok()?).ok()?;
        let artists = Vec::<String>::try_from(about.get("xesam:artist")?.try_clone().ok()?).ok()?;
        let song: String = format!("{} - {title}", artists.join(", ")).chars().filter(|c| !c.is_control()).collect();
        (!title.is_empty()).then_some(song)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_with_the_key() {
        let folder = std::env::temp_dir().join(format!("partyup-outside-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let theirs = folder.clone();
        std::thread::spawn(move || serve(&theirs));
        let note = folder.join(HERE);
        while !note.exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&note).unwrap().permissions().mode() & 0o777, 0o600);
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        let ask = |line: String| {
            let mut s = TcpStream::connect(("127.0.0.1", v["port"].as_u64().unwrap() as u16)).unwrap();
            s.write_all(line.as_bytes()).unwrap();
            let mut got = [0u8; 2];
            s.read_exact(&mut got).map(|_| got)
        };
        assert_eq!(ask(format!("{} song\n", v["key"].as_str().unwrap())).unwrap(), *b"0\n");
        assert!(ask("00000000000000000000000000000000 song\n".into()).is_err());
        assert!(ask(format!("{} files\n", v["key"].as_str().unwrap())).is_err());
        assert!(serve(&folder), "a second one leaves it to the first");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn paths_with_odd_letters() {
        assert_eq!(quoted(Path::new("/home/a b/50%/$x\"")), "\"/home/a b/50%%/$x\\\"\"");
    }
}
