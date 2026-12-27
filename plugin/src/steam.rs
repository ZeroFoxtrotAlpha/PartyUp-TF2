//! Minimal Steamworks binding loaded at runtime from steam_api64.dll.
//! Only the flat C functions PartyUp needs; signatures match Steamworks SDK 1.6x steam_api_flat.h.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::PathBuf;

pub const TITANFALL2_APPID: &str = "1237970";

// callback ids
pub const CB_GAME_LOBBY_JOIN_REQUESTED: c_int = 300 + 33;
pub const CB_RICH_PRESENCE_JOIN_REQUESTED: c_int = 300 + 37;
pub const CB_LOBBY_INVITE: c_int = 500 + 3;
pub const CB_LOBBY_ENTER: c_int = 500 + 4;
pub const CB_LOBBY_DATA_UPDATE: c_int = 500 + 5;
pub const CB_LOBBY_CHAT_UPDATE: c_int = 500 + 6;
pub const CB_LOBBY_CHAT_MSG: c_int = 500 + 7;
pub const CB_LOBBY_KICKED: c_int = 500 + 12;
pub const CB_LOBBY_CREATED: c_int = 500 + 13;
pub const CB_API_CALL_COMPLETED: c_int = 700 + 3;

const RELAY: &[u8] = b"SteamAPI_SteamNetworkingMessages_SteamAPI_v002\0";
const RELAY_UTILS: &[u8] = b"SteamAPI_SteamNetworkingUtils_SteamAPI_v004\0";

pub const LOBBY_TYPE_FRIENDS_ONLY: c_int = 1;
pub const CHAT_ENTRY_MSG: c_int = 1;
pub const ENTER_RESPONSE_SUCCESS: u32 = 1;

// callback structs (Windows uses #pragma pack(8), which matches repr(C) here)
#[repr(C)]
pub struct CallbackMsg {
    pub user: i32,
    pub callback: c_int,
    pub param: *mut u8,
    pub param_size: c_int,
}
#[repr(C)]
pub struct ApiCallCompleted {
    pub call: u64,
    pub callback: c_int,
    pub param_size: u32,
}
#[repr(C)]
pub struct LobbyCreated {
    pub result: c_int,
    pub lobby: u64,
}
#[repr(C)]
pub struct LobbyEnter {
    pub lobby: u64,
    pub permissions: u32,
    pub locked: bool,
    pub response: u32,
}
#[repr(C)]
pub struct LobbyInvite {
    pub user: u64,
    pub lobby: u64,
    pub game: u64,
}
#[repr(C)]
pub struct LobbyDataUpdate {
    pub lobby: u64,
    pub member: u64,
    pub success: u8,
}
#[repr(C)]
pub struct LobbyChatUpdate {
    pub lobby: u64,
    pub changed: u64,
    pub making_change: u64,
    pub state: u32,
}
#[repr(C)]
pub struct LobbyChatMsg {
    pub lobby: u64,
    pub user: u64,
    pub entry_type: u8,
    pub chat_id: u32,
}
#[repr(C)]
pub struct LobbyKicked {
    pub lobby: u64,
    pub admin: u64,
    pub disconnect: u8,
}
#[repr(C)]
pub struct GameLobbyJoinRequested {
    pub lobby: u64,
    pub friend: u64,
}
#[repr(C)]
pub struct RichPresenceJoinRequested {
    pub friend: u64,
    pub connect: [c_char; 256],
}

type P = *mut c_void;

