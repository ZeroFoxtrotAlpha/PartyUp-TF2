//! Player one's side of split screen: starts the hidden copies, looks after them and closes them.
//!
//! A hidden copy runs from the same install with the same mods. It gets a Northstar folder of its own that
//! only points to yours, because Northstar empties parts of its folder at every start. Its settings are in
//! your AppData folder, one for each player, and stay there for the next time.

use crate::log;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HWND, RECT};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::screen::Layout;
use super::share::{self, stage, SEATS};
use super::folders::{remove, FOLDER, NORTHSTAR, PLUGINS, YOURS};
use super::{draw, hook, layout, mouse, pads, room, seat, shape};

/// Folders it needs for itself.
const THEIRS: [&str; 3] = ["runtime", "save_data", "logs"];

/// A copy that was asked to close gets this long.
const CLOSE: Duration = Duration::from_secs(4);

struct Running {
    player: usize,
    /// None for the moment it takes to start.
    child: Option<Child>,
    closing: Option<Instant>,
}

/// What the match knows a player's loadouts by. Different every time, so nobody else can ask for them.
static CODES: Mutex<[String; SEATS]> = Mutex::new([const { String::new() }; SEATS]);

pub fn code(player: usize) -> String {
    CODES.lock().get(player.wrapping_sub(2)).cloned().unwrap_or_default()
}

static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

/// Starts the hidden copy for this player, with a picture of this size. That takes a moment, and nobody waits
/// for it here: this thread reads the controllers. If it doesn't work out, the player is gone from running().
pub fn start(player: usize, size: (u32, u32)) -> Result<(), String> {
    if seat::player().is_some() || !share::open(std::process::id(), true) {
        return Err("no shared memory".into());
    }
    forgotten();
    let mut running = RUNNING.lock();
    if running.iter().any(|r| r.player == player) {
        return Ok(());
    }
    let seat = share::seat(player).ok_or("no such player")?;
    CODES.lock()[player - 2] = format!("{:08x}{:08x}", random(), random());
    seat.told.set("{}");
    seat.said.set("{}");
    for (what, to) in [(&seat.pad, 0), (&seat.leave, 0), (&seat.bye, 0), (&seat.stage, stage::STARTING), (&seat.last, 0), (&seat.level, 0), (&seat.pid, 0), (&seat.graphics, 0), (&seat.want[0], size.0), (&seat.want[1], size.1), (&seat.way, 0), (&seat.wants, 0), (&seat.failed, 0), (&seat.how, 0)] {
        what.store(to, Relaxed);
    }
    running.push(Running { player, child: None, closing: None });
    drop(running);
    std::thread::spawn(move || {
        let child = begin(player, size);
        let mut running = RUNNING.lock();
        match child {
            Ok(child) => {
                log::info!("[split] started the copy for player {player}, process {}", child.id());
                if let Some(r) = running.iter_mut().find(|r| r.player == player) {
                    r.child = Some(child);
                }
            }
            Err(e) => {
                log::warn!("[split] player {player}'s copy didn't start: {e}");
                running.retain(|r| r.player != player);
            }
        }
    });
    Ok(())
}

fn begin(player: usize, (w, h): (u32, u32)) -> Result<Child, String> {
    // In a narrow part, its menus can only be made to fit once the game is up. So it changes to that size then.
    let size = if shape::narrow(w, h) { (w, (w * 5 / 8) & !1) } else { (w, h) };
    let seat = share::seat(player).ok_or("no such player")?;
    let r2 = crate::northstar_dir().ok_or("no Northstar folder")?;
    let game = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).ok_or("no game folder")?;
    let profile = folder(&r2, player).map_err(|e| format!("its Northstar folder: {e}"))?;
    let home = home(player).ok_or("no folder for its settings")?;
    settings(&home, player, size).map_err(|e| format!("its settings: {e}"))?;
    let profile = short(profile, &home);

    // The first time, they start with yours.
    let loadouts = std::fs::read_to_string(home.join(seat::LOADOUTS)).ok().filter(|l| !l.is_empty());
    seat.loadouts.set(&loadouts.unwrap_or_else(|| crate::kept("loadouts")));
    let launcher = game.join("NorthstarLauncher.exe");
    let mut c = Command::new(&launcher);
    // Northstar looks for the quotes in exactly this place.
    let inside = profile.strip_prefix(&game).unwrap_or(&profile);
    c.raw_arg(format!("-profile=\"{}\"", inside.display()));
    c.args(["-multiple", "-novid", "-port", &its_port(player).to_string(), "+ns_has_agreed_to_send_token", "2", "+ns_report_server_to_masterserver", "0"]);
    c.args(tested(player).split_whitespace().filter(|w| !w.contains('=')));
    // Your own copy goes first when the processor is busy.
    c.creation_flags(crate::CREATE_NO_WINDOW | windows_sys::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS);
    c.current_dir(&game).env(seat::SEAT, format!("{player} {}", std::process::id())).env(seat::HOME, &home);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::gate::keep_ports();
    let child = c.spawn().map_err(|e| format!("{}: {e}", launcher.display()))?;
    mark(child.id());
    together(&child);
    yields(&child);
    Ok(child)
}

