//! Party logic. Runs inside the PartyUpSteam helper process, never inside the game.
#![allow(dead_code)]

use crate::mods;
use crate::net;
use crate::output::{self, Outputs};
use crate::presence::{self, Activity, Discord, Idle};
use crate::steam::*;
use crate::voice::Voice;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
    /// Goes up with every invite, so the game knows a new one from the same friend.
    invite_count: u32,
    pub chat: VecDeque<String>,     // for the CLIENT vm (shown in game chat)
    pub notices: VecDeque<String>,  // for the UI vm (console + party screen)
    pub events: VecDeque<String>,   // for the CLIENT vm (pings, callouts)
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
    ready_reset_at: Option<Instant>,
    ready_all: bool,
    /// When a new server cleared our Ready: we're still on our way in for a while.
    was_ready_at: Option<Instant>,
    version_warned: HashSet<u64>,
    /// Members whose relay connection was already announced for this private match.
    relay_announced: HashSet<u64>,
    /// Relay ping per member in ms, refreshed once a second while a private match is on.
    pings: std::collections::HashMap<u64, i32>,
    pinged_at: Option<Instant>,
    rejoining: bool,
    last_failed_join: Option<(u64, Instant)>,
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
    /// How often the Steam invite window couldn't open, and Share Spotify Jam found no link: the menu
    /// watches these to show the player what to do instead.
    invite_misses: u64,
    jam_misses: u64,
    /// Steam's relay functions, looked up once.
    relay: Option<Option<net::RelayApi>>,
    pub voice: Voice,
    /// Our name in the game (it can differ from the Steam name), so the others' HUD finds us.
    ign: String,
    /// The mods we have that matter to a server, "name/version/1|..." (1: switched on), so the
    /// others see what we'd be missing.
    mod_list: String,
    /// What each member still needs for the leader's server, as last announced.
    needs: HashMap<u64, String>,
    pub sync: mods::Sync,
    /// Our callsign, "<banner>.<patch>.<gen>.<level>", so the others see our card.
    card: String,
    idle: Idle,
    /// AFK Detection setting, and whether we're marked right now.
    afk_on: bool,
    afk: bool,
    share_song: bool,
    song_at: Option<Instant>,
    pub discord: Discord,
    /// Northstar's own status is meant to be off.
    discord_instead: bool,
    /// What the game is doing ("Attrition on Kodai"), for Steam's and Discord's status.
    place: String,
    /// "Score 212 to 187", for Discord.
    score: String,
    shown_presence: String,
    marked_at: Option<Instant>,
    slow_at: Option<Instant>,
    /// Steam's own invite window, while it's open.
    invite_window: Option<std::process::Child>,
    /// The game's process.
    pub game: u32,
    /// The speakers the game can play on, for its Audio settings.
    outputs: Outputs,
    output_wait: Option<std::sync::mpsc::Receiver<Outputs>>,
    /// Asked for while the last answer was still on its way. Some(None): only look.
    output_next: Option<Option<String>>,
    output_runs: u32,
}

/// No key, mouse or controller for this long: marked AFK.
const AFK_SECS: u64 = 5 * 60;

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