pub struct Steam {
    _lib: Library,
    pub pipe: i32,
    mm: P,
    fr: P,
    us: P,
    run_frame: unsafe extern "C" fn(i32),
    next_cb: unsafe extern "C" fn(i32, *mut CallbackMsg) -> bool,
    free_cb: unsafe extern "C" fn(i32),
    call_result: unsafe extern "C" fn(i32, u64, *mut c_void, c_int, c_int, *mut bool) -> bool,
    create_lobby: unsafe extern "C" fn(P, c_int, c_int) -> u64,
    join_lobby: unsafe extern "C" fn(P, u64) -> u64,
    leave_lobby: unsafe extern "C" fn(P, u64),
    num_members: unsafe extern "C" fn(P, u64) -> c_int,
    member_by_index: unsafe extern "C" fn(P, u64, c_int) -> u64,
    get_data: unsafe extern "C" fn(P, u64, *const c_char) -> *const c_char,
    set_data: unsafe extern "C" fn(P, u64, *const c_char, *const c_char) -> bool,
    request_data: unsafe extern "C" fn(P, u64) -> bool,
    send_chat: unsafe extern "C" fn(P, u64, *const c_void, c_int) -> bool,
    chat_entry: unsafe extern "C" fn(P, u64, c_int, *mut u64, *mut c_void, c_int, *mut c_int) -> c_int,
    get_owner: unsafe extern "C" fn(P, u64) -> u64,
    persona_name: unsafe extern "C" fn(P) -> *const c_char,
    friend_name: unsafe extern "C" fn(P, u64) -> *const c_char,
    invite_dialog: unsafe extern "C" fn(P, u64),
    set_rp: unsafe extern "C" fn(P, *const c_char, *const c_char) -> bool,
    clear_rp: unsafe extern "C" fn(P),
    my_id: unsafe extern "C" fn(P) -> u64,
    friend_count: unsafe extern "C" fn(P, c_int) -> c_int,
    friend_by_index: unsafe extern "C" fn(P, c_int, c_int) -> u64,
    persona_state: unsafe extern "C" fn(P, u64) -> c_int,
    game_played: unsafe extern "C" fn(P, u64, *mut FriendGameInfo) -> bool,
    invite_user: unsafe extern "C" fn(P, u64, u64) -> bool,
    set_owner: unsafe extern "C" fn(P, u64, u64) -> bool,
    set_type: unsafe extern "C" fn(P, u64, c_int) -> bool,
    set_member_data: unsafe extern "C" fn(P, u64, *const c_char, *const c_char),
    get_member_data: unsafe extern "C" fn(P, u64, u64, *const c_char) -> *const c_char,
}

/// FriendGameInfo_t
#[repr(C)]
pub struct FriendGameInfo {
    pub game_id: u64,
    pub ip: u32,
    pub game_port: u16,
    pub query_port: u16,
    pub lobby: u64,
}

const FRIEND_FLAG_IMMEDIATE: c_int = 0x04;

pub struct Friend {
    pub id: u64,
    pub name: String,
    /// EPersonaState: 0 offline, 1 online, 2 busy, 3 away, 4 snooze, 5 trade, 6 looking to play
    pub state: i32,
    /// Steam game id they're playing, 0 if none
    pub game: u64,
}

// Steam is only touched from the engine thread; the Mutex around it just satisfies Rust.
unsafe impl Send for Steam {}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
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
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        path.parent().map(|p| p.to_path_buf())
    }
}

fn load_library() -> Result<Library, String> {
    // Our own copy lives in <package>/bin so Northstar doesn't try to load it as a plugin.
    let mut tried = Vec::new();
    if let Some(dir) = plugin_dir() {
        for candidate in [dir.join("..").join("bin").join("steam_api64.dll"), dir.join("steam_api64.dll")] {
            if candidate.exists() {
                match unsafe { Library::new(&candidate) } {
                    Ok(lib) => return Ok(lib),
                    Err(e) => tried.push(format!("{}: {e}", candidate.display())),
                }
            }
        }
    }
    unsafe { Library::new("steam_api64.dll") }.map_err(|e| {
        tried.push(format!("steam_api64.dll: {e}"));
        tried.join("; ")
    })
}

macro_rules! sym {
    ($lib:expr, $name:literal) => {
        *$lib.get($name).map_err(|e| format!("missing {}: {e}", String::from_utf8_lossy(&$name[..$name.len() - 1])))?
    };
}