/// For the test kit, which measures what each setting saves. A file with lines like
/// `<player> <graphics setting>=<value> … -<option for the game> <value> …`
fn tested(player: usize) -> String {
    let all = std::env::var_os("PARTYUP_TEST_VIDEO").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    all.lines().find_map(|l| l.strip_prefix(&format!("{player} "))).unwrap_or("").to_string()
}

/// For its own lobby, which nobody else goes to. Another game on this PC may have the ones next to yours.
fn its_port(player: usize) -> u16 {
    let yours = crate::game_port();
    let add = 1000 + player as u16;
    yours.checked_add(add).unwrap_or(yours - add)
}

fn random() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    std::hash::RandomState::new().build_hasher().finish() as u32
}

/// Asks this player's copy to close.
pub fn stop(player: usize) {
    if let Some(s) = share::seat(player) {
        s.leave.store(1, Relaxed);
    }
    if let Some(r) = RUNNING.lock().iter_mut().find(|r| r.player == player) {
        r.closing.get_or_insert_with(Instant::now);
    }
}

/// How much memory a program uses, in MB.
fn in_memory(process: *mut c_void) -> u32 {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    let mut m: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    if unsafe { K32GetProcessMemoryInfo(process, &mut m, size) } == 0 { 0 } else { (m.WorkingSetSize >> 20) as u32 }
}

/// Your game's, and the largest copy's.
pub fn memory() -> [u32; 2] {
    let yours = in_memory(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() });
    let theirs = RUNNING.lock().iter().filter_map(|r| r.child.as_ref()).map(|c| in_memory(c.as_raw_handle() as _)).max();
    [yours, theirs.unwrap_or(0)]
}

/// In the lobby nobody sees the hidden copies, and most of what they needed for a match stays unused. Windows gets
/// it back, and gives them again what they do use.
pub fn put_away() {
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if LAST.lock().is_some_and(|l| l.elapsed() < Duration::from_secs(5)) {
        return;
    }
    *LAST.lock() = Some(Instant::now());
    for child in RUNNING.lock().iter().filter(|r| r.closing.is_none()).filter_map(|r| r.child.as_ref()) {
        unsafe { K32EmptyWorkingSet(child.as_raw_handle() as _) };
    }
}

/// When Windows has to put something away because memory is short, a hidden copy's goes before yours.
fn yields(child: &Child) {
    use windows_sys::Win32::System::Threading::*;
    let less = MEMORY_PRIORITY_INFORMATION { MemoryPriority: MEMORY_PRIORITY_BELOW_NORMAL };
    unsafe { SetProcessInformation(child.as_raw_handle() as _, ProcessMemoryPriority, &less as *const _ as _, std::mem::size_of_val(&less) as u32) };
}

/// Who's still running. Cleans up after the ones that aren't.
pub fn running() -> Vec<usize> {
    let mut all = RUNNING.lock();
    for r in all.iter_mut().filter(|r| r.closing.is_some_and(|c| c.elapsed() > CLOSE)) {
        let _ = r.child.as_mut().map(Child::kill);
    }
    all.retain_mut(|r| match r.child.as_mut().map_or(Ok(None), Child::try_wait) {
        Ok(None) => true,
        gone => {
            log::info!("[split] player {}'s copy closed ({gone:?})", r.player);
            if let Some(s) = share::seat(r.player) {
                s.pid.store(0, Relaxed);
                s.last.store(0, Relaxed);
                s.graphics.store(0, Relaxed);
            }
            if let Some(home) = home(r.player) {
                let _ = std::fs::remove_dir(home.join(SHORT));
            }
            if let Some(r2) = crate::northstar_dir() {
                let _ = remove(&r2.join(FOLDER).join(r.player.to_string()));
                let _ = std::fs::remove_dir(r2.join(FOLDER));
            }
            false
        }
    });
    all.iter().map(|r| r.player).collect()
}