/// A member's callsign: banner, patch, generation and level, the way the game counts them.
fn parse_card(text: &str) -> Option<[u32; 4]> {
    let v: Vec<u32> = text.split('.').map(|n| n.parse().ok().filter(|n| *n <= 9999)).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// A ping or callout for the party: "<kind> <map> <x> <y> <z>".
fn parse_mark(body: &str) -> Option<(&str, &str, String)> {
    let w: Vec<&str> = body.split_whitespace().collect();
    let [kind, map, x, y, z] = w[..] else { return None };
    let named = matches!(kind, "ping" | "need" | "titan") && map.len() <= 64 && map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let fits = [x, y, z].iter().all(|v| v.parse::<i32>().map(|n| n.abs() <= 100_000).unwrap_or(false));
    (named && fits).then(|| (kind, map, format!("{x} {y} {z}")))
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
        "MARK" if !p.muted.contains(&from) && !p.blocked.contains(&from) => {
            if let Some((kind, map, pos)) = parse_mark(body.trim_start_matches("MARK")) {
                let event = format!(
                    "{{\"kind\":\"{kind}\",\"map\":\"{map}\",\"pos\":\"{pos}\",\"me\":{},\"ign\":{}}}",
                    from == s.me(),
                    json_str(&s.member_data(p.lobby, from, "ign"))
                );
                push(&mut p.events, event);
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

/// Moves `now` to the front of `recent`. False if they're the first ones already, in any order.
fn newest_first(recent: &mut Vec<u64>, now: &[u64]) -> bool {
    if now.iter().all(|m| recent.iter().take(now.len()).any(|r| r == m)) {
        return false;
    }
    recent.retain(|r| !now.contains(r));
    recent.splice(0..0, now.iter().copied());
    recent.truncate(RECENT_MAX);
    true
}

/// Remembers the people you've partied with, newest first.
fn note_recent(s: &Steam, p: &mut Party) {
    load_saved(p);
    let me = s.me();
    let others: Vec<u64> = p.members.iter().copied().filter(|m| *m != me).collect();
    if newest_first(&mut p.recent, &others) {
        save_recent(p);
    }

    // Your last party: everyone who was in this one at some point. A new party starts a new
    // list once someone else is in it.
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
        return p.notice("You're in a party already.");
    }
    let saved = read_file("last_party.txt");
    let mut parts = saved.split_whitespace();
    let lobby: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let when: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    if lobby == 0 || now_secs().saturating_sub(when) > REJOIN_WINDOW_SECS {
        return p.notice("There's no party to go back to. You can rejoin one for 15 minutes after a crash or restart.");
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
                // Steam can report one failed join twice; only say it once. A new try later counts.
                if p.last_failed_join.map(|(l, at)| l == e.lobby && at.elapsed() < Duration::from_secs(3)).unwrap_or(false) {
                    return;
                }
                p.last_failed_join = Some((e.lobby, Instant::now()));
                p.invite = p.invite.filter(|(l, _)| *l != e.lobby);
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
            p.last_failed_join = None;
            p.invite = p.invite.filter(|(l, _)| *l != e.lobby); // accepted, here or in Steam
            p.shown_presence.clear(); // it names the party
            if p.lobby != 0 && p.lobby != e.lobby {
                s.leave_lobby(p.lobby);
            }
            p.lobby = e.lobby;
            p.owner = 0;
            p.version_warned.clear();
            p.ready.clear();
            p.ready_known = false;
            p.ready_server.clear();
            p.needs.clear();
            s.set_member_data(e.lobby, "ver", VERSION);
            s.set_member_data(e.lobby, "needs", "");
            s.set_member_data(e.lobby, "mods", &p.mod_list);
            s.set_member_data(e.lobby, "ready", "");
            s.set_member_data(e.lobby, "wait", "");
            s.set_member_data(e.lobby, "afk", if p.afk { "1" } else { "" });
            s.set_member_data(e.lobby, "ign", &p.ign);
            s.set_member_data(e.lobby, "card", &p.card);
            if let Some(relay) = relay_api(s, p) {
                relay.init_relay(); // so the first words of voice chat aren't lost
            }
            refresh_members(s, p);
            p.owner = s.owner(e.lobby);
            if p.owner == s.me() && p.private {
                s.set_type(e.lobby, 0);
            }
            s.set_rich_presence("connect", &format!("+partyup_lobby {}", e.lobby));
            if p.owner == s.me() {
                let inviting = p.open_invite_after_create || !p.pending_invites.is_empty();
                p.notice(if inviting { "Party created." } else { "Party created. Use Invite Friends to add people." });
            } else {
                p.notice(&if p.streamer { "Joined the party.".to_string() } else { format!("Joined {}'s party.", s.name_of(p.owner)) });
            }
            if p.open_invite_after_create {
                p.open_invite_after_create = false;
                invite_window(s, p);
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
            // A party member's PC wants to talk to ours: voice chat, or their game joining our
            // private match. Nobody outside the party gets through.
            let Some(from) = net::identity_at(data, 0) else { return };
            let ours = p.tunnel.as_ref().map(|t| t.peer == from).unwrap_or(false);
            let member = p.lobby != 0 && s.members(p.lobby).contains(&from) && !p.blocked.contains(&from);
            match relay_api(s, p) {
                Some(relay) if ours || member => relay.accept(from),
                _ => log::warn!("Refused a connection from {} (not in the party)", s.name_of(from)),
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
                log::warn!("Connection with {} failed (reason {reason}: {debug})", s.name_of(user));
                // Only worth a notice during a private match: voice chat reconnects by itself.
                let match_on = p.tunnel.as_ref().map(|t| t.peer == user || t.is_allowed(user)).unwrap_or(false);
                if match_on {
                    p.relay_announced.remove(&user);
                    let shown = who(s, p, user, false);
                    p.notice(&format!("The connection with {shown} failed (reason {reason}: {debug})."));
                }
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
                    p.invite_count += 1;
                    s.request_data(i.lobby); // who's in it, for the invite pop-up
                    p.notice(&format!("{} invited you to a party. Open the Party page, or type /p accept.", who(s, p, i.user, true)));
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
    if let Some(mut window) = p.invite_window.take() {
        let _ = window.kill();
    }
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
    p.voice.stop();
    s.clear_rich_presence();
    p.shown_presence.clear();
}

/// Steam's relay functions, looked up the first time they're needed.
fn relay_api(s: &Steam, p: &mut Party) -> Option<net::RelayApi> {
    *p.relay.get_or_insert_with(|| s.relay_api())
}

// ------------------------------------------------------------------ commands from the game

pub fn create(s: &Steam, p: &mut Party) {
    if p.lobby == 0 && !p.creating {
        p.creating = true;
        s.create_lobby(MAX_PARTY);
    }
}

/// Opens Steam's own invite window (see overlay.rs), starting a party first if needed.
pub fn invite_window(s: &Steam, p: &mut Party) {
    if p.lobby == 0 {
        p.open_invite_after_create = true;
        return create(s, p);
    }
    if p.invite_window.is_some() {
        return; // it's on top of the game already, or on its way after a double click
    }
    // Over an exclusive full-screen game, any other window would minimize it.
    if crate::overlay::game_owns_the_screen() {
        p.invite_misses += 1;
        return;
    }
    let started = std::env::current_exe()
        .and_then(|exe| std::process::Command::new(exe).arg("--invite-window").arg(p.lobby.to_string()).spawn());
    match started {
        Ok(child) => p.invite_window = Some(child),
        Err(e) => {
            log::warn!("Steam's invite window didn't start: {e}");
            p.invite_misses += 1;
        }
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
    let here = s.members(lobby);
    if here.contains(&user) {
        return p.notice(&format!("{} is in your party already.", who(s, p, user, true)));
    }
    if here.len() >= MAX_PARTY as usize {
        return p.notice(&format!("Your party is full, so {name} can't be invited."));
    }
    if s.invite_user(lobby, user) {
        p.notice(&format!("Invite sent to {name}."));
    } else {
        p.notice(&format!("Couldn't invite {name}."));
    }
}

/// Steam friends as JSON for the in-game invite list, sorted here because the game's script engine
/// takes a noticeable moment to sort a few hundred: people you've partied with lately and friends
/// in Titanfall 2 first, then online, away and offline, A to Z in each.
pub fn friends_json(s: &Steam, p: &mut Party) -> String {
    load_saved(p);
    let members = if p.lobby != 0 { s.members(p.lobby) } else { Vec::new() };
    let me = s.me();
    let friends = s.friends();
    let mut people: Vec<(Friend, bool)> = Vec::new();
    // Recent players who aren't on your friends list (shown under Recent Players only).
    for id in &p.recent {
        if *id == me || friends.iter().any(|f| f.id == *id) || p.blocked.contains(id) {
            continue;
        }
        let name = s.name_of(*id);
        if !name.is_empty() && name != "[unknown]" {
            people.push((Friend { id: *id, name, state: s.state_of(*id), game: 0 }, false));
        }
    }
    people.extend(friends.into_iter().map(|f| (f, true)));

    let mut rows: Vec<(u8, String, String)> = people
        .iter()
        .map(|(f, friend)| {
            let recent = p.recent.iter().position(|r| *r == f.id);
            let tf2 = f.game == 1237970;
            let in_party = members.contains(&f.id);
            let order = match f.state {
                _ if in_party => 5,
                0 => 4,
                _ if tf2 || recent.is_some() => 0,
                1 | 5 | 6 if f.game == 0 => 1,
                1 | 5 | 6 => 2,
                _ => 3,
            };
            let name = shown_name(&f.name);
            let json = format!(
                "{{\"id\":\"{}\",\"name\":{},\"state\":{},\"tf2\":{tf2},\"game\":{},\"inParty\":{in_party},\"recent\":{},\"recentRank\":{},\"friend\":{friend}}}",
                f.id,
                json_str(&name),
                f.state,
                f.game != 0,
                recent.is_some(),
                recent.map(|i| i as i64).unwrap_or(999),
            );
            (order, name.to_lowercase(), json)
        })
        .collect();
    rows.sort();
    let list: Vec<String> = rows.into_iter().map(|r| r.2).collect();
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
            if !p.host_mode.is_empty() {
                return p.notice("You're already hosting a private match.");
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
        // Member: waiting for a slot on the leader's full server ("1"), or not any more ("").
        "WAIT" => {
            if p.lobby != 0 && s.member_data(p.lobby, s.me(), "wait") != arg {
                s.set_member_data(p.lobby, "wait", arg);
            }
        }
        "INVITERECENT" => invite_recent(s, p),
        "STEAMINVITE" => invite_window(s, p),
        "IGN" => {
            p.ign = arg.chars().filter(|c| !c.is_control()).take(64).collect();
            if p.lobby != 0 {
                s.set_member_data(p.lobby, "ign", &p.ign);
            }
        }
        "CARD" => {
            if parse_card(arg).is_some() {
                p.card = arg.to_string();
                if p.lobby != 0 {
                    s.set_member_data(p.lobby, "card", arg);
                }
            }
        }
        "MODLIST" => {
            // Steam takes up to 8 KB for this. Half a list would only mislead.
            p.mod_list = if arg.len() < 8000 { arg.to_string() } else { String::new() };
            if p.lobby != 0 {
                s.set_member_data(p.lobby, "mods", &p.mod_list);
            }
        }
        // The mods we're missing for the leader's server, "+" while we get them, "" when all's well.
        "NEEDS" => {
            let text = short(arg);
            if p.lobby != 0 && s.member_data(p.lobby, s.me(), "needs") != text {
                s.set_member_data(p.lobby, "needs", &text);
            }
        }
        "SYNC" => p.sync.start(mods::parse_needs(arg)),
        "SYNCCANCEL" => p.sync.cancel(),
        "MODSWITCHED" => mods::remember_switched(arg),
        "PLACE" => {
            p.place = arg.chars().filter(|c| !c.is_control()).take(80).collect();
            p.score.clear(); // of the match before
        }
        "SCORE" => p.score = arg.chars().filter(|c| !c.is_control()).take(40).collect(),
        // Ping or callout: goes to the whole party (us too) as a control message.
        "MARK" => {
            let soon = p.marked_at.map(|t| t.elapsed() < Duration::from_millis(700)).unwrap_or(false);
            if p.lobby != 0 && !soon && parse_mark(arg).is_some() {
                p.marked_at = Some(Instant::now());
                send_control(s, p, &format!("MARK {arg}"));
            }
        }
        "VOICE" => p.voice.set_mode(arg),
        "VOLUME" => p.voice.set_volume(arg),
        "GAIN" => p.voice.set_gain(arg),
        "THRESHOLD" => p.voice.set_threshold(arg),
        "MIC" => p.voice.set_mic(arg),
        "SPEAKER" => p.voice.set_speaker(arg),
        "VOICETEST" => p.voice.set_test(arg),
        "OUTPUTS" => p.output_next = Some(p.output_next.take().flatten()),
        "OUTPUT" => p.output_next = Some(Some(arg.to_string())),
        "TALK" => p.voice.talk(arg == "1"),
        "AFK" => p.afk_on = arg == "1",
        "SONG" => {
            p.share_song = arg == "1";
            p.song_at = None;
            if !p.share_song && p.lobby != 0 {
                s.set_member_data(p.lobby, "song", "");
            }
        }
        "JAM" => {
            if p.lobby == 0 {
                return p.notice("You're not in a party.");
            }
            // "copied": from the menu, the link is whatever was copied last.
            let link = if arg == "copied" { presence::copied_jam_link() } else { presence::jam_link(arg) };
            match link {
                Some(link) => {
                    s.set_member_data(p.lobby, "jam", &link);
                    say(s, p, "I'm sharing my Spotify Jam. Join it from the Party page.");
                }
                None if arg.is_empty() => {
                    s.set_member_data(p.lobby, "jam", "");
                    p.notice("Your Spotify Jam link is gone from the party.");
                }
                None if arg == "copied" => p.jam_misses += 1,
                None => p.notice("That isn't a Spotify Jam link. In Spotify, start a Jam and copy its invite link."),
            }
        }
        "DISCORD" => p.discord.set_app(arg),
        // PartyUp's status instead of Northstar's own, or next to it.
        "DISCORDONLY" => {
            p.discord_instead = arg == "1";
            match mods::packages_root().map(|r2| presence::northstar_status(&r2, !p.discord_instead)) {
                Ok(Ok(true)) if p.discord_instead => p.notice("Northstar's own Discord status is off from the next time you start the game, and PartyUp's takes its place."),
                Ok(Ok(true)) => p.notice("Northstar's own Discord status is back from the next time you start the game."),
                Ok(Err(e)) => p.notice(&format!("Couldn't change Northstar's own Discord status: {e}")),
                Ok(Ok(false)) => {}
                Err(e) => log::info!("[discord] {e}"),
            }
        }
        "LETIN" => match p.discord.answer(arg != "0") {
            Some(name) if arg != "0" => {
                let name = if p.streamer { "They".to_string() } else { shown_name(&name) };
                p.notice(&format!("{name} can join from Discord now."));
            }
            Some(_) => {}
            None => p.notice("Nobody is asking to join from Discord right now."),
        },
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
    p.relay_announced.clear();
    p.tunnel = Some(net::Tunnel::host(api, others(s, p)));
    p.host_mode = "relay".into();
    s.set_data(p.lobby, "host", &format!("relay:{}", s.me()));
    p.notice("Hosting a private match. Party members join automatically and bring their loadouts.");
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
        p.notice("Stopped hosting.");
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
                p.was_ready_at = Some(Instant::now());
            }
            // Everyone's ready clears now: that's expected, so don't announce it.
            p.ready_reset_at = Some(Instant::now());
        }
        p.ready_server = server;
    }
    let quiet = p.ready_reset_at.map(|t| t.elapsed() < Duration::from_secs(15)).unwrap_or(false);

    // Members who are away don't hold the party up.
    let others: Vec<u64> = p.members.iter().copied().filter(|m| *m != p.owner && s.member_data(p.lobby, *m, "afk") != "1").collect();
    let now: HashSet<u64> = others.iter().copied().filter(|m| s.member_data(p.lobby, *m, "ready") == "1").collect();
    if !p.ready_known {
        p.ready_known = true;
        p.ready = now;
        return;
    }
    let need = others.len();
    let have = now.len();
    let all = need > 0 && have == need;
    if now == p.ready && all == p.ready_all {
        return;
    }
    // Also when the last one we waited for leaves or goes AFK.
    if all && !p.ready_all {
        let can = if p.owner == me { "You can start." } else { "The leader can start." };
        p.notice(&format!("Everyone is Ready ({have}/{need}). {can}"));
    } else {
        let became: Vec<u64> = now.difference(&p.ready).copied().filter(|id| *id != me).collect();
        // Not someone who became the leader or went AFK: they just don't have to ready up now.
        let stopped: Vec<u64> = p.ready.difference(&now).copied().filter(|id| *id != me && others.contains(id)).collect();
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
    p.ready_all = all;
}

/// A list of mods from another PC, fit for a line of text.
fn short(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if text.chars().count() <= 200 { text } else { text.chars().take(197).collect::<String>() + "..." }
}

/// Tells the party who can't follow the leader yet because of missing mods.
fn update_needs(s: &Steam, p: &mut Party) {
    let me = s.me();
    p.needs.retain(|m, _| p.members.contains(m));
    for m in p.members.clone() {
        let now = short(&s.member_data(p.lobby, m, "needs"));
        if now == p.needs.get(&m).map(String::as_str).unwrap_or("") {
            continue;
        }
        if m != me && !now.is_empty() {
            let n = who(s, p, m, true);
            p.notice(&if now == "+" {
                format!("{n} is getting the mods, then joins.")
            } else {
                format!("{n} needs {now} to join. Sync and Join on their Party page gets it.")
            });
        }
        p.needs.insert(m, now);
    }
}

/// Once a second: away from the keyboard, Spotify, Steam's status text, Steam's invite window.
fn slow_tick(s: &Steam, p: &mut Party) {
    if p.slow_at.map(|t| t.elapsed() < Duration::from_secs(1)).unwrap_or(false) {
        return;
    }
    p.slow_at = Some(Instant::now());

    if let Some(child) = p.invite_window.as_mut() {
        if let Ok(Some(status)) = child.try_wait() {
            p.invite_window = None;
            if status.code() != Some(crate::overlay::DONE) {
                log::info!("Steam's invite window couldn't open ({:?})", status.code());
                p.invite_misses += 1;
            }
        }
    }

    // Someone who readied up wants in, however long they've sat waiting for the leader.
    let ready = p.lobby != 0 && s.member_data(p.lobby, s.me(), "ready") == "1";
    let was_ready = p.was_ready_at.map(|t| t.elapsed() < Duration::from_secs(180)).unwrap_or(false);
    let afk = p.afk_on && !ready && !was_ready && p.idle.seconds() >= AFK_SECS;
    if afk != p.afk {
        p.afk = afk;
        if p.lobby != 0 {
            s.set_member_data(p.lobby, "afk", if afk { "1" } else { "" });
            if p.members.len() > 1 {
                p.notice(if afk {
                    "You're marked AFK: the party can start without you, and you'll join them when you're back."
                } else {
                    "Welcome back: you're no longer marked AFK."
                });
            }
        }
    }
    if p.lobby == 0 {
        return;
    }

    if p.share_song && p.song_at.map(|t| t.elapsed() >= Duration::from_secs(5)).unwrap_or(true) {
        p.song_at = Some(Instant::now());
        let song = presence::spotify_song();
        if song != s.member_data(p.lobby, s.me(), "song") {
            s.set_member_data(p.lobby, "song", &song);
        }
    }

    // For people we invite: each member's patch, so their pop-up shows who's here.
    if s.owner(p.lobby) == s.me() {
        let patches: Vec<String> = p
            .members
            .iter()
            .map(|m| parse_card(&s.member_data(p.lobby, *m, "card")).map(|c| c[1]).unwrap_or(0).to_string())
            .collect();
        let patches = patches.join(".");
        if s.data(p.lobby, "patches") != patches {
            s.set_data(p.lobby, "patches", &patches);
        }
    }

    let place = if p.place.is_empty() { String::new() } else { format!(", {}", p.place) };
    let text = format!("In a party ({}/{MAX_PARTY}){place}", p.members.len());
    if text != p.shown_presence {
        s.set_rich_presence("status", &text);
        s.set_rich_presence("steam_player_group", &p.lobby.to_string());
        s.set_rich_presence("steam_player_group_size", &p.members.len().to_string());
        p.shown_presence = text;
    }
}

fn discord_tick(s: &Steam, p: &mut Party) {
    // On its own it's always there, like Northstar's was. Next to Northstar's, only for a party.
    let shown = p.lobby != 0 || (p.discord_instead && p.discord.alone);
    let activity = shown.then(|| Activity {
        place: if p.place.is_empty() { "In the Lobby".into() } else { p.place.clone() },
        score: p.score.clone(),
        party: (p.lobby != 0).then(|| (format!("partyup-{}", p.lobby), p.members.len().max(1), MAX_PARTY as usize)),
        join: (p.lobby != 0 && !p.private && p.members.len() < MAX_PARTY as usize).then_some(p.lobby),
    });
    // With Do Not Disturb, only the Party page shows it.
    if std::mem::take(&mut p.discord.news) && !p.discord.asking().is_empty() && p.dnd != 1 {
        let who = if p.streamer { "Someone".to_string() } else { shown_name(p.discord.asking()) };
        p.notice(&format!("{who} asks to join from Discord. Let them in on the Party page, or with /p letin."));
    }
    if let Some(lobby) = p.discord.tick(activity.as_ref()) {
        if lobby != p.lobby {
            p.notice("Joining the party from Discord...");
            s.join_lobby(lobby);
        }
    }
}

/// Once a second while a private match is on: the relay ping to each member (host) or to the
/// host (member).
fn update_pings(s: &Steam, p: &mut Party) {
    if p.pinged_at.map(|t| t.elapsed() < Duration::from_secs(1)).unwrap_or(false) {
        return;
    }
    p.pinged_at = Some(Instant::now());
    p.pings.clear();
    let relay = relay_api(s, p);
    let (Some(t), Some(api)) = (&p.tunnel, relay) else { return };
    let targets = if t.peer == 0 { others(s, p) } else { HashSet::from([t.peer]) };
    p.pings = targets.into_iter().map(|id| (id, api.ping(id))).collect();
}

/// The game's Audio settings: one question to Windows at a time, the newest choice last.
fn output_tick(p: &mut Party) {
    if let Some(rx) = &p.output_wait {
        match rx.try_recv() {
            Ok(o) => p.outputs = o,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => {}
        }
        p.output_wait = None;
        p.output_runs += 1;
    }
    if let Some(pick) = p.output_next.take() {
        p.output_wait = Some(output::ask(p.game, pick));
    }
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

    slow_tick(s, p);
    discord_tick(s, p);
    output_tick(p);
    if p.lobby == 0 {
        // The Voice Chat page works without a party, too.
        p.voice.tick(None, &HashSet::new(), &HashSet::new());
        return;
    }
    let me = s.me();
    update_ready(s, p);
    update_needs(s, p);
    update_pings(s, p);

    let peers = others(s, p);
    let hear = peers.iter().copied().filter(|u| !p.muted.contains(u) && !p.blocked.contains(u)).collect();
    let relay = relay_api(s, p);
    p.voice.tick(relay, &peers, &hear);

    // Host: say who's coming in, once each.
    for user in p.tunnel.as_ref().map(|t| t.take_joined()).unwrap_or_default() {
        if p.relay_announced.insert(user) {
            let shown = who(s, p, user, true);
            p.notice(&format!("{shown} is connecting to your private match."));
        }
    }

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

/// JSON snapshot of the party for the scripts' DecodeJSON.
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
    // One true/false per member, in the same order as "members": the leader always counts as ready.
    let ready_list = p.members.iter().map(|m| (*m == p.owner || p.ready.contains(m)).to_string()).collect::<Vec<_>>().join(",");
    let not_ready = p
        .members
        .iter()
        .filter(|m| **m != p.owner && !p.ready.contains(m) && s.member_data(p.lobby, **m, "afk") != "1")
        .map(|m| json_str(&s.name_of(*m)))
        .collect::<Vec<_>>()
        .join(",");
    // Same order as "members": relay ping in ms (-1: none), and who waits for a slot on the
    // leader's full server. waitAhead: how many of them get a slot before you.
    let pings = p.members.iter().map(|m| p.pings.get(m).copied().unwrap_or(-1).to_string()).collect::<Vec<_>>().join(",");
    let waiting: Vec<bool> = p.members.iter().map(|m| *m != p.owner && s.member_data(p.lobby, *m, "wait") == "1").collect();
    let wait_ahead = p.members.iter().zip(&waiting).take_while(|(m, _)| **m != s.me()).filter(|(_, w)| **w).count();
    let waiting = waiting.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(",");
    // Numbers only, whatever the inviter's lobby says.
    let invite_patches = p
        .invite
        .map(|(lobby, _)| s.data(lobby, "patches"))
        .unwrap_or_default()
        .split('.')
        .filter_map(|n| n.parse::<u16>().ok())
        .take(MAX_PARTY as usize)
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",");
    let cards = p
        .members
        .iter()
        .map(|m| json_str(&Some(s.member_data(p.lobby, *m, "card")).filter(|c| parse_card(c).is_some()).unwrap_or_default()))
        .collect::<Vec<_>>()
        .join(",");
    let text = |key: &str| p.members.iter().map(|m| json_str(&s.member_data(p.lobby, *m, key))).collect::<Vec<_>>().join(",");
    let flags = |f: &dyn Fn(u64) -> bool| p.members.iter().map(|m| f(*m).to_string()).collect::<Vec<_>>().join(",");
    let (igns, songs, mod_lists) = (text("ign"), text("song"), text("mods"));
    let needs = p.members.iter().map(|m| json_str(&short(&s.member_data(p.lobby, *m, "needs")))).collect::<Vec<_>>().join(",");
    let (sync, sync_text) = p.sync.status();
    // Only real Spotify links: the game opens them in a browser.
    let jams = p.members.iter().map(|m| json_str(&presence::jam_link(&s.member_data(p.lobby, *m, "jam")).unwrap_or_default())).collect::<Vec<_>>().join(",");
    let afk = flags(&|m| s.member_data(p.lobby, m, "afk") == "1");
    let talking = flags(&|m| p.voice.talking(m, s.me()));
    // To pick from, while the Voice Chat page is open.
    let listed = |all: Vec<crate::audio::Device>| {
        let one = |d: &crate::audio::Device| format!("{{\"id\":{},\"name\":{}}}", json_str(&d.id), json_str(&shown_name(&d.name)));
        all.iter().map(one).collect::<Vec<_>>().join(",")
    };
    let (mics, speakers) = p.voice.devices();
    let (mics, speakers) = (listed(mics), listed(speakers));
    let outputs = listed(p.outputs.devices.clone());
    let host = if p.lobby != 0 { s.data(p.lobby, "host") } else { String::new() };
    let host_kind = if host.starts_with("relay:") { "relay" } else { "" };
    let tunnel_port = p.tunnel.as_ref().filter(|t| t.peer != 0).map(|t| t.port()).unwrap_or(0);
    format!(
        "{{\"steam\":true,\"me\":{},\"inParty\":{},\"creating\":{},\"leader\":{},\"leaderName\":{},\"members\":[{}],\"server\":{},\"pass\":{},\"invite\":{},\"partyName\":{},\"helperVersion\":{},\"helperId\":{},\"private\":{},\"dnd\":{},\"streamer\":{},\"notReady\":[{}],\"chatCount\":{},\"blocked\":{},\"muted\":{},\"favorites\":{},\"serverId\":{},\"readyList\":[{}],\"meReady\":{},\"blockedNames\":[{}],\"mutedNames\":[{}],\"favoriteNames\":[{}],\"people\":[{}],\"hostMode\":{},\"hostKind\":{},\"tunnelPort\":{},\"tunnelUp\":{},\"relayStats\":{},\"netChecking\":{},\"netRuns\":{},\"inviteMisses\":{},\"jamMisses\":{},\"netLines\":[{}],\"shown\":[{}],\"pings\":[{}],\"waitList\":[{}],\"waitAhead\":{},\"igns\":[{}],\"songs\":[{}],\"jams\":[{}],\"afkList\":[{}],\"talking\":[{}],\"meAfk\":{},\"voiceError\":{},\"mics\":[{}],\"speakers\":[{}],\"discord\":\"{}\",\"cards\":[{}],\"inviteCount\":{},\"invitePatches\":[{}],\"needsList\":[{}],\"modLists\":[{}],\"sync\":\"{}\",\"syncText\":{},\"syncRuns\":{},\"outputs\":[{}],\"gameOutput\":{},\"outputError\":{},\"outputRuns\":{},\"discordAsk\":{},\"discordAlone\":{}}}",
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
        std::process::id(),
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
        p.invite_misses,
        p.jam_misses,
        p.net_lines.iter().map(|l| json_str(l)).collect::<Vec<_>>().join(","),
        shown,
        pings,
        waiting,
        wait_ahead,
        igns,
        songs,
        jams,
        afk,
        talking,
        p.afk,
        json_str(&p.voice.error()),
        mics,
        speakers,
        p.discord.status(),
        cards,
        p.invite_count,
        invite_patches,
        needs,
        mod_lists,
        sync,
        json_str(&sync_text),
        p.sync.runs,
        outputs,
        json_str(&p.outputs.picked),
        json_str(&p.outputs.error),
        p.output_runs,
        json_str(&shown_name(p.discord.asking())),
        p.discord.alone
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_checked() {
        assert_eq!(parse_mark(" ping mp_forwardbase_kodai 100 -20 7"), Some(("ping", "mp_forwardbase_kodai", "100 -20 7".into())));
        for bad in ["", "ping mp_x 1 2", "ping mp_x 1 2 3 4", "boom mp_x 1 2 3", "ping mp_x\"} 1 2 3", "ping mp_x 1 2 9999999", "ping mp_x a b c"] {
            assert!(parse_mark(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn recent_players_only_change_when_someone_new_is_there() {
        let mut recent = vec![1, 2, 3];
        assert!(!newest_first(&mut recent, &[]));
        assert!(!newest_first(&mut recent, &[2, 1]), "already the newest, in whatever order");
        assert!(newest_first(&mut recent, &[3, 9]));
        assert_eq!(recent, [3, 9, 1, 2]);
        assert!(!newest_first(&mut recent, &[9, 3]));
        assert!(newest_first(&mut recent, &(100..140).collect::<Vec<_>>()));
        assert_eq!(recent.len(), RECENT_MAX);
    }

    #[test]
    fn callsigns_are_checked() {
        assert_eq!(parse_card("12.4.7.33"), Some([12, 4, 7, 33]));
        for bad in ["", "1.2.3", "1.2.3.4.5", "-1.2.3.4", "1.2.3.x", "99999.1.1.1"] {
            assert!(parse_card(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn names_the_menu_font_can_draw() {
        assert_eq!(shown_name("\u{272a}Thunder"), "Thunder");
        assert_eq!(shown_name("\u{272a}"), "\u{272a}");
    }

    #[test]
    fn json_text_is_escaped() {
        assert_eq!(json_str("a\"b\\\n\u{1}"), "\"a\\\"b\\\\\\n\"");
    }
}
