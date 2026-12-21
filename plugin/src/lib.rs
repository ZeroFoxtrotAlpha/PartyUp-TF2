#![allow(non_snake_case)]
//! PartyUp: Steam lobby parties for Northstar.
//! The plugin owns the Steam side (lobby, invites, party chat). Squirrel polls it through
//! the PartyUp_* script functions and does the in-game work (UI, following the leader).

mod steam;

use parking_lot::Mutex;
use rrplug::prelude::*;
use std::collections::VecDeque;
use steam::*;

const MAX_PARTY: i32 = 8;
const QUEUE_CAP: usize = 64;

#[derive(Default)]
struct Party {
    lobby: u64,
    owner: u64,
    members: Vec<u64>,
    open_invite_after_create: bool,
    creating: bool,
    invite: Option<(u64, u64)>, // (lobby, from)
    chat: VecDeque<String>,     // for the CLIENT vm (shown in game chat)
    notices: VecDeque<String>,  // for the UI vm (console + party screen)
}

struct State {
    steam: Option<Steam>,
    error: String,
    tried: bool,
    party: Party,
}

static STATE: Mutex<State> = Mutex::new(State { steam: None, error: String::new(), tried: false, party: Party {
    lobby: 0, owner: 0, members: Vec::new(), open_invite_after_create: false, creating: false, invite: None,
    chat: VecDeque::new(), notices: VecDeque::new(),
} });

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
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

impl Party {
    fn notice(&mut self, text: &str) {
        log::info!("{text}");
        push(&mut self.notices, text.to_string());
        push(&mut self.chat, format!("{{\"system\":true,\"name\":\"\",\"msg\":{}}}", json_str(text)));
    }
}

fn parse_lobby_arg(text: &str) -> Option<u64> {
    let mut parts = text.split_whitespace();
    while let Some(p) = parts.next() {
        if p == "+connect_lobby" || p == "+partyup_lobby" {
            return parts.next()?.parse().ok();
        }
    }
    None
}

fn ensure_steam(state: &mut State) {
    if state.tried {
        return;
    }
    state.tried = true;
    match Steam::init() {
        Ok(s) => {
            log::info!("Steam ready as {}", s.my_name());
            // Launched from a Steam invite while the game was closed.
            let args = std::env::args().collect::<Vec<_>>().join(" ");
            if let Some(lobby) = parse_lobby_arg(&args) {
                s.join_lobby(lobby);
            }
            state.steam = Some(s);
        }
        Err(e) => {
            log::error!("{e}");
            state.error = e;
        }
    }
}

fn refresh_members(s: &Steam, p: &mut Party) {
    if p.lobby == 0 {
        return;
    }
    p.members = s.members(p.lobby);
    let owner = s.owner(p.lobby);
    if p.owner != 0 && owner != p.owner && owner != 0 {
        let who = if owner == s.me() { "You are".to_string() } else { format!("{} is", s.name_of(owner)) };
        p.notice(&format!("{who} now the party leader."));
    }
    p.owner = owner;
}