/// So the PartyUp Manager knows that this isn't a second game that somebody opened. It's there for as long as
/// your game or the copy itself is.
pub fn mark(process: u32) {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    // Never closed: Windows does that when the program ends.
    unsafe { CreateMutexW(std::ptr::null(), 0, hook::wide(&format!("Local\\PartyUp-copy-{process}")).as_ptr()) };
}

/// If your game closes or crashes, Windows closes the others.
fn together(child: &Child) {
    static JOB: AtomicUsize = AtomicUsize::new(0);
    unsafe {
        let mut job = JOB.load(Relaxed) as *mut c_void;
        if job.is_null() {
            job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as _, std::mem::size_of_val(&limits) as u32);
            JOB.store(job as usize, Relaxed);
        }
        if AssignProcessToJobObject(job, child.as_raw_handle() as _) == 0 {
            log::info!("[split] Windows doesn't close the copy with the game, so it watches for that itself");
        }
    }
}

// ---------------------------------------------------------------- its folders

/// A Northstar folder for this player that uses your mods.
fn folder(r2: &Path, player: usize) -> io::Result<PathBuf> {
    let to = r2.join(FOLDER).join(player.to_string());
    remove(&to)?;
    std::fs::create_dir_all(&to)?;
    let dll = to.join(NORTHSTAR);
    if std::fs::hard_link(r2.join(NORTHSTAR), &dll).is_err() {
        std::fs::copy(r2.join(NORTHSTAR), &dll)?;
    }
    for name in THEIRS {
        std::fs::create_dir(to.join(name))?;
    }
    for name in YOURS {
        if r2.join(name).is_dir() {
            junction(&r2.join(name), &to.join(name))?;
        }
    }
    plugins(&r2.join(PLUGINS), &to.join(PLUGINS))?;
    let _ = std::fs::copy(r2.join("enabledmods.json"), to.join("enabledmods.json"));
    Ok(to)
}

/// Windows' old functions, which the game and Northstar use, stop at 260 letters, and a mod's scripts need up to 160
/// after this. In a mod manager's profile that isn't enough: Northstar finds a mod's scripts, and the game can't
/// open them. So a long folder gets a short one that points to it, next to this player's settings.
const LONG: usize = 100;
const SHORT: &str = "northstar";

fn short(folder: PathBuf, home: &Path) -> PathBuf {
    let len = |p: &Path| p.as_os_str().encode_wide().count();
    let to = home.join(SHORT);
    let _ = std::fs::remove_dir(&to); // only a pointer or an empty folder
    if len(&folder) <= LONG || len(&to) >= len(&folder) {
        return folder;
    }
    match junction(&folder, &to) {
        Ok(()) => to,
        Err(e) => {
            log::warn!("[split] no short name for {}: {e}", folder.display());
            folder
        }
    }
}

/// The same plugins as yours, but without the ones for Discord: your own copy says there what you play,
/// and nobody has to say it twice.
fn plugins(yours: &Path, theirs: &Path) -> io::Result<()> {
    std::fs::create_dir(theirs)?;
    let Ok(all) = std::fs::read_dir(yours) else { return Ok(()) };
    for file in all.flatten().filter(|f| f.path().is_file()) {
        if file.file_name().to_string_lossy().to_lowercase().contains("discord") {
            continue;
        }
        let to = theirs.join(file.file_name());
        if std::fs::hard_link(file.path(), &to).is_err() {
            std::fs::copy(file.path(), &to)?;
        }
    }
    Ok(())
}

/// A folder that's another folder. Windows needs no permission for this kind.
fn junction(target: &Path, at: &Path) -> io::Result<()> {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    const SET_REPARSE_POINT: u32 = 0x000900A4;
    const MOUNT_POINT: u32 = 0xA0000003;
    let target = std::path::absolute(target)?;
    let shown: Vec<u16> = target.as_os_str().encode_wide().collect();
    let real: Vec<u16> = "\\??\\".encode_utf16().chain(shown.iter().copied()).collect();
    let (real_bytes, shown_bytes) = (real.len() * 2, shown.len() * 2);
    // Tag, length, then where the two names are, then both with an end.
    let mut data: Vec<u8> = Vec::new();
    data.extend(MOUNT_POINT.to_le_bytes());
    data.extend(((8 + real_bytes + 2 + shown_bytes + 2) as u16).to_le_bytes());
    data.extend(0u16.to_le_bytes());
    for n in [0, real_bytes, real_bytes + 2, shown_bytes] {
        data.extend((n as u16).to_le_bytes());
    }
    for c in real.iter().chain(&[0]).chain(&shown).chain(&[0]) {
        data.extend(c.to_le_bytes());
    }
    std::fs::create_dir(at)?;
    let name: Vec<u16> = at.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let null = std::ptr::null_mut();
        let h = CreateFileW(name.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, null);
        let mut said = 0;
        let ok = h != INVALID_HANDLE_VALUE && DeviceIoControl(h, SET_REPARSE_POINT, data.as_ptr() as _, data.len() as u32, null, 0, &mut said, std::ptr::null_mut()) != 0;
        let e = io::Error::last_os_error();
        if h != INVALID_HANDLE_VALUE {
            CloseHandle(h);
        }
        if !ok {
            let _ = std::fs::remove_dir(at);
            return Err(e);
        }
    }
    Ok(())
}

