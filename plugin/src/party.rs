//! Party logic. Runs inside the PartyUpSteam helper process, never inside the game.
#![allow(dead_code)]

use crate::net;
use crate::steam::*;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_PARTY: i32 = 8;
const QUEUE_CAP: usize = 64;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const TITANFALL_APPID: u32 = 1237970;
/// Party chat messages starting with this are PartyUp control messages, not shown as chat.
const CONTROL: &str = "\u{1}PU ";

#[derive(Default)]
pub struct Party {
    lobby: u64,
    owner: u64,
    members: Vec<u64>,
    open_invite_after_create: bool,
    pending_invites: Vec<u64>,
    creating: bool,
    invite: Option<(u64, u64)>, // (lobby, from)
    pub chat: VecDeque<String>,     // for the CLIENT vm (shown in game chat)
    pub notices: VecDeque<String>,  // for the UI vm (console + party screen)
    pub chat_count: u64,            // party chat messages received, for sound cues
    muted: HashSet<u64>,
    blocked: HashSet<u64>,
    favorites: HashSet<u64>,
    /// Do Not Disturb: 0 off, 1 ignore all invites, 2 only favorites can invite
    dnd: u8,
    streamer: bool,
    private: bool,
    /// Members (not the leader) who have readied up, from each member's "ready" lobby data.
    ready: HashSet<u64>,
    /// False until the first read after joining, so joining doesn't announce everyone's state.
    ready_known: bool,
    /// The leader's last shared server: when it changes to a server, everyone's ready resets.
    ready_server: String,
    /// When the leader last took the party to a server (everyone's ready clears then, quietly).
    ready_reset_at: Option<std::time::Instant>,
    version_warned: HashSet<u64>,
    rejoining: bool,
    last_failed_join: u64,
    recent: Vec<u64>,
    /// Everyone (but you) who was in your last party with others, for Invite All Recent.
    last_members: Vec<u64>,
    last_members_lobby: u64,
    loaded: bool,
    /// Hosting a private match: "" off or "relay" (the Steam relay is the only way to host).
    host_mode: String,
    /// The relay tunnel: host side while we host, member side while the leader hosts.
    tunnel: Option<net::Tunnel>,
    relay_missing: bool,
    /// In-game network check ("can I host?"): running, and its last result.
    net_wait: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    net_lines: Vec<String>,
    net_runs: u64,
}

pub fn json_str(s: &str) -> String {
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
    pub fn notice(&mut self, text: &str) {
        log::info!("{text}");
        push(&mut self.notices, text.to_string());
        push(&mut self.chat, format!("{{\"system\":true,\"name\":\"\",\"msg\":{}}}", json_str(text)));
    }
}

pub fn parse_lobby_arg(text: &str) -> Option<u64> {
    let mut parts = text.split_whitespace();
    while let Some(p) = parts.next() {
        if p == "+connect_lobby" || p == "+partyup_lobby" {
            return parts.next()?.parse().ok();
        }
    }
    None
}

fn refresh_members(s: &Steam, p: &mut Party) {
    if p.lobby == 0 {
        return;
    }
    p.members = s.members(p.lobby);
    check_versions(s, p);
    note_recent(s, p);
    // Auto-rejoin only makes sense if someone else is in the party (a solo party ends when you leave).
    if p.members.len() >= 2 {
        write_file("last_party.txt", &format!("{} {}", p.lobby, now_secs()));
    } else {
        remove_file("last_party.txt");
    }
    let owner = s.owner(p.lobby);
    if p.owner != 0 && owner != p.owner && owner != 0 {
        let who = if owner == s.me() { "You are".to_string() } else { format!("{} is", who(s, p, owner, true)) };
        p.notice(&format!("{who} now the party leader."));
        if owner == s.me() {
            // Clear the old leader's server so nobody chases it; our game posts ours next.
            s.set_data(p.lobby, "server", "");
            s.set_data(p.lobby, "pass", "");
        }
    }
    p.owner = owner;
}

/// Warns once per member who runs a different PartyUp version.
fn check_versions(s: &Steam, p: &mut Party) {
    let me = s.me();
    for m in p.members.clone() {
        if m == me || p.version_warned.contains(&m) {
            continue;
        }
        let theirs = s.member_data(p.lobby, m, "ver");
        if theirs.is_empty() {
            continue; // not written yet, or PartyUp older than 1.2
        }
        if theirs != VERSION {
            p.version_warned.insert(m);
            p.notice(&format!(
                "{} is on PartyUp {theirs} and you're on {VERSION}. Use the same version so following works the same for everyone.",
                who(s, p, m, true)
            ));
        }
    }
}