impl Steam {
    pub fn init() -> Result<Steam, String> {
        std::env::set_var("SteamAppId", TITANFALL2_APPID);
        std::env::set_var("SteamGameId", TITANFALL2_APPID);
        // Steam runs in the PartyUpSteam helper, never in the game, so the overlay may
        // draw: with no overlay to hook, Steam shows the invite dialog in its own window.
        let lib = load_library()?;

        unsafe {
            // SDK 1.59+ exports SteamAPI_InitFlat; older DLLs export SteamAPI_Init.
            let ok = if let Ok(init_flat) = lib.get::<unsafe extern "C" fn(*mut c_char) -> c_int>(b"SteamAPI_InitFlat\0") {
                let mut err = [0 as c_char; 1024];
                let res = init_flat(err.as_mut_ptr());
                if res != 0 {
                    return Err(t!("steam.steam_init_failed", res, as_ptr = cstr(err.as_ptr())));
                }
                true
            } else {
                let init: unsafe extern "C" fn() -> bool = sym!(lib, b"SteamAPI_Init\0");
                init()
            };
            if !ok {
                return Err(t!("steam.steam_init_failed_is_steam").into());
            }

            let pipe_fn: unsafe extern "C" fn() -> i32 = sym!(lib, b"SteamAPI_GetHSteamPipe\0");
            let md_init: unsafe extern "C" fn() = sym!(lib, b"SteamAPI_ManualDispatch_Init\0");
            md_init();

            let mm_fn: unsafe extern "C" fn() -> P = sym!(lib, b"SteamAPI_SteamMatchmaking_v009\0");
            let fr_fn: unsafe extern "C" fn() -> P = match lib.get::<unsafe extern "C" fn() -> P>(b"SteamAPI_SteamFriends_v018\0") {
                Ok(f) => *f,
                Err(_) => sym!(lib, b"SteamAPI_SteamFriends_v017\0"),
            };
            let us_fn: unsafe extern "C" fn() -> P = sym!(lib, b"SteamAPI_SteamUser_v023\0");
            let (mm, fr, us) = (mm_fn(), fr_fn(), us_fn());
            if mm.is_null() || fr.is_null() || us.is_null() {
                return Err(t!("steam.steam_init_failed_is_steam").into());
            }

            Ok(Steam {
                pipe: pipe_fn(),
                mm,
                fr,
                us,
                run_frame: sym!(lib, b"SteamAPI_ManualDispatch_RunFrame\0"),
                next_cb: sym!(lib, b"SteamAPI_ManualDispatch_GetNextCallback\0"),
                free_cb: sym!(lib, b"SteamAPI_ManualDispatch_FreeLastCallback\0"),
                call_result: sym!(lib, b"SteamAPI_ManualDispatch_GetAPICallResult\0"),
                create_lobby: sym!(lib, b"SteamAPI_ISteamMatchmaking_CreateLobby\0"),
                join_lobby: sym!(lib, b"SteamAPI_ISteamMatchmaking_JoinLobby\0"),
                leave_lobby: sym!(lib, b"SteamAPI_ISteamMatchmaking_LeaveLobby\0"),
                num_members: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetNumLobbyMembers\0"),
                member_by_index: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetLobbyMemberByIndex\0"),
                get_data: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetLobbyData\0"),
                set_data: sym!(lib, b"SteamAPI_ISteamMatchmaking_SetLobbyData\0"),
                request_data: sym!(lib, b"SteamAPI_ISteamMatchmaking_RequestLobbyData\0"),
                send_chat: sym!(lib, b"SteamAPI_ISteamMatchmaking_SendLobbyChatMsg\0"),
                chat_entry: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetLobbyChatEntry\0"),
                get_owner: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetLobbyOwner\0"),
                persona_name: sym!(lib, b"SteamAPI_ISteamFriends_GetPersonaName\0"),
                friend_name: sym!(lib, b"SteamAPI_ISteamFriends_GetFriendPersonaName\0"),
                invite_dialog: sym!(lib, b"SteamAPI_ISteamFriends_ActivateGameOverlayInviteDialog\0"),
                set_rp: sym!(lib, b"SteamAPI_ISteamFriends_SetRichPresence\0"),
                clear_rp: sym!(lib, b"SteamAPI_ISteamFriends_ClearRichPresence\0"),
                my_id: sym!(lib, b"SteamAPI_ISteamUser_GetSteamID\0"),
                friend_count: sym!(lib, b"SteamAPI_ISteamFriends_GetFriendCount\0"),
                friend_by_index: sym!(lib, b"SteamAPI_ISteamFriends_GetFriendByIndex\0"),
                persona_state: sym!(lib, b"SteamAPI_ISteamFriends_GetFriendPersonaState\0"),
                game_played: sym!(lib, b"SteamAPI_ISteamFriends_GetFriendGamePlayed\0"),
                invite_user: sym!(lib, b"SteamAPI_ISteamMatchmaking_InviteUserToLobby\0"),
                set_owner: sym!(lib, b"SteamAPI_ISteamMatchmaking_SetLobbyOwner\0"),
                set_type: sym!(lib, b"SteamAPI_ISteamMatchmaking_SetLobbyType\0"),
                set_member_data: sym!(lib, b"SteamAPI_ISteamMatchmaking_SetLobbyMemberData\0"),
                get_member_data: sym!(lib, b"SteamAPI_ISteamMatchmaking_GetLobbyMemberData\0"),
                _lib: lib,
            })
        }
    }