/// Where this player's settings are kept: in your AppData folder. If your Windows user name has letters that the
/// game's old functions can't take, that's Windows' folder for all programs, in one with a plain name.
fn home(player: usize) -> Option<PathBuf> {
    home_in(&PathBuf::from(std::env::var_os("LOCALAPPDATA")?), &PathBuf::from(std::env::var_os("ProgramData")?), player)
}

fn home_in(yours: &Path, everybodys: &Path, player: usize) -> Option<PathBuf> {
    let fits = |p: &Path| seat::ansi(&p.join(PROFILE)).is_some();
    let own = yours.join("PartyUp").join("Players").join(player.to_string());
    if fits(&own) {
        return Some(own);
    }
    // Somebody else on this PC could have the same trouble.
    let who = yours.as_os_str().encode_wide().fold(0x811c9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x01000193));
    Some(everybodys.join("PartyUp").join(format!("Players-{who:08x}")).join(player.to_string())).filter(|p| fits(p))
}

/// The players' things have to go before anybody starts again.
static FORGET: AtomicBool = AtomicBool::new(false);

/// Everybody besides you starts over: their settings and loadouts are deleted, once the last copy is closed.
pub fn forget() {
    FORGET.store(true, Relaxed);
    if !forgotten() {
        std::thread::spawn(|| {
            let until = Instant::now() + CLOSE * 2;
            while !forgotten() {
                if Instant::now() > until {
                    log::warn!("[split] couldn't delete what the other players had. The next start tries again");
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
    }
}

/// Nothing is left to delete.
fn forgotten() -> bool {
    if !FORGET.load(Relaxed) {
        return true;
    }
    if !running().is_empty() {
        return false;
    }
    let all: Vec<PathBuf> = (2..SEATS + 2).filter_map(home).collect();
    if all.iter().any(|home| home.exists() && std::fs::remove_dir_all(home).is_err()) {
        return false;
    }
    // Around them, if nothing else is in there.
    let _ = all.first().and_then(|h| h.parent()).map(std::fs::remove_dir);
    FORGET.store(false, Relaxed);
    true
}

/// Your Documents folder, the way the game asks for it.
fn documents() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_PERSONAL};
    let mut buf = [0u16; 260];
    let r = unsafe { SHGetFolderPathW(std::ptr::null_mut(), CSIDL_PERSONAL as i32, std::ptr::null_mut(), 0, buf.as_mut_ptr()) };
    let end = buf.iter().position(|c| *c == 0)?;
    (r == 0).then(|| std::ffi::OsString::from_wide(&buf[..end]).into())
}

const VIDEO: &str = "Respawn/Titanfall2/local/videoconfig.txt";
const KEYS: &str = "Respawn/Titanfall2/local/settings.cfg";
const PROFILE: &str = "Respawn/Titanfall2/profile/profile.cfg";

/// The first time, this player starts with your settings. After that only what split screen needs changes.
fn settings(home: &Path, player: usize, size: (u32, u32)) -> io::Result<()> {
    let yours = documents().ok_or(io::ErrorKind::NotFound)?;
    for name in [KEYS, PROFILE] {
        let to = home.join(name);
        std::fs::create_dir_all(to.parent().unwrap())?;
        if !to.exists() {
            let _ = std::fs::copy(yours.join(name), &to);
        }
    }
    // One sound: music, the announcer and the game's voice chat only come from your own copy, and
    // everybody else is as loud as you are.
    let mine = std::fs::read_to_string(yours.join(PROFILE)).unwrap_or_default();
    let loud = setting(&mine, "sound_volume").unwrap_or_else(|| "1".into());
    let profile = std::fs::read_to_string(home.join(PROFILE)).unwrap_or_default();
    let mut own: Vec<(&str, &str)> = SILENT.iter().map(|n| (*n, "0")).collect();
    own.extend([("sound_volume", loud.as_str()), ("sound_without_focus", "1")]);
    std::fs::write(home.join(PROFILE), with_settings(&profile, &own))?;
    // The graphics settings are always yours, but not more than a small picture needs.
    let video = std::fs::read_to_string(yours.join(VIDEO))?;
    let (_, textures) = room::textures(running().len().max(1) + 1, room::first_step(2));
    let less = crate::pc::copy_settings(size.1, textures).into_iter().filter_map(|(n, most)| Some((n, video_setting(&video, n)?.min(most))));
    let own = [("defaultres", size.0), ("defaultresheight", size.1), ("fullscreen", 0), ("nowindowborder", 1), ("mat_vsync_mode", 0)];
    let test = tested(player);
    let test = test.split_whitespace().filter_map(|x| x.split_once('=')).filter_map(|(n, v)| Some((n, v.parse().ok()?)));
    let own: Vec<(&str, u32)> = test.chain(own).chain(less).collect();
    std::fs::write(home.join(VIDEO), video_settings(&video, &own))
}

// ---------------------------------------------------------------- your graphics settings

/// The game saves every size its picture gets, also the small one while the screen is split. Without this,
/// it would start that way the next time if it closes in the middle of a level.
const SAVED: [&str; 5] = ["defaultres", "defaultresheight", "fullscreen", "nowindowborder", TEXTURES];
/// How much graphics memory textures get, in KB. With three or four players, yours can go down while the
/// screen is split. PartyUp's numbers for it end in 007, so they're never taken for one that you picked.
const TEXTURES: &str = "stream_memory";
static YOUR_TEXTURES: AtomicU32 = AtomicU32::new(0);

pub fn less_textures(mb: u32) -> u32 {
    mb * 1000 + 7
}

/// What your own setting is, once the screen was split. 0: it never was.
pub fn your_textures() -> u32 {
    YOUR_TEXTURES.load(Relaxed)
}

/// Yours, by name.
pub fn your_setting(name: &str) -> Option<u32> {
    video_setting(&std::fs::read_to_string(documents()?.join(VIDEO)).ok()?, name)
}

/// Another number after you changed a graphics setting. The size of the picture is one of them.
pub fn settings_mark() -> u32 {
    let mut text = documents().and_then(|d| std::fs::read_to_string(d.join(VIDEO)).ok()).unwrap_or_default();
    if let Some(kept) = note().and_then(|n| kept(&n)) {
        text = video_settings(&text, &kept);
    }
    text.lines().filter(|l| l.contains("setting.")).flat_map(str::bytes).fold(0x811c9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x01000193))
}

/// Where yours are written down for as long as they could be wrong.
fn note() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("PartyUp").join("split-size.txt"))
}