/// Party member whose name matches (exact first, then starts-with), case-insensitive.
fn find_member(s: &Steam, p: &Party, name: &str) -> Option<u64> {
    let want = name.trim().to_lowercase();
    if want.is_empty() {
        return None;
    }
    let names: Vec<(u64, String)> = p.members.iter().map(|m| (*m, s.name_of(*m).to_lowercase())).collect();
    names.iter().find(|(_, n)| *n == want).or_else(|| names.iter().find(|(_, n)| n.starts_with(&want))).map(|(id, _)| *id)
}

/// Member, or Steam friend, whose name matches.
fn find_person(s: &Steam, p: &Party, name: &str) -> Option<u64> {
    // "#76561198..." from the Party page's people list: an exact Steam ID, no name lookup.
    if let Some(id) = name.trim().strip_prefix('#').and_then(|v| v.parse::<u64>().ok()) {
        return Some(id);
    }
    find_member(s, p, name).or_else(|| {
        let want = name.trim().to_lowercase();
        let friends = s.friends();
        friends
            .iter()
            .find(|f| f.name.to_lowercase() == want)
            .or_else(|| friends.iter().find(|f| f.name.to_lowercase().starts_with(&want)))
            .map(|f| f.id)
    })
}

/// Someone's name for a notice; hidden in streamer mode (notices show on screen).
fn who(s: &Steam, p: &Party, id: u64, start_of_sentence: bool) -> String {
    if p.streamer && id != s.me() {
        if start_of_sentence { "Someone".into() } else { "someone".into() }
    } else {
        s.name_of(id)
    }
}

fn is_leader(s: &Steam, p: &Party) -> bool {
    p.lobby != 0 && p.owner == s.me()
}

fn send_control(s: &Steam, p: &Party, body: &str) {
    if p.lobby != 0 {
        s.send_chat(p.lobby, &format!("{CONTROL}{body}"));
    }
}