fn on_callback(s: &Steam, p: &mut Party, id: i32, data: &[u8]) {
    match id {
        CB_LOBBY_CREATED => {
            p.creating = false;
            if let Some(c) = read::<LobbyCreated>(data) {
                if c.result != 1 {
                    p.open_invite_after_create = false;
                    p.notice(&format!("Couldn't create the party (Steam error {}).", c.result));
                } else {
                    s.set_data(c.lobby, "partyup", "1");
                }
            }
        }
        CB_LOBBY_ENTER => {
            let Some(e) = read::<LobbyEnter>(data) else { return };
            if e.response != ENTER_RESPONSE_SUCCESS {
                p.notice("Couldn't join that party. It may be full or closed.");
                return;
            }
            if p.lobby != 0 && p.lobby != e.lobby {
                s.leave_lobby(p.lobby);
            }
            p.lobby = e.lobby;
            p.owner = 0;
            refresh_members(s, p);
            p.owner = s.owner(e.lobby);
            s.set_rich_presence("connect", &format!("+partyup_lobby {}", e.lobby));
            s.set_rich_presence("status", "In a PartyUp party");
            if p.owner == s.me() {
                p.notice("Party created. Invite friends from your Steam friends list: right-click a friend, Invite to Game.");
            } else {
                p.notice(&format!("Joined {}'s party.", s.name_of(p.owner)));
            }
            if p.open_invite_after_create {
                p.open_invite_after_create = false;
                s.invite_overlay(e.lobby);
            }
        }
        CB_LOBBY_CHAT_UPDATE => {
            let Some(u) = read::<LobbyChatUpdate>(data) else { return };
            if u.lobby != p.lobby {
                return;
            }
            let name = s.name_of(u.changed);
            if u.state & 0x1 != 0 {
                p.notice(&format!("{name} joined the party."));
            } else if u.state & 0x1E != 0 {
                p.notice(&format!("{name} left the party."));
            }
            refresh_members(s, p);
        }
        CB_LOBBY_DATA_UPDATE => {
            if let Some(u) = read::<LobbyDataUpdate>(data) {
                if u.lobby == p.lobby {
                    refresh_members(s, p);
                }
            }
        }
        CB_LOBBY_CHAT_MSG => {
            let Some(m) = read::<LobbyChatMsg>(data) else { return };
            if m.lobby != p.lobby {
                return;
            }
            if let Some((from, text)) = s.chat_entry(m.lobby, m.chat_id) {
                let me = from == s.me();
                push(&mut p.chat, format!(
                    "{{\"system\":false,\"me\":{me},\"name\":{},\"msg\":{}}}",
                    json_str(&s.name_of(from)),
                    json_str(&text)
                ));
            }
        }
        CB_LOBBY_KICKED => {
            if let Some(k) = read::<LobbyKicked>(data) {
                if k.lobby == p.lobby {
                    leave(s, p);
                    p.notice("You were removed from the party.");
                }
            }
        }
        CB_LOBBY_INVITE => {
            if let Some(i) = read::<LobbyInvite>(data) {
                if i.lobby != p.lobby {
                    p.invite = Some((i.lobby, i.user));
                    p.notice(&format!("{} invited you to a party. Open Networks > Party, or type /p accept.", s.name_of(i.user)));
                }
            }
        }
        CB_GAME_LOBBY_JOIN_REQUESTED => {
            // Accepted an invite (or clicked "Join game") in the Steam overlay / friends list.
            if let Some(j) = read::<GameLobbyJoinRequested>(data) {
                s.join_lobby(j.lobby);
            }
        }
        CB_RICH_PRESENCE_JOIN_REQUESTED => {
            if let Some(j) = read::<RichPresenceJoinRequested>(data) {
                let text = unsafe { std::ffi::CStr::from_ptr(j.connect.as_ptr()) }.to_string_lossy().into_owned();
                if let Some(lobby) = parse_lobby_arg(&text) {
                    s.join_lobby(lobby);
                }
            }
        }
        _ => {}
    }
}

fn leave(s: &Steam, p: &mut Party) {
    if p.lobby != 0 {
        s.leave_lobby(p.lobby);
    }
    p.lobby = 0;
    p.owner = 0;
    p.members.clear();
    s.clear_rich_presence();
}

pub struct PartyUpPlugin;

impl Plugin for PartyUpPlugin {
    const PLUGIN_INFO: PluginInfo = PluginInfo::new(c"PartyUp", c"PARTYUP  ", c"PARTYUP", PluginContext::CLIENT);

    fn new(_reloaded: bool) -> Self {
        register_sq_functions(partyup_status);
        register_sq_functions(partyup_create);
        register_sq_functions(partyup_invite);
        register_sq_functions(partyup_leave);
        register_sq_functions(partyup_accept);
        register_sq_functions(partyup_set_server);
        register_sq_functions(partyup_say);
        register_sq_functions(partyup_poll_chat);
        register_sq_functions(partyup_poll_notice);
        register_sq_functions(partyup_local_notice);
        Self
    }

    fn runframe(&self, _engine_token: EngineToken) {
        let mut guard = STATE.lock();
        let state = &mut *guard;
        ensure_steam(state);
        if let Some(s) = state.steam.as_ref() {
            let party = &mut state.party;
            s.dispatch(|s, id, data| on_callback(s, party, id, data));
        }
    }
}

entry!(PartyUpPlugin);

/// Runs `f` with Steam ready, or returns `fail`.
fn with_steam<T>(fail: T, f: impl FnOnce(&Steam, &mut Party) -> T) -> T {
    let mut guard = STATE.lock();
    let state = &mut *guard;
    ensure_steam(state);
    match state.steam.as_ref() {
        Some(s) => f(s, &mut state.party),
        None => fail,
    }
}

