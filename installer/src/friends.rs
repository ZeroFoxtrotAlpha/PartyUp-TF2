//! Which Steam friends are in Titanfall 2 right now, read from the running Steam client.
//!
//! This runs in a separate, short-lived copy of the manager (`/friends`), for two reasons: a
//! surprise from Steam's library can't take the window down with it, and nothing stays connected
//! to Steam. It never says which game it's for, so Steam doesn't show you as playing.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::time::Duration;

/// Names of friends in Titanfall 2. None when Steam isn't there to ask.
pub fn playing() -> Option<Vec<String>> {
    crate::sys::ask_own("/friends", Duration::from_secs(10)).map(|t| parse(&t))
}

fn parse(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text.lines().map(|l| l.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()).filter(|l| !l.is_empty()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// The `/friends` side: prints one name per line. Exit code 0 when Steam answered.
pub fn child_main() -> i32 {
    // friends.txt in a test folder.
    let read = match crate::sys::test_folder() {
        Some(dir) => std::fs::read_to_string(dir.join("friends.txt")).map(|t| t.lines().map(str::to_string).collect()).map_err(|e| e.to_string()),
        None => read_from_steam(),
    };
    match read {
        Ok(names) => {
            use std::io::Write;
            let _ = std::io::stdout().write_all(names.join("\n").as_bytes());
            0
        }
        Err(_) => 2,
    }
}

type Object = *mut *const *const c_void;
type Create = unsafe extern "C" fn(*const c_char, *mut c_int) -> Object;

/// The way into Steam's library, which stays loaded until this short-lived copy ends.
#[cfg(windows)]
fn steam_library() -> Result<Create, String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};
    let dll = crate::sys::user_value("Software\\Valve\\Steam\\ActiveProcess", "SteamClientDll64")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| crate::core::steam_dir().map(|d| d.join("steamclient64.dll")).filter(|p| p.is_file()))
        .ok_or("no Steam")?;
    let wide: Vec<u16> = dll.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let lib = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if lib.is_null() {
            return Err("steamclient64.dll didn't load".into());
        }
        Ok(std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(GetProcAddress(lib, c"CreateInterface".as_ptr() as _).ok_or("no CreateInterface")?))
    }
}

#[cfg(not(windows))]
fn steam_library() -> Result<Create, String> {
    use std::os::unix::ffi::OsStrExt;
    let steam = crate::core::steam_dir().ok_or("no Steam")?;
    let file = steam.join("linux64").join("steamclient.so");
    let name = std::ffi::CString::new(file.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    unsafe {
        let lib = libc::dlopen(name.as_ptr(), libc::RTLD_NOW);
        if lib.is_null() {
            return Err("steamclient.so didn't load".into());
        }
        let create = libc::dlsym(lib, c"CreateInterface".as_ptr());
        if create.is_null() {
            return Err("no CreateInterface".into());
        }
        Ok(std::mem::transmute::<*mut c_void, Create>(create))
    }
}

fn read_from_steam() -> Result<Vec<String>, String> {
    /// FriendGameInfo_t
    #[repr(C)]
    struct GameInfo {
        game: u64,
        ip: u32,
        port: u16,
        query: u16,
        lobby: u64,
    }
    const FRIENDS: c_int = 4; // k_EFriendFlagImmediate

    let create = steam_library()?;

    // Function positions in Valve's public headers: ISteamClient (isteamclient.h) and
    // ISteamFriends 017 (isteamfriends.h). Steam keeps old interface versions working.
    unsafe {
        let method = |object: Object, index: usize| *(*object).add(index);
        let client = create(c"SteamClient020".as_ptr(), std::ptr::null_mut());
        if client.is_null() {
            return Err("no SteamClient020".into());
        }
        let create_pipe: unsafe extern "C" fn(Object) -> i32 = std::mem::transmute(method(client, 0));
        let release_pipe: unsafe extern "C" fn(Object, i32) -> bool = std::mem::transmute(method(client, 1));
        let connect: unsafe extern "C" fn(Object, i32) -> i32 = std::mem::transmute(method(client, 2));
        let release_user: unsafe extern "C" fn(Object, i32, i32) = std::mem::transmute(method(client, 4));
        let get_friends: unsafe extern "C" fn(Object, i32, i32, *const c_char) -> Object = std::mem::transmute(method(client, 8));

        let pipe = create_pipe(client);
        if pipe == 0 {
            return Err("Steam isn't running".into());
        }
        let user = connect(client, pipe);
        let friends = if user == 0 { std::ptr::null_mut() } else { get_friends(client, user, pipe, c"SteamFriends017".as_ptr()) };
        let mut names = Vec::new();
        if !friends.is_null() {
            let count: unsafe extern "C" fn(Object, c_int) -> c_int = std::mem::transmute(method(friends, 3));
            // Returns a CSteamID, a class. Windows passes the place to put it as a hidden argument, and
            // on Linux it comes back like a number.
            #[cfg(windows)]
            let by_index = |i: c_int| {
                let by_index: unsafe extern "C" fn(Object, *mut u64, c_int, c_int) -> *mut u64 = std::mem::transmute(method(friends, 4));
                let mut id = 0u64;
                by_index(friends, &mut id, i, FRIENDS);
                id
            };
            #[cfg(not(windows))]
            let by_index = |i: c_int| {
                let by_index: unsafe extern "C" fn(Object, c_int, c_int) -> u64 = std::mem::transmute(method(friends, 4));
                by_index(friends, i, FRIENDS)
            };
            let name_of: unsafe extern "C" fn(Object, u64) -> *const c_char = std::mem::transmute(method(friends, 7));
            let game_of: unsafe extern "C" fn(Object, u64, *mut GameInfo) -> bool = std::mem::transmute(method(friends, 8));
            for i in 0..count(friends, FRIENDS).clamp(0, 5000) {
                let id = by_index(i);
                let mut game: GameInfo = std::mem::zeroed();
                // The low 24 bits of a game id are the app id.
                if id != 0 && game_of(friends, id, &mut game) && (game.game & 0xFF_FFFF) as u32 == crate::core::TF2_APPID {
                    let name = name_of(friends, id);
                    if !name.is_null() {
                        names.push(CStr::from_ptr(name).to_string_lossy().into_owned());
                    }
                }
            }
        }
        if user != 0 {
            release_user(client, pipe, user);
        }
        release_pipe(client, pipe);
        if friends.is_null() {
            return Err("Steam isn't signed in".into());
        }
        Ok(names)
    }
}