/// Handles a control message from a party member.
fn on_control(s: &Steam, p: &mut Party, from: u64, body: &str) {
    let mut words = body.split_whitespace();
    let from_leader = from == p.owner;
    match words.next().unwrap_or("") {
        "KICK" if from_leader => {
            let target: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
            if target == s.me() {
                leave(s, p);
                remove_file("last_party.txt");
                p.notice(&format!("{} removed you from the party.", who(s, p, from, true)));
            } else if target != 0 {
                p.notice(&format!("{} was removed from the party.", who(s, p, target, true)));
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ saved files (%APPDATA%\\PartyUp)

const REJOIN_WINDOW_SECS: u64 = 15 * 60;
const RECENT_MAX: usize = 30;

fn data_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("PartyUp");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn read_file(name: &str) -> String {
    data_dir().and_then(|d| std::fs::read_to_string(d.join(name)).ok()).unwrap_or_default()
}

fn write_file(name: &str, text: &str) {
    if let Some(d) = data_dir() {
        let _ = std::fs::write(d.join(name), text);
    }
}

fn remove_file(name: &str) {
    if let Some(d) = data_dir() {
        let _ = std::fs::remove_file(d.join(name));
    }
}

/// Loads recent players once.
pub fn load_saved(p: &mut Party) {
    if p.loaded {
        return;
    }
    p.loaded = true;
    p.recent = read_file("recent.txt").lines().filter_map(|l| l.trim().parse().ok()).collect();
    p.last_members = read_file("last_members.txt").lines().filter_map(|l| l.trim().parse().ok()).collect();
}

fn save_recent(p: &Party) {
    write_file("recent.txt", &p.recent.iter().map(|id| id.to_string()).collect::<Vec<_>>().join("\n"));
}

/// Remembers the people you've partied with, newest first.
fn note_recent(s: &Steam, p: &mut Party) {
    load_saved(p);
    let me = s.me();
    let mut changed = false;
    for m in p.members.clone() {
        if m == me {
            continue;
        }
        if p.recent.first() != Some(&m) {
            p.recent.retain(|r| *r != m);
            p.recent.insert(0, m);
            changed = true;
        }
    }
    if changed {
        p.recent.truncate(RECENT_MAX);
        save_recent(p);
    }

    // Your last party: everyone who was in this one at some point. A new party starts a new
    // list once someone else is in it.
    let others: Vec<u64> = p.members.iter().copied().filter(|m| *m != me).collect();
    if others.is_empty() {
        return;
    }
    let before = p.last_members.clone();
    if p.lobby != p.last_members_lobby {
        p.last_members_lobby = p.lobby;
        p.last_members = others;
    } else {
        for m in others {
            if !p.last_members.contains(&m) {
                p.last_members.push(m);
            }
        }
    }
    if p.last_members != before {
        write_file("last_members.txt", &p.last_members.iter().map(|id| id.to_string()).collect::<Vec<_>>().join("\n"));
    }
}

/// Invite All Recent: invites everyone from your last party who isn't in this one. With no
/// last party, the people you've partied with most recently who are online.
pub fn invite_recent(s: &Steam, p: &mut Party) {
    load_saved(p);
    let me = s.me();
    let current: Vec<u64> = if p.lobby != 0 { s.members(p.lobby) } else { vec![me] };
    let room = 8usize.saturating_sub(current.len().max(1));
    let usable = |id: &u64, p: &Party| *id != me && !current.contains(id) && !p.blocked.contains(id);
    let mut targets: Vec<u64> = p.last_members.iter().copied().filter(|id| usable(id, p)).collect();
    let from_last = !targets.is_empty();
    if !from_last {
        targets = p.recent.iter().copied().filter(|id| usable(id, p) && s.state_of(*id) != 0).collect();
    }
    targets.truncate(room);
    if targets.is_empty() {
        return p.notice(if room == 0 {
            "Your party is full."
        } else if p.last_members.is_empty() && p.recent.is_empty() {
            "No recent players yet. Party up with someone first."
        } else {
            "Everyone from your last party is already here, and no other recent players are online."
        });
    }
    let names: Vec<String> = targets.iter().map(|id| who(s, p, *id, false)).collect();
    p.notice(&format!(
        "Inviting {} from your {}: {}.",
        if targets.len() == 1 { "1 person".to_string() } else { format!("{} people", targets.len()) },
        if from_last { "last party" } else { "recent players" },
        names.join(", ")
    ));
    for id in targets {
        invite_user(s, p, id);
    }
}

/// After a crash or restart: rejoin the party you were in, if it was recent.
pub fn rejoin(s: &Steam, p: &mut Party) {
    if p.lobby != 0 || p.creating {
        return;
    }
    let saved = read_file("last_party.txt");
    let mut parts = saved.split_whitespace();
    let lobby: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let when: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    if lobby == 0 || now_secs().saturating_sub(when) > REJOIN_WINDOW_SECS {
        return;
    }
    p.rejoining = true;
    p.notice("Rejoining your party...");
    s.join_lobby(lobby);
}

pub fn on_callback(s: &Steam, p: &mut Party, id: i32, data: &[u8]) {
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
                // Steam can report one failed join twice; only say it once.
                if p.last_failed_join == e.lobby {
                    return;
                }
                p.last_failed_join = e.lobby;
                if p.rejoining {
                    p.rejoining = false;
                    remove_file("last_party.txt");
                    p.notice("Your last party has ended.");
                } else {
                    p.notice("Couldn't join that party. It may be full or closed.");
                }
                return;
            }
            // Joined the party we're already in again (an invite accepted twice, say): nothing
            // changes, so don't reset our ready or announce it.
            if p.lobby == e.lobby && p.lobby != 0 {
                p.rejoining = false;
                refresh_members(s, p);
                return;
            }
            p.rejoining = false;
            p.last_failed_join = 0;
            if p.lobby != 0 && p.lobby != e.lobby {
                s.leave_lobby(p.lobby);
            }
            p.lobby = e.lobby;
            p.owner = 0;
            p.version_warned.clear();
            p.ready.clear();
            p.ready_known = false;
            p.ready_server.clear();
            s.set_member_data(e.lobby, "ver", VERSION);
            s.set_member_data(e.lobby, "ready", "");
            refresh_members(s, p);
            p.owner = s.owner(e.lobby);
            if p.owner == s.me() && p.private {
                s.set_type(e.lobby, 0);
            }
            s.set_rich_presence("connect", &format!("+partyup_lobby {}", e.lobby));
            s.set_rich_presence("status", "In a PartyUp party");
            if p.owner == s.me() {
                p.notice("Party created. Use Invite Friends to add people.");
            } else {
                p.notice(&if p.streamer { "Joined the party.".to_string() } else { format!("Joined {}'s party.", s.name_of(p.owner)) });
            }
            if p.open_invite_after_create {
                p.open_invite_after_create = false;
                s.invite_overlay(e.lobby);
            }
            for user in std::mem::take(&mut p.pending_invites) {
                send_invite(s, p, e.lobby, user);
            }
        }
        CB_LOBBY_CHAT_UPDATE => {
            let Some(u) = read::<LobbyChatUpdate>(data) else { return };
            if u.lobby != p.lobby {
                return;
            }
            let name = who(s, p, u.changed, true);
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
                if let Some(body) = text.strip_prefix(CONTROL) {
                    on_control(s, p, from, body);
                    return;
                }
                if p.muted.contains(&from) || p.blocked.contains(&from) {
                    return;
                }
                p.chat_count += 1;
                let me = from == s.me();
                push(&mut p.chat, format!(
                    "{{\"system\":false,\"me\":{me},\"name\":{},\"msg\":{}}}",
                    json_str(&s.name_of(from)),
                    json_str(&text)
                ));
            }
        }
        net::CB_SESSION_REQUEST => {
            // A party member's game wants to talk to our private match over the Steam relay.
            let Some(from) = net::identity_at(data, 0) else { return };
            let name = s.name_of(from);
            match (&p.tunnel, s.relay_api()) {
                (Some(t), Some(api)) if (t.peer == 0 && t.is_allowed(from)) || t.peer == from => {
                    api.accept(from);
                    p.notice(&format!("Relay: {name} connected through the Steam relay."));
                }
                (Some(t), _) if t.peer == 0 => p.notice(&format!("Relay: refused {name} (not in the party).")),
                _ => p.notice(&format!("Relay: {name} tried to connect, but you're not hosting through the relay.")),
            }
        }
        net::CB_SESSION_FAILED => {
            // SteamNetworkingMessagesSessionFailed_t: SteamNetConnectionInfo_t (identity, then
            // end reason at 180 and a debug message at 184).
            if let Some(user) = net::identity_at(data, 0) {
                let reason = data.get(180..184).map(|b| i32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0);
                let debug = data
                    .get(184..312)
                    .map(|b| String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned())
                    .unwrap_or_default();
                p.notice(&format!("Relay: the Steam relay connection with {} failed (reason {reason}: {debug}).", s.name_of(user)));
            }
        }
        CB_LOBBY_KICKED => {
            if let Some(k) = read::<LobbyKicked>(data) {
                if k.lobby == p.lobby {
                    leave(s, p);
                    remove_file("last_party.txt");
                    p.notice("You were removed from the party.");
                }
            }
        }
        CB_LOBBY_INVITE => {
            if let Some(i) = read::<LobbyInvite>(data) {
                if p.blocked.contains(&i.user) {
                    return;
                }
                if p.dnd == 1 || (p.dnd == 2 && !p.favorites.contains(&i.user)) {
                    log::info!("Ignored a party invite from {} (Do Not Disturb)", s.name_of(i.user));
                    return;
                }
                if i.lobby != p.lobby {
                    p.invite = Some((i.lobby, i.user));
                    p.notice(&format!("{} invited you to a party. Open Networks > Party, or type /p accept.", who(s, p, i.user, true)));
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

pub fn leave(s: &Steam, p: &mut Party) {
    if p.lobby != 0 {
        s.leave_lobby(p.lobby);
    }
    p.lobby = 0;
    p.owner = 0;
    p.members.clear();
    p.ready.clear();
    p.ready_known = false;
    p.ready_server.clear();
    stop_hosting(s, p, false);
    p.tunnel = None;
    s.clear_rich_presence();
}


// ------------------------------------------------------------------ commands from the game

pub fn create(s: &Steam, p: &mut Party) {
    if p.lobby == 0 && !p.creating {
        p.creating = true;
        s.create_lobby(MAX_PARTY);
    }
}

pub fn invite(s: &Steam, p: &mut Party) {
    if p.lobby != 0 {
        s.invite_overlay(p.lobby);
        p.notice("To invite: open your Steam friends list, right-click a friend, and pick Invite to Game.");
    } else {
        p.open_invite_after_create = true;
        create(s, p);
    }
}

/// Invites one Steam friend, starting a party first if needed.
pub fn invite_user(s: &Steam, p: &mut Party, user: u64) {
    if user == 0 {
        return;
    }
    if p.lobby != 0 {
        send_invite(s, p, p.lobby, user);
    } else {
        if !p.pending_invites.contains(&user) {
            p.pending_invites.push(user);
        }
        create(s, p);
    }
}

fn send_invite(s: &Steam, p: &mut Party, lobby: u64, user: u64) {
    let name = who(s, p, user, false);
    if s.invite_user(lobby, user) {
        p.notice(&format!("Invite sent to {name}."));
    } else {
        p.notice(&format!("Couldn't invite {name}."));
    }
}

/// Steam friends as JSON for the in-game invite list.
pub fn friends_json(s: &Steam, p: &mut Party) -> String {
    load_saved(p);
    let members = if p.lobby != 0 { s.members(p.lobby) } else { Vec::new() };
    let recent = p.recent.clone();
    let rank = |id: u64| recent.iter().position(|r| *r == id).map(|i| i as i64).unwrap_or(-1);
    let friends = s.friends();
    let mut list: Vec<String> = friends
        .iter()
        .map(|f| {
            format!(
                "{{\"id\":\"{}\",\"name\":{},\"state\":{},\"tf2\":{},\"game\":{},\"inParty\":{},\"recent\":{},\"recentRank\":{},\"friend\":true}}",
                f.id,
                json_str(&f.name),
                f.state,
                f.game == 1237970,
                f.game != 0,
                members.contains(&f.id),
                recent.contains(&f.id),
                rank(f.id)
            )
        })
        .collect();
    // Recent players who aren't on your friends list (shown under Recent only).
    let me = s.me();
    for id in &recent {
        if *id == me || friends.iter().any(|f| f.id == *id) || p.blocked.contains(id) {
            continue;
        }
        let name = s.name_of(*id);
        if name.is_empty() || name == "[unknown]" {
            continue;
        }
        list.push(format!(
            "{{\"id\":\"{}\",\"name\":{},\"state\":{},\"tf2\":false,\"game\":false,\"inParty\":{},\"recent\":true,\"recentRank\":{},\"friend\":false}}",
            id,
            json_str(&name),
            s.state_of(*id),
            members.contains(id),
            rank(*id)
        ));
    }
    format!("{{\"friends\":[{}]}}", list.join(","))
}

pub fn leave_cmd(s: &Steam, p: &mut Party) {
    remove_file("last_party.txt");
    if p.lobby != 0 {
        leave(s, p);
        p.notice("You left the party.");
    }
}

pub fn accept(s: &Steam, p: &mut Party) {
    if let Some((lobby, _)) = p.invite.take() {
        if lobby == p.lobby {
            return p.notice("You're already in that party.");
        }
        s.join_lobby(lobby);
    }
}

pub fn set_server(s: &Steam, p: &mut Party, server: &str, password: &str) {
    if p.lobby != 0 && p.owner == s.me() {
        if s.data(p.lobby, "server") != server {
            s.set_data(p.lobby, "serverId", "");
        }
        s.set_data(p.lobby, "server", server);
        s.set_data(p.lobby, "pass", password);
    }
}

/// Generic commands from the game: "CMD\t<name>\t<argument>".
pub fn command(s: &Steam, p: &mut Party, name: &str, arg: &str) {
    let arg = arg.trim();
    match name {
        "HOST" => {
            if !is_leader(s, p) {
                return p.notice("Only the party leader can host a private match. Create a party first.");
            }
            // Every private match goes through the Steam relay (old "host relay"/"host upnp"
            // arguments are accepted and ignored).
            let _ = arg;
            if !p.host_mode.is_empty() {
                return p.notice("You're already hosting a private match through the Steam relay.");
            }
            start_relay(s, p);
        }
        "RELAYRESET" => {
            // Member, before (re)joining the leader's relay match: a fresh local port, so the
            // game doesn't reuse a connection the host's server dropped (a kick, say).
            // tick() opens the new tunnel on its next pass.
            if p.tunnel.as_ref().map(|t| t.peer != 0).unwrap_or(false) {
                p.tunnel = None;
            }
        }
        "INVITERECENT" => invite_recent(s, p),
        "NETCHECK" => {
            if p.net_wait.is_some() {
                return p.notice("The network check is already running.");
            }
            p.net_wait = Some(net::network_check(s.relay_api().is_some()));
            p.notice("Checking your network...");
        }
        "HOSTSTOP" => {
            if p.host_mode.is_empty() {
                if arg != "auto" {
                    p.notice("You're not hosting a private match.");
                }
                return;
            }
            if arg == "auto" {
                // The game saw our private match close (we left it, or went elsewhere).
                stop_hosting(s, p, false);
                return p.notice("Your private match closed, so hosting is off. The party follows you to your next server as usual.");
            }
            stop_hosting(s, p, true);
        }
        "LEAD" => {
            if !is_leader(s, p) {
                return p.notice("Only the party leader can hand over leadership.");
            }
            match find_member(s, p, arg) {
                Some(id) if id == s.me() => p.notice("You're already the leader."),
                Some(id) => {
                    if !s.set_owner(p.lobby, id) {
                        p.notice("Steam wouldn't change the leader. Try again.");
                    }
                }
                None => p.notice(&format!("No party member called \"{arg}\".")),
            }
        }
        // Ready up: members mark themselves ready; the leader can only open the server browser
        // or start a private match once every member is ready.
        "READY" | "UNREADY" => {
            if p.lobby == 0 {
                return p.notice("You're not in a party.");
            }
            if is_leader(s, p) {
                return p.notice("You're the leader: you're always ready. Members ready up before you can start.");
            }
            let on = name == "READY";
            if on == p.ready.contains(&s.me()) {
                return p.notice(if on { "You're already Ready." } else { "You're already Not Ready." });
            }
            s.set_member_data(p.lobby, "ready", if on { "1" } else { "" });
        }
        "KICK" => {
            if !is_leader(s, p) {
                return p.notice("Only the party leader can remove people.");
            }
            match find_member(s, p, arg) {
                Some(id) if id == s.me() => p.notice("You can't remove yourself. Use /p leave."),
                Some(id) => send_control(s, p, &format!("KICK {id}")),
                None => p.notice(&format!("No party member called \"{arg}\".")),
            }
        }
        "NAME" => {
            if !is_leader(s, p) {
                return p.notice("Only the party leader can name the party.");
            }
            let name: String = arg.chars().filter(|c| !c.is_control()).take(24).collect();
            s.set_data(p.lobby, "name", &name);
            p.notice(&if name.is_empty() { "Party name cleared.".to_string() } else { format!("Party is now called \"{name}\".") });
        }
        "MUTE" | "UNMUTE" => match find_member(s, p, arg).or_else(|| find_person(s, p, arg)) {
            Some(id) if name == "MUTE" => {
                p.muted.insert(id);
                let n = who(s, p, id, false);
                p.notice(&format!("Muted {n} in party chat."));
            }
            Some(id) => {
                p.muted.remove(&id);
                let n = who(s, p, id, false);
                p.notice(&format!("Unmuted {n}."));
            }
            None => p.notice(&format!("No party member or friend called \"{arg}\".")),
        },
        "BLOCK" | "UNBLOCK" => match find_person(s, p, arg) {
            Some(id) if name == "BLOCK" => {
                p.blocked.insert(id);
                let n = who(s, p, id, false);
                p.notice(&format!("Blocked {n}: no invites or party chat from them."));
            }
            Some(id) => {
                p.blocked.remove(&id);
                let n = who(s, p, id, false);
                p.notice(&format!("Unblocked {n}."));
            }
            None => p.notice(&format!("Couldn't find \"{arg}\" in your party or friends list.")),
        },
        "FAV" | "UNFAV" => match find_person(s, p, arg) {
            Some(id) if name == "FAV" => {
                p.favorites.insert(id);
                let n = who(s, p, id, true);
                p.notice(&format!("{n} is now a favorite. With /p dnd favorites, only favorites can invite you."));
            }
            Some(id) => {
                p.favorites.remove(&id);
                let n = who(s, p, id, true);
                p.notice(&format!("{n} is no longer a favorite."));
            }
            None => p.notice(&format!("Couldn't find \"{arg}\" in your party or friends list.")),
        },
        "SERVERID" => {
            if is_leader(s, p) {
                s.set_data(p.lobby, "serverId", arg);
            }
        }
        "REJOIN" => rejoin(s, p),
        "BLOCKLIST" => p.blocked = parse_ids(arg),
        "MUTELIST" => p.muted = parse_ids(arg),
        "FAVLIST" => p.favorites = parse_ids(arg),
        "DND" => p.dnd = arg.parse().unwrap_or(0).min(2),
        "STREAMER" => p.streamer = arg == "1",
        "PRIVATE" => {
            p.private = arg == "1";
            if is_leader(s, p) {
                s.set_type(p.lobby, if p.private { 0 } else { 1 });
            }
        }
        _ => {}
    }
}

fn parse_ids(csv: &str) -> HashSet<u64> {
    csv.split(',').filter_map(|v| v.trim().parse().ok()).collect()
}

/// Comma-separated Steam IDs, so the game can save the list.
fn ids_csv(set: &HashSet<u64>) -> String {
    let mut ids: Vec<String> = set.iter().map(|id| id.to_string()).collect();
    ids.sort();
    ids.join(",")
}

// ------------------------------------------------------------------ hosting private matches

fn others(s: &Steam, p: &Party) -> HashSet<u64> {
    let me = s.me();
    p.members.iter().copied().filter(|m| *m != me).collect()
}

fn start_relay(s: &Steam, p: &mut Party) {
    let Some(api) = s.relay_api() else {
        p.relay_missing = true;
        p.host_mode.clear();
        return p.notice("The Steam relay isn't available with this Steam version, so you can't host. Update Steam and restart the game.");
    };
    p.tunnel = Some(net::Tunnel::host(api, others(s, p)));
    p.host_mode = "relay".into();
    s.set_data(p.lobby, "host", &format!("relay:{}", s.me()));
    p.notice("Hosting through the Steam relay: no port forwarding needed. Party members join automatically. Their loadouts reset for this match.");
}

fn stop_hosting(s: &Steam, p: &mut Party, announce: bool) {
    let was = std::mem::take(&mut p.host_mode);
    if p.tunnel.as_ref().map(|t| t.peer == 0).unwrap_or(false) {
        p.tunnel = None;
    }
    if p.lobby != 0 && p.owner == s.me() {
        s.set_data(p.lobby, "host", "");
    }
    if announce && !was.is_empty() {
        p.notice("Stopped hosting. The Steam relay is off.");
    }
}

/// Reads who is ready (each member's "ready" lobby data), announces changes, and resets your own
/// ready when the leader takes the party to a server, so the next start needs everyone again.
fn update_ready(s: &Steam, p: &mut Party) {
    let me = s.me();
    let server = s.data(p.lobby, "server");
    if server != p.ready_server {
        if !server.is_empty() {
            if !s.member_data(p.lobby, me, "ready").is_empty() {
                s.set_member_data(p.lobby, "ready", "");
            }
            // Everyone's ready clears now: that's expected, so don't announce it.
            p.ready_reset_at = Some(std::time::Instant::now());
        }
        p.ready_server = server;
    }
    let quiet = p.ready_reset_at.map(|t| t.elapsed() < std::time::Duration::from_secs(15)).unwrap_or(false);

    let others: Vec<u64> = p.members.iter().copied().filter(|m| *m != p.owner).collect();
    let now: HashSet<u64> = others.iter().copied().filter(|m| s.member_data(p.lobby, *m, "ready") == "1").collect();
    if !p.ready_known {
        p.ready_known = true;
        p.ready = now;
        return;
    }
    if now == p.ready {
        return;
    }
    let need = others.len();
    let have = now.len();
    if need > 0 && have == need {
        p.notice(&format!("Everyone is Ready ({have}/{need}). The leader can start."));
    } else {
        let became: Vec<u64> = now.difference(&p.ready).copied().filter(|id| *id != me).collect();
        let stopped: Vec<u64> = p.ready.difference(&now).copied().filter(|id| *id != me && p.members.contains(id)).collect();
        for id in became {
            let n = who(s, p, id, true);
            p.notice(&format!("{n} is Ready ({have}/{need})."));
        }
        for id in stopped {
            if quiet {
                continue;
            }
            let n = who(s, p, id, true);
            p.notice(&format!("{n} is No Longer Ready ({have}/{need})."));
        }
    }
    if now.contains(&me) != p.ready.contains(&me) && !( quiet && !now.contains(&me) ) {
        p.notice(if now.contains(&me) { "You're Ready." } else { "You're Not Ready." });
    }
    p.ready = now;
}

/// Called every helper loop: finishes the network check and keeps the relay tunnel in step with the party.
pub fn tick(s: &Steam, p: &mut Party) {
    if let Some(rx) = &p.net_wait {
        if let Ok(lines) = rx.try_recv() {
            p.net_wait = None;
            for l in &lines {
                log::info!("[network check] {l}");
            }
            if let Some(result) = lines.iter().find(|l| l.starts_with("RESULT")) {
                p.notice(&format!("Network check done. {result}"));
            }
            p.net_lines = lines;
            p.net_runs += 1;
        }
    }

    if p.lobby == 0 {
        return;
    }
    let me = s.me();
    update_ready(s, p);

    // Host: only current party members get through.
    if let Some(t) = &p.tunnel {
        if t.peer == 0 {
            if p.owner != me {
                // Leadership moved on: stop hosting.
                stop_hosting(s, p, true);
            } else {
                t.set_allowed(others(s, p));
            }
            return;
        }
    }

    // Member: follow the current leader's relay, and only theirs.
    let host = s.data(p.lobby, "host");
    let relay_host = host.strip_prefix("relay:").and_then(|id| id.parse::<u64>().ok()).filter(|id| *id == p.owner && *id != me);
    match (relay_host, &p.tunnel) {
        (Some(h), Some(t)) if t.peer == h => {}
        (Some(h), _) => {
            p.tunnel = None;
            match s.relay_api() {
                Some(api) => match net::Tunnel::member(api, h) {
                    Ok(t) => p.tunnel = Some(t),
                    Err(e) => p.notice(&format!("Couldn't open the Steam relay: {e}.")),
                },
                None => {
                    if !p.relay_missing {
                        p.relay_missing = true;
                        p.notice("The leader is hosting through the Steam relay, but it isn't available with this Steam version.");
                    }
                }
            }
        }
        (None, Some(_)) => p.tunnel = None,
        (None, None) => {}
    }
}

pub fn say(s: &Steam, p: &mut Party, message: &str) {
    let msg: String = message.trim().chars().take(240).collect();
    if p.lobby != 0 && !msg.is_empty() {
        s.send_chat(p.lobby, &msg);
    }
}

/// Names for a set of Steam IDs, as a JSON array body, sorted.
fn names_json(s: &Steam, set: &HashSet<u64>) -> String {
    let mut names: Vec<String> = set.iter().map(|id| s.name_of(*id)).filter(|n| !n.is_empty()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.iter().map(|n| json_str(n)).collect::<Vec<_>>().join(",")
}

/// People for the Party page's People list: everyone favorited, muted or blocked, then recent
/// players, each with their Steam ID (as text) so the page can act on them without typing.
fn people_json(s: &Steam, p: &Party) -> String {
    let me = s.me();
    let mut ids: Vec<u64> = vec![];
    for id in p.favorites.iter().chain(p.muted.iter()).chain(p.blocked.iter()) {
        if !ids.contains(id) && *id != me {
            ids.push(*id);
        }
    }
    ids.sort_by_key(|id| s.name_of(*id).to_lowercase());
    for id in &p.recent {
        if ids.len() >= 30 {
            break;
        }
        if !ids.contains(id) && *id != me {
            ids.push(*id);
        }
    }
    ids.iter()
        .filter_map(|id| {
            let name = s.name_of(*id);
            if name.is_empty() {
                return None;
            }
            Some(format!(
                "{{\"id\":{},\"name\":{},\"fav\":{},\"muted\":{},\"blocked\":{},\"recent\":{},\"member\":{}}}",
                json_str(&id.to_string()),
                json_str(&name),
                p.favorites.contains(id),
                p.muted.contains(id),
                p.blocked.contains(id),
                p.recent.contains(id),
                p.members.contains(id)
            ))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// JSON snapshot for Squirrel's DecodeJSON.
/// A Steam name as the game's menu font can draw it: symbol and emoji characters (✪, ★, 🎮...)
/// show as empty boxes, so they're dropped. For display only; commands still use the real name.
pub fn shown_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !((0x2000..=0x2BFF).contains(&u) || (0xE000..=0xF8FF).contains(&u) || (0xFE00..=0xFE0F).contains(&u) || u >= 0x1F000)
        })
        .collect();
    let kept = kept.trim().to_string();
    if kept.is_empty() { name.to_string() } else { kept }
}

pub fn status_json(s: &Steam, p: &Party) -> String {
    let members = p.members.iter().map(|m| json_str(&s.name_of(*m))).collect::<Vec<_>>().join(",");
    // The same names as the menus can draw them, in the same order as "members".
    let shown = p.members.iter().map(|m| json_str(&shown_name(&s.name_of(*m)))).collect::<Vec<_>>().join(",");
    let (server, pass, leader_name) = if p.lobby != 0 {
        (s.data(p.lobby, "server"), s.data(p.lobby, "pass"), s.name_of(p.owner))
    } else {
        Default::default()
    };
    let invite = p.invite.map(|(_, from)| s.name_of(from)).unwrap_or_default();
    let party_name = if p.lobby != 0 { s.data(p.lobby, "name") } else { String::new() };
    // One true/false per member, in the same order as "members": who has readied up.
    // One true/false per member, in the same order as "members": the leader always counts as ready.
    let ready_list = p.members.iter().map(|m| (*m == p.owner || p.ready.contains(m)).to_string()).collect::<Vec<_>>().join(",");
    let not_ready = p
        .members
        .iter()
        .filter(|m| **m != p.owner && !p.ready.contains(m))
        .map(|m| json_str(&s.name_of(*m)))
        .collect::<Vec<_>>()
        .join(",");
    let host = if p.lobby != 0 { s.data(p.lobby, "host") } else { String::new() };
    let host_kind = if host.starts_with("relay:") { "relay" } else { "" };
    let tunnel_port = p.tunnel.as_ref().filter(|t| t.peer != 0).map(|t| t.port()).unwrap_or(0);
    format!(
        "{{\"steam\":true,\"me\":{},\"inParty\":{},\"creating\":{},\"leader\":{},\"leaderName\":{},\"members\":[{}],\"server\":{},\"pass\":{},\"invite\":{},\"partyName\":{},\"helperVersion\":{},\"private\":{},\"dnd\":{},\"streamer\":{},\"notReady\":[{}],\"chatCount\":{},\"blocked\":{},\"muted\":{},\"favorites\":{},\"serverId\":{},\"readyList\":[{}],\"meReady\":{},\"blockedNames\":[{}],\"mutedNames\":[{}],\"favoriteNames\":[{}],\"people\":[{}],\"hostMode\":{},\"hostKind\":{},\"tunnelPort\":{},\"tunnelUp\":{},\"relayStats\":{},\"netChecking\":{},\"netRuns\":{},\"netLines\":[{}],\"shown\":[{}]}}",
        json_str(&s.my_name()),
        p.lobby != 0,
        p.creating,
        p.lobby != 0 && p.owner == s.me(),
        json_str(&leader_name),
        members,
        json_str(&server),
        json_str(&pass),
        json_str(&invite),
        json_str(&party_name),
        json_str(VERSION),
        p.private,
        json_str(&p.dnd.to_string()),
        p.streamer,
        not_ready,
        p.chat_count,
        json_str(&ids_csv(&p.blocked)),
        json_str(&ids_csv(&p.muted)),
        json_str(&ids_csv(&p.favorites)),
        json_str(&if p.lobby != 0 { s.data(p.lobby, "serverId") } else { String::new() }),
        ready_list,
        p.owner == s.me() || p.ready.contains(&s.me()),
        names_json(s, &p.blocked),
        names_json(s, &p.muted),
        names_json(s, &p.favorites),
        people_json(s, p),
        json_str(&p.host_mode),
        json_str(&host_kind),
        tunnel_port,
        p.tunnel.as_ref().map(|t| t.alive()).unwrap_or(false),
        json_str(&p.tunnel.as_ref().map(|t| t.stats.summary()).unwrap_or_default()),
        p.net_wait.is_some(),
        p.net_runs,
        p.net_lines.iter().map(|l| json_str(l)).collect::<Vec<_>>().join(","),
        shown
    )
}