    /// This steam_api64.dll has the relay. Asking for its functions would start it, with ports of its own.
    #[allow(dead_code)]
    pub fn has_relay(&self) -> bool {
        unsafe { self._lib.get::<unsafe extern "C" fn() -> P>(RELAY).is_ok() && self._lib.get::<unsafe extern "C" fn() -> P>(RELAY_UTILS).is_ok() }
    }

    /// Steam's networking-messages API (relay), if this steam_api64.dll has it.
    #[allow(dead_code)]
    pub fn relay_api(&self) -> Option<crate::net::RelayApi> {
        unsafe {
            let lib = &self._lib;
            let msgs_fn = lib.get::<unsafe extern "C" fn() -> P>(RELAY).ok()?;
            let utils_fn = lib.get::<unsafe extern "C" fn() -> P>(RELAY_UTILS).ok()?;
            let (msgs, utils) = (msgs_fn(), utils_fn());
            if msgs.is_null() || utils.is_null() {
                return None;
            }
            Some(crate::net::RelayApi {
                msgs,
                utils,
                send: *lib.get(b"SteamAPI_ISteamNetworkingMessages_SendMessageToUser\0").ok()?,
                recv: *lib.get(b"SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel\0").ok()?,
                accept: *lib.get(b"SteamAPI_ISteamNetworkingMessages_AcceptSessionWithUser\0").ok()?,
                close: *lib.get(b"SteamAPI_ISteamNetworkingMessages_CloseSessionWithUser\0").ok()?,
                release: *lib.get(b"SteamAPI_SteamNetworkingMessage_t_Release\0").ok()?,
                init_relay: *lib.get(b"SteamAPI_ISteamNetworkingUtils_InitRelayNetworkAccess\0").ok()?,
                session_info: lib.get(b"SteamAPI_ISteamNetworkingMessages_GetSessionConnectionInfo\0").ok().map(|f| *f),
            })
        }
    }

    /// One of ISteamUtils' functions, if this steam_api64.dll has it. `F` has to be its signature.
    unsafe fn util<F: Copy>(&self, name: &[u8]) -> Option<(P, F)> {
        let utils = self._lib.get::<unsafe extern "C" fn() -> P>(b"SteamAPI_SteamUtils_v010\0").ok()?();
        let f = *self._lib.get::<F>(name).ok()?;
        (!utils.is_null()).then_some((utils, f))
    }
    fn is(&self, name: &[u8]) -> bool {
        unsafe { self.util::<unsafe extern "C" fn(P) -> bool>(name).is_some_and(|(utils, f)| f(utils)) }
    }

    /// True once Steam's overlay is running in this process.
    pub fn overlay_enabled(&self) -> bool {
        self.is(b"SteamAPI_ISteamUtils_IsOverlayEnabled\0")
    }
    /// On a Steam Deck, or in Big Picture: where Steam's own keyboard is the one to type with.
    pub fn wants_keyboard(&self) -> bool {
        self.is(b"SteamAPI_ISteamUtils_IsSteamRunningOnSteamDeck\0") || self.is(b"SteamAPI_ISteamUtils_IsSteamInBigPictureMode\0")
    }
    /// Opens Steam's keyboard for a text box with one line, clear of where that is in the game's
    /// window: x, y, width and height. False if Steam didn't open it.
    pub fn show_keyboard(&self, [x, y, w, h]: [i32; 4]) -> bool {
        type Show = unsafe extern "C" fn(P, c_int, c_int, c_int, c_int, c_int) -> bool;
        const ONE_LINE: c_int = 0;
        unsafe { self.util::<Show>(b"SteamAPI_ISteamUtils_ShowFloatingGamepadTextInput\0").is_some_and(|(utils, f)| f(utils, ONE_LINE, x, y, w, h)) }
    }
    pub fn hide_keyboard(&self) {
        self.is(b"SteamAPI_ISteamUtils_DismissFloatingGamepadTextInput\0");
    }