fn video_setting(text: &str, name: &str) -> Option<u32> {
    text.lines().find_map(|l| l.trim().strip_prefix("\"setting.")?.strip_prefix(name)?.strip_prefix('"')?.trim().trim_matches('"').parse().ok())
}

fn kept(note: &Path) -> Option<Vec<(&'static str, u32)>> {
    let all: Vec<u32> = std::fs::read_to_string(note).ok()?.split_whitespace().filter_map(|v| v.parse().ok()).collect();
    (all.len() == SAVED.len()).then(|| SAVED.into_iter().zip(all).collect())
}

/// Right before the size changes for the first time.
pub fn keep_video() {
    let Some((note, file)) = note().zip(documents()) else { return };
    if note.exists() {
        return;
    }
    let text = std::fs::read_to_string(file.join(VIDEO)).unwrap_or_default();
    YOUR_TEXTURES.store(video_setting(&text, TEXTURES).unwrap_or(0), Relaxed);
    let all: Option<Vec<String>> = SAVED.iter().map(|n| video_setting(&text, n).map(|v| v.to_string())).collect();
    let Some(all) = all else { return };
    let _ = note.parent().map(std::fs::create_dir_all);
    if let Err(e) = std::fs::write(&note, all.join(" ")) {
        log::warn!("[split] your graphics settings weren't written down: {e}");
    }
}

/// You play in the game's own full screen, whatever its window looks like at the moment.
pub fn whole_screen() -> bool {
    let windowed = std::env::args().any(|a| ["-window", "-windowed", "-sw", "-startwindowed"].contains(&a.to_lowercase().as_str()));
    !windowed && note().and_then(|n| kept(&n)).is_some_and(|all| all.contains(&("fullscreen", 1)))
}