/// JSON snapshot of the party for Squirrel's DecodeJSON.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Status")]
fn partyup_status() -> Result<String, String> {
    let mut guard = STATE.lock();
    let state = &mut *guard;
    ensure_steam(state);
    let Some(s) = state.steam.as_ref() else {
        return Ok(format!("{{\"steam\":false,\"error\":{}}}", json_str(&state.error)));
    };
    let p = &state.party;
    let members = p.members.iter().map(|m| json_str(&s.name_of(*m))).collect::<Vec<_>>().join(",");
    let (server, pass, leader_name) = if p.lobby != 0 {
        (s.data(p.lobby, "server"), s.data(p.lobby, "pass"), s.name_of(p.owner))
    } else {
        Default::default()
    };
    let invite = p.invite.map(|(_, from)| s.name_of(from)).unwrap_or_default();
    Ok(format!(
        "{{\"steam\":true,\"me\":{},\"inParty\":{},\"creating\":{},\"leader\":{},\"leaderName\":{},\"members\":[{}],\"server\":{},\"pass\":{},\"invite\":{}}}",
        json_str(&s.my_name()),
        p.lobby != 0,
        p.creating,
        p.lobby != 0 && p.owner == s.me(),
        json_str(&leader_name),
        members,
        json_str(&server),
        json_str(&pass),
        json_str(&invite)
    ))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Create")]
fn partyup_create() -> Result<bool, String> {
    Ok(with_steam(false, |s, p| {
        if p.lobby != 0 || p.creating {
            return false;
        }
        p.creating = true;
        s.create_lobby(MAX_PARTY);
        true
    }))
}

/// Opens the Steam overlay invite list, creating the party first if needed.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_InviteFriends")]
fn partyup_invite() -> Result<bool, String> {
    Ok(with_steam(false, |s, p| {
        if p.lobby != 0 {
            s.invite_overlay(p.lobby);
            p.notice("To invite: open your Steam friends list, right-click a friend, and pick Invite to Game.");
        } else {
            p.open_invite_after_create = true;
            if !p.creating {
                p.creating = true;
                s.create_lobby(MAX_PARTY);
            }
        }
        true
    }))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Leave")]
fn partyup_leave() -> Result<(), String> {
    with_steam((), |s, p| {
        if p.lobby != 0 {
            leave(s, p);
            p.notice("You left the party.");
        }
    });
    Ok(())
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_AcceptInvite")]
fn partyup_accept() -> Result<bool, String> {
    Ok(with_steam(false, |s, p| match p.invite.take() {
        Some((lobby, _)) => {
            s.join_lobby(lobby);
            true
        }
        None => false,
    }))
}

/// Leader only: publishes the server the party should follow ("" = none).
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_SetServer")]
fn partyup_set_server(server: String, password: String) -> Result<bool, String> {
    Ok(with_steam(false, |s, p| {
        if p.lobby == 0 || p.owner != s.me() {
            return false;
        }
        s.set_data(p.lobby, "server", &server) && s.set_data(p.lobby, "pass", &password)
    }))
}

#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_Say")]
fn partyup_say(message: String) -> Result<bool, String> {
    let msg: String = message.trim().chars().take(240).collect();
    Ok(with_steam(false, |s, p| p.lobby != 0 && !msg.is_empty() && s.send_chat(p.lobby, &msg)))
}

/// Next party chat line as JSON, or "" when empty. Polled by the CLIENT vm.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_PollChat")]
fn partyup_poll_chat() -> Result<String, String> {
    Ok(STATE.lock().party.chat.pop_front().unwrap_or_default())
}

/// Next party notice as plain text, or "" when empty. Polled by the UI vm.
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_PollNotice")]
fn partyup_poll_notice() -> Result<String, String> {
    Ok(STATE.lock().party.notices.pop_front().unwrap_or_default())
}

/// Lets scripts post a party notice (shown in console and in game chat).
#[rrplug::sqfunction(VM = "UI | CLIENT", ExportName = "PartyUp_LocalNotice")]
fn partyup_local_notice(text: String) -> Result<(), String> {
    STATE.lock().party.notice(&text);
    Ok(())
}
