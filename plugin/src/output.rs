//! Which speakers the game plays on, for its Audio settings (helper only).
//!
//! This is Windows' own setting, the "Output device" next to an app in the Volume Mixer, so it
//! also shows there and Windows remembers it. The game moves to the new device by itself. Windows
//! has no official way for a program to set it, so it's asked in a second copy of this program:
//! if a future Windows changes it, only that copy fails.

use std::ffi::c_void;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use crate::audio::{self, Device, Kind};

const LIMIT: Duration = Duration::from_secs(5);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// What the Audio settings page shows.
#[derive(Clone, Default, PartialEq)]
pub struct Outputs {
    pub devices: Vec<Device>,
    /// The one in use. "" is Windows' default.
    pub picked: String,
    pub error: String,
}

/// Lists the devices and, with `pick`, changes to that one first. Answers once.
pub fn ask(game: u32, pick: Option<String>) -> Receiver<Outputs> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut out = Outputs { devices: audio::devices(Kind::Speaker), ..Default::default() };
        match second_copy(game, pick.as_deref()) {
            Ok(picked) => out.picked = picked,
            Err(e) => {
                log::info!("[audio output] {e}");
                out.error = e;
            }
        }
        let _ = tx.send(out);
    });
    rx
}

fn second_copy(game: u32, pick: Option<&str>) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .args(["--game-output", &game.to_string(), pick.unwrap_or("?")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(t!("output.windows_didnt_answer").into());
            }
        }
    }
    let mut text = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut text);
    }
    match text.trim().split_once(' ').unwrap_or((text.trim(), "")) {
        ("OK", id) => Ok(id.trim().to_string()),
        ("ERR", why) => Err(why.trim().to_string()),
        _ => Err(t!("output.windows_stopped_it").into()),
    }
}

// ---------------------------------------------------------------- the second copy

/// `PartyUpSteam.exe --game-output <pid> <device id, "" for the default, or ? to only look>`.
pub fn main(game: u32, pick: &str) -> i32 {
    match unsafe { change(game, pick) } {
        Ok(id) => {
            println!("OK {id}");
            0
        }
        Err(e) => {
            println!("ERR {e}");
            1
        }
    }
}

/// A device ID the way this setting wants it.
fn long_id(id: &str) -> Option<String> {
    let ok = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    ok.then(|| format!("\\\\?\\SWD#MMDEVAPI#{{0.0.0.00000000}}.{{{id}}}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}"))
}

/// The other way round.
fn short_id(long: &str) -> String {
    let id = long.split("}.{").nth(1).and_then(|r| r.split('}').next()).unwrap_or("").to_ascii_lowercase();
    if long_id(&id).is_some() { id } else { String::new() }
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

/// The setting's own interface: Windows 11, then Windows 10, then its first versions.
const SETTINGS: [Guid; 3] = [
    Guid(0xab3d4648, 0xe242, 0x459f, [0xb0, 0x2f, 0x54, 0x1c, 0x70, 0x30, 0x63, 0x24]),
    Guid(0x2a59116d, 0x6c4f, 0x45e0, [0xa7, 0x4f, 0x70, 0x7e, 0x3f, 0xef, 0x92, 0x58]),
    Guid(0x32aa8e18, 0x6496, 0x4e24, [0x9f, 0x94, 0xb8, 0x00, 0xe7, 0xec, 0xcc, 0x45]),
];
const SET: usize = 25;
const GET: usize = 26;
const RENDER: i32 = 0;
/// Games and music. Calls keep the device Windows uses for calls.
const ROLES: [i32; 2] = [1, 0];

type Hstring = *mut c_void;
type SetFn = unsafe extern "system" fn(*mut c_void, u32, i32, i32, Hstring) -> i32;
type GetFn = unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut Hstring) -> i32;

unsafe fn change(game: u32, pick: &str) -> Result<String, String> {
    let wide = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let too_old = |_| t!("output.this_windows_cant_set_an").to_string();
    // Not there before Windows 8, and this program has to start anyway.
    let lib = libloading::Library::new("combase.dll").map_err(too_old)?;
    let init: libloading::Symbol<unsafe extern "system" fn(i32) -> i32> = lib.get(b"RoInitialize\0").map_err(too_old)?;
    let factory: libloading::Symbol<unsafe extern "system" fn(Hstring, *const Guid, *mut *mut c_void) -> i32> = lib.get(b"RoGetActivationFactory\0").map_err(too_old)?;
    let create: libloading::Symbol<unsafe extern "system" fn(*const u16, u32, *mut Hstring) -> i32> = lib.get(b"WindowsCreateString\0").map_err(too_old)?;
    let buffer: libloading::Symbol<unsafe extern "system" fn(Hstring, *mut u32) -> *const u16> = lib.get(b"WindowsGetStringRawBuffer\0").map_err(too_old)?;
    let text = |s: &str| {
        let w = wide(s);
        let mut h: Hstring = std::ptr::null_mut();
        create(w.as_ptr(), w.len() as u32, &mut h);
        h
    };

    init(1);
    let class = text("Windows.Media.Internal.AudioPolicyConfig");
    let mut settings: *mut c_void = std::ptr::null_mut();
    let mut result = 0;
    for id in &SETTINGS {
        result = factory(class, id, &mut settings);
        if result >= 0 && !settings.is_null() {
            break;
        }
        settings = std::ptr::null_mut();
    }
    if settings.is_null() {
        return Err(t!("output.this_windows_cant_set_an_apps_output", result = format_args!("{:#x}", result)));
    }
    let table = *(settings as *const *const *const c_void);

    if pick != "?" {
        // Nothing at all means Windows' default.
        let device = if pick.is_empty() { std::ptr::null_mut() } else { text(&long_id(pick).ok_or(t!("output.windows_has_no_id_for"))?) };
        let set: SetFn = std::mem::transmute(*table.add(SET));
        for role in ROLES {
            let r = set(settings, game, RENDER, role, device);
            if r < 0 {
                return Err(t!("output.windows_didnt_take_it", r = format_args!("{:#x}", r)));
            }
        }
    }

    let get: GetFn = std::mem::transmute(*table.add(GET));
    let mut now: Hstring = std::ptr::null_mut();
    if get(settings, game, RENDER, ROLES[0], &mut now) < 0 || now.is_null() {
        return Ok(String::new());
    }
    let mut len = 0u32;
    let start = buffer(now, &mut len);
    Ok(short_id(&String::from_utf16_lossy(std::slice::from_raw_parts(start, len as usize))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_ids_both_ways() {
        let id = "8f2c1a30-0b1d-4c5e-9f00-1234567890ab";
        let long = long_id(id).unwrap();
        assert_eq!(long, "\\\\?\\SWD#MMDEVAPI#{0.0.0.00000000}.{8f2c1a30-0b1d-4c5e-9f00-1234567890ab}#{e6327cad-dcec-4949-ae8a-991e976a79d2}");
        assert_eq!(short_id(&long), id);
        assert_eq!(short_id(&long.to_uppercase()), id);
        assert!(long_id("Speakers (Realtek)").is_none() && long_id("").is_none());
        for bad in ["", "junk", "}.{", "a}.{b}"] {
            assert_eq!(short_id(bad), "");
        }
    }
}