/// Puts yours back. `done`: the screen isn't split anymore, so nothing changes them after this.
pub fn mend_video(done: bool) {
    let Some((note, file)) = note().zip(documents()) else { return };
    if !note.exists() {
        return;
    }
    let file = file.join(VIDEO);
    if let Some((text, mut own)) = std::fs::read_to_string(&file).ok().zip(kept(&note)) {
        // You picked other ones in the meantime.
        if let Some(new) = video_setting(&text, TEXTURES).filter(|v| v % 1000 != 7) {
            own.iter_mut().filter(|(n, _)| *n == TEXTURES).for_each(|(_, v)| *v = new);
            YOUR_TEXTURES.store(new, Relaxed);
        }
        if own.iter().any(|(n, v)| video_setting(&text, n) != Some(*v)) {
            if let Err(e) = std::fs::write(&file, video_settings(&text, &own)) {
                log::warn!("[split] your graphics settings aren't back: {e}");
                return;
            }
            log::info!("[split] your graphics settings are the way they were");
        }
    }
    if done {
        let _ = std::fs::remove_file(note);
    }
}

const SILENT: [&str; 4] = ["sound_volume_music_game", "sound_volume_music_lobby", "sound_volume_dialogue", "voice_enabled"];

/// `<name> "<value>"`, one on each line.
fn setting(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix(' ').map(|v| v.trim().trim_matches('"').to_string()))
}

fn with_settings(text: &str, own: &[(&str, &str)]) -> String {
    let name = |l: &str| l.split_whitespace().next().unwrap_or("").to_string();
    let mut out: String = text.lines().filter(|l| !own.iter().any(|(n, _)| *n == name(l))).map(|l| format!("{l}\n")).collect();
    for (n, v) in own {
        out.push_str(&format!("{n} \"{v}\"\n"));
    }
    out
}