    /// Pumps Steam and hands each callback (id, payload) to `f`.
    pub fn dispatch(&self, mut f: impl FnMut(&Steam, c_int, &[u8])) {
        unsafe {
            (self.run_frame)(self.pipe);
            let mut msg = CallbackMsg { user: 0, callback: 0, param: std::ptr::null_mut(), param_size: 0 };
            while (self.next_cb)(self.pipe, &mut msg) {
                // Some have nothing to say, and then there may be no address either.
                let data = if msg.param.is_null() { &[] } else { std::slice::from_raw_parts(msg.param, msg.param_size.max(0) as usize) };
                if msg.callback == CB_API_CALL_COMPLETED && data.len() >= std::mem::size_of::<ApiCallCompleted>() {
                    let done = &*(msg.param as *const ApiCallCompleted);
                    let mut buf = vec![0u8; done.param_size as usize];
                    let mut failed = false;
                    if (self.call_result)(self.pipe, done.call, buf.as_mut_ptr() as _, buf.len() as c_int, done.callback, &mut failed) && !failed {
                        f(self, done.callback, &buf);
                    }
                } else {
                    f(self, msg.callback, data);
                }
                (self.free_cb)(self.pipe);
            }
        }
    }

    pub fn me(&self) -> u64 {
        unsafe { (self.my_id)(self.us) }
    }
    pub fn my_name(&self) -> String {
        cstr(unsafe { (self.persona_name)(self.fr) })
    }
    pub fn name_of(&self, id: u64) -> String {
        cstr(unsafe { (self.friend_name)(self.fr, id) })
    }
    pub fn create_lobby(&self, max: i32) -> u64 {
        unsafe { (self.create_lobby)(self.mm, LOBBY_TYPE_FRIENDS_ONLY, max) }
    }
    pub fn join_lobby(&self, lobby: u64) {
        unsafe { (self.join_lobby)(self.mm, lobby) };
    }
    pub fn leave_lobby(&self, lobby: u64) {
        unsafe { (self.leave_lobby)(self.mm, lobby) }
    }
    pub fn members(&self, lobby: u64) -> Vec<u64> {
        unsafe {
            let n = (self.num_members)(self.mm, lobby);
            (0..n).map(|i| (self.member_by_index)(self.mm, lobby, i)).collect()
        }
    }
    pub fn owner(&self, lobby: u64) -> u64 {
        unsafe { (self.get_owner)(self.mm, lobby) }
    }
    pub fn data(&self, lobby: u64, key: &str) -> String {
        let k = CString::new(key).unwrap_or_default();
        cstr(unsafe { (self.get_data)(self.mm, lobby, k.as_ptr()) })
    }
    pub fn set_data(&self, lobby: u64, key: &str, value: &str) -> bool {
        let (k, v) = (CString::new(key).unwrap_or_default(), CString::new(value).unwrap_or_default());
        unsafe { (self.set_data)(self.mm, lobby, k.as_ptr(), v.as_ptr()) }
    }
    /// Asks for the data of a lobby we're not in (one we're invited to).
    pub fn request_data(&self, lobby: u64) {
        unsafe { (self.request_data)(self.mm, lobby) };
    }
    pub fn set_owner(&self, lobby: u64, user: u64) -> bool {
        unsafe { (self.set_owner)(self.mm, lobby, user) }
    }
    /// ELobbyType: 0 private (invite only), 1 friends only
    /// How many can be in it. An older Steam library may not have this.
    pub fn set_limit(&self, lobby: u64, most: i32) -> bool {
        type F = unsafe extern "C" fn(P, u64, c_int) -> bool;
        unsafe { self._lib.get::<F>(b"SteamAPI_ISteamMatchmaking_SetLobbyMemberLimit\0").is_ok_and(|f| f(self.mm, lobby, most)) }
    }
    pub fn set_type(&self, lobby: u64, lobby_type: i32) -> bool {
        unsafe { (self.set_type)(self.mm, lobby, lobby_type) }
    }
    pub fn set_member_data(&self, lobby: u64, key: &str, value: &str) {
        let (k, v) = (CString::new(key).unwrap_or_default(), CString::new(value).unwrap_or_default());
        unsafe { (self.set_member_data)(self.mm, lobby, k.as_ptr(), v.as_ptr()) }
    }
    pub fn member_data(&self, lobby: u64, user: u64, key: &str) -> String {
        let k = CString::new(key).unwrap_or_default();
        cstr(unsafe { (self.get_member_data)(self.mm, lobby, user, k.as_ptr()) })
    }
    pub fn send_chat(&self, lobby: u64, msg: &str) -> bool {
        let c = CString::new(msg).unwrap_or_default();
        let bytes = c.as_bytes_with_nul();
        unsafe { (self.send_chat)(self.mm, lobby, bytes.as_ptr() as _, bytes.len() as c_int) }
    }
    /// (sender, text) for a chat message id
    pub fn chat_entry(&self, lobby: u64, id: u32) -> Option<(u64, String)> {
        let mut user = 0u64;
        let mut kind: c_int = 0;
        let mut buf = vec![0u8; 4096];
        let len = unsafe { (self.chat_entry)(self.mm, lobby, id as c_int, &mut user, buf.as_mut_ptr() as _, buf.len() as c_int, &mut kind) };
        if len <= 0 || kind != CHAT_ENTRY_MSG {
            return None;
        }
        buf.truncate(len as usize);
        while buf.last() == Some(&0) {
            buf.pop();
        }
        Some((user, String::from_utf8_lossy(&buf).into_owned()))
    }
    pub fn friends(&self) -> Vec<Friend> {
        unsafe {
            let n = (self.friend_count)(self.fr, FRIEND_FLAG_IMMEDIATE);
            (0..n.max(0))
                .map(|i| {
                    let id = (self.friend_by_index)(self.fr, i, FRIEND_FLAG_IMMEDIATE);
                    let mut info = FriendGameInfo { game_id: 0, ip: 0, game_port: 0, query_port: 0, lobby: 0 };
                    let game = if (self.game_played)(self.fr, id, &mut info) { info.game_id } else { 0 };
                    Friend { id, name: self.name_of(id), state: (self.persona_state)(self.fr, id), game }
                })
                .collect()
        }
    }
    /// EPersonaState for anyone Steam knows (0 for people who aren't friends, as a rule).
    pub fn state_of(&self, id: u64) -> i32 {
        unsafe { (self.persona_state)(self.fr, id) }
    }
    pub fn invite_user(&self, lobby: u64, user: u64) -> bool {
        unsafe { (self.invite_user)(self.mm, lobby, user) }
    }
    pub fn invite_overlay(&self, lobby: u64) {
        unsafe { (self.invite_dialog)(self.fr, lobby) }
    }
    pub fn set_rich_presence(&self, key: &str, value: &str) {
        let (k, v) = (CString::new(key).unwrap_or_default(), CString::new(value).unwrap_or_default());
        unsafe { (self.set_rp)(self.fr, k.as_ptr(), v.as_ptr()) };
    }
    pub fn clear_rich_presence(&self) {
        unsafe { (self.clear_rp)(self.fr) }
    }
}