/// `"setting.<name>" "<value>"`, one on each line.
fn video_settings(text: &str, own: &[(&str, u32)]) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let name = line.trim().strip_prefix("\"setting.").and_then(|l| l.split('"').next()).unwrap_or("");
        match own.iter().find(|(n, _)| *n == name) {
            Some((n, v)) => out.push_str(&format!("\t\"setting.{n}\"\t\t\"{v}\"")),
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------- your window

/// The game's picture changes, and the window doesn't: for as long as anybody else is on the couch.
static STAYS: AtomicBool = AtomicBool::new(false);
static SET_POS: AtomicUsize = AtomicUsize::new(0);
static STYLE: AtomicUsize = AtomicUsize::new(0);
static SHOW: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// While the game draws a smaller picture, its window stays the size it is.
unsafe extern "system" fn stay(window: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> BOOL {
    if STAYS.load(Relaxed) && crate::window::find() == Some(window) {
        return 1;
    }
    SetWindowPos(window, after, x, y, w, h, flags)
}

/// Its border stays, too.
unsafe extern "system" fn style(window: HWND, what: i32, new: isize) -> isize {
    if (what == GWL_STYLE || what == GWL_EXSTYLE) && STAYS.load(Relaxed) && crate::window::find() == Some(window) {
        return GetWindowLongPtrW(window, what);
    }
    SetWindowLongPtrW(window, what, new)
}

unsafe extern "system" fn show(window: HWND, how: i32) -> BOOL {
    if STAYS.load(Relaxed) && crate::window::find() == Some(window) {
        return 1;
    }
    ShowWindow(window, how)
}

static CLIENT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// The size of what your game should draw, width and height.
static WANT: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// The game goes by its window when it decides how big its picture is.
unsafe extern "system" fn inside(window: HWND, to: *mut RECT) -> BOOL {
    let r = GetClientRect(window, to);
    let (w, h) = (WANT[0].load(Relaxed) as i32, WANT[1].load(Relaxed) as i32);
    if r != 0 && w > 0 && h > 0 && draw::on() && crate::window::find() == Some(window) {
        (*to).right = w;
        (*to).bottom = h;
    }
    r
}

fn hold(on: bool) {
    STAYS.store(on, SeqCst);
    let (engine, materials) = (hook::module("engine.dll"), hook::module("materialsystem_dx11.dll"));
    unsafe {
        if on && SET_POS.load(Relaxed) == 0 {
            SET_POS.store(hook::redirect(engine, "SetWindowPos", stay as *const () as usize).unwrap_or(0), Relaxed);
            STYLE.store(hook::redirect(engine, "SetWindowLongPtrW", style as *const () as usize).unwrap_or(0), Relaxed);
            for (i, library) in [engine, materials].into_iter().enumerate() {
                SHOW[i].store(hook::redirect(library, "ShowWindow", show as *const () as usize).unwrap_or(0), Relaxed);
                CLIENT[i].store(hook::redirect(library, "GetClientRect", inside as *const () as usize).unwrap_or(0), Relaxed);
            }
        } else if !on && SET_POS.load(Relaxed) != 0 {
            hook::redirect(engine, "SetWindowPos", SET_POS.swap(0, Relaxed));
            let was = STYLE.swap(0, Relaxed);
            if was != 0 {
                hook::redirect(engine, "SetWindowLongPtrW", was);
            }
            for (i, library) in [engine, materials].into_iter().enumerate() {
                for (name, was) in [("ShowWindow", &SHOW[i]), ("GetClientRect", &CLIENT[i])] {
                    let was = was.swap(0, Relaxed);
                    if was != 0 {
                        hook::redirect(library, name, was);
                    }
                }
            }
        }
    }
}

/// The size of what's in your window, and whether it's a window or the game has the whole screen.
pub fn window() -> Option<(u32, u32, bool)> {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    let window = crate::window::find()?;
    let (mut r, mut state) = (unsafe { std::mem::zeroed() }, 0);
    let known = unsafe {
        GetClientRect(window, &mut r);
        SHQueryUserNotificationState(&mut state) == 0
    };
    let whole = known && state == QUNS_RUNNING_D3D_FULL_SCREEN && unsafe { GetForegroundWindow() } == window;
    (r.right > 0 && r.bottom > 0).then_some((r.right as u32, r.bottom as u32, !whole))
}

/// How often the monitor your window is on shows a new picture, in a thousand seconds. 0: nobody knows.
pub fn rate() -> u32 {
    use windows_sys::Win32::Graphics::Gdi::*;
    let Some(window) = crate::window::find() else { return 0 };
    unsafe {
        let mut m: MONITORINFOEXW = std::mem::zeroed();
        m.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut m as *mut _ as _) == 0 {
            return 0;
        }
        let mut how: DEVMODEW = std::mem::zeroed();
        how.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        let ok = EnumDisplaySettingsW(m.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut how) != 0;
        // 59.94 is 59 here, and 0 and 1 mean that it's up to the monitor.
        if ok && how.dmDisplayFrequency > 1 { (how.dmDisplayFrequency + 1) * 1000 } else { 0 }
    }
}

/// Somebody else sits down: PartyUp is in between from now on, for the pictures, the controllers and the
/// mouse. Nothing looks different yet. False: this game or this PC does something in another way.
pub fn open() -> bool {
    let ok = draw::open() && pads::take();
    if ok {
        mouse::open();
    }
    ok
}

/// Shares the window like this, with pictures of this size. The scripts then tell the game about its new size.
pub fn arrange(to: &Layout, size: (u32, u32)) {
    keep_video();
    hold(true);
    layout::set(to.two(), &to.players[1..]);
    WANT[0].store(if to.split() { size.0 } else { 0 }, Relaxed);
    WANT[1].store(size.1, Relaxed);
    draw::split(to.split());
    let mine = layout::now(to.window)[0].1;
    mouse::set(layout::fit(size, &mine), size);
}

/// The screen isn't split anymore, and the game draws its whole window again.
pub fn rest() {
    hold(false);
    mend_video(true);
}

/// Nobody else is there.
pub fn close() {
    draw::close();
    mouse::close();
    pads::give_back();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_the_old_functions_can_use() {
        let all = Path::new("C:\\ProgramData");
        let at = |yours: &str| home_in(Path::new(yours), all, 2).unwrap();
        assert_eq!(at("C:\\Users\\Alex\\AppData\\Local"), Path::new("C:\\Users\\Alex\\AppData\\Local\\PartyUp\\Players\\2"));
        // Letters no PC has all of, and one that Windows would quietly turn into a plain a.
        let (greek, macron) = (at("C:\\Users\\\u{39e}\u{6f22}\u{5d0}\\AppData\\Local"), at("C:\\Users\\D\u{101}na\u{6f22}\\AppData\\Local"));
        assert!(greek.starts_with("C:\\ProgramData\\PartyUp") && macron.starts_with("C:\\ProgramData\\PartyUp") && greek != macron);
        assert!(greek.ends_with("2") && greek.to_string_lossy().is_ascii());
    }

    #[test]
    fn one_sound_and_the_rest_is_theirs() {
        let text = "sound_volume \"0.4\"\nname \"Ann\"\nvoice_enabled \"1\"\nsound_volume_sfx \"0.7\"\n";
        assert_eq!(setting(text, "sound_volume").as_deref(), Some("0.4"), "not sound_volume_sfx");
        let new = with_settings(text, &[("sound_volume", "0.8"), ("voice_enabled", "0")]);
        assert_eq!(new, "name \"Ann\"\nsound_volume_sfx \"0.7\"\nsound_volume \"0.8\"\nvoice_enabled \"0\"\n");
        assert_eq!(with_settings(&new, &[("sound_volume", "0.8"), ("voice_enabled", "0")]), new);
    }

    #[test]
    fn a_folder_that_points_to_yours() {
        let base = std::env::temp_dir().join(format!("partyup-split-{}", std::process::id()));
        let r2 = base.join("R2 Northstar");
        for d in ["mods/Northstar.Client", "packages/x-PartyUp-1.0.0/plugins", "plugins", "runtime/compiled"] {
            std::fs::create_dir_all(r2.join(d)).unwrap();
        }
        for f in ["Northstar.dll", "enabledmods.json", "mods/Northstar.Client/mod.json", "runtime/compiled/x"] {
            std::fs::write(r2.join(f), f).unwrap();
        }
        for _ in 0..2 {
            // The second time over what the first one left.
            let own = folder(&r2, 2).unwrap();
            assert_eq!(std::fs::read_to_string(own.join("mods/Northstar.Client/mod.json")).unwrap(), "mods/Northstar.Client/mod.json");
            assert!(own.join("packages/x-PartyUp-1.0.0/plugins").is_dir() && own.join("Northstar.dll").is_file());
            assert_eq!(std::fs::read_dir(own.join("runtime")).unwrap().count(), 0);
        }
        remove(&r2.join(FOLDER).join("2")).unwrap();
        assert!(!r2.join(FOLDER).join("2").exists());
        assert!(r2.join("mods/Northstar.Client/mod.json").is_file() && r2.join("packages/x-PartyUp-1.0.0/plugins").is_dir() && r2.join("runtime/compiled/x").is_file(), "yours are still there");
        // The same plugins, but nothing says twice on Discord what you play.
        for f in ["PartyUp.dll", "DiscordRPC.dll"] {
            std::fs::write(r2.join("plugins").join(f), f).unwrap();
        }
        let own = folder(&r2, 3).unwrap();
        assert!(own.join("plugins/PartyUp.dll").is_file() && !own.join("plugins/DiscordRPC.dll").exists());
        remove(&own).unwrap();
        assert!(!own.exists() && r2.join("plugins/PartyUp.dll").is_file() && r2.join("plugins/DiscordRPC.dll").is_file());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_long_folder_gets_a_short_name() {
        let base = std::env::temp_dir().join(format!("partyup-short-{}", std::process::id()));
        let home = base.join("2");
        let deep = base.join("Thunderstore Mod Manager/DataFolder/Titanfall2/profiles/Friday Night with Everybody/R2Northstar/partyup-players/2");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(deep.join("Northstar.dll"), "x").unwrap();
        for _ in 0..2 {
            let to = short(deep.clone(), &home);
            assert!(to == home.join(SHORT) && to.join("Northstar.dll").is_file());
        }
        assert_eq!(short(PathBuf::from("C:\\Games\\Titanfall2\\R2Northstar\\partyup-players\\2"), &home), Path::new("C:\\Games\\Titanfall2\\R2Northstar\\partyup-players\\2"));
        assert!(!home.join(SHORT).exists(), "the one from last time is gone");
        short(deep.clone(), &home);
        std::fs::remove_dir_all(&home).unwrap();
        assert!(deep.join("Northstar.dll").is_file(), "deleting their settings doesn't go through it");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn only_the_window_changes_in_the_graphics_settings() {
        let text = "\"VideoConfig\"\n{\n\t\"setting.defaultres\"\t\t\"2560\"\n\t\"setting.defaultresheight\"\t\t\"1440\"\n\t\"setting.shadow_enable\"\t\t\"1\"\n}\n";
        let new = video_settings(text, &[("defaultres", 960), ("defaultresheight", 540)]);
        assert_eq!(new, text.replace("2560", "960").replace("1440", "540"));
        assert_eq!((video_setting(text, "defaultres"), video_setting(text, "defaultresheight"), video_setting(text, "fullscreen")), (Some(2560), Some(1440), None));
        assert_eq!(video_settings(&new, &[("defaultres", 2560), ("defaultresheight", 1440)]), text);
    }
}