/// Reads a #[repr(C)] callback struct out of a payload.
pub fn read<T>(data: &[u8]) -> Option<T> {
    if data.len() < std::mem::size_of::<T>() {
        return None;
    }
    Some(unsafe { std::ptr::read_unaligned(data.as_ptr() as *const T) })
}

// Layouts must match the SDK's pack(8) structs.
const _: () = {
    assert!(std::mem::size_of::<CallbackMsg>() == 24);
    assert!(std::mem::size_of::<ApiCallCompleted>() == 16);
    assert!(std::mem::size_of::<LobbyCreated>() == 16);
    assert!(std::mem::size_of::<LobbyEnter>() == 24);
    assert!(std::mem::size_of::<LobbyInvite>() == 24);
    assert!(std::mem::size_of::<FriendGameInfo>() == 24);
    assert!(std::mem::size_of::<LobbyDataUpdate>() == 24);
    assert!(std::mem::size_of::<LobbyChatUpdate>() == 32);
    assert!(std::mem::size_of::<LobbyChatMsg>() == 24);
    assert!(std::mem::size_of::<LobbyKicked>() == 24);
    assert!(std::mem::size_of::<GameLobbyJoinRequested>() == 16);
    assert!(std::mem::size_of::<RichPresenceJoinRequested>() == 264);
};
