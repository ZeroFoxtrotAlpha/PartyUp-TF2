//! Talking to PartyUp in the game. PartyUp 1.7 and newer takes a request to join a server, whether
//! the game is just starting or has been running for hours, and says where you are and who's in
//! your party. Both are small files in PartyUp's save folder, which nothing else writes to. No UI.

use crate::modman::Entry;
use crate::servers::{plain_name, Server};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const JOIN_FILE: &str = "manager-join.json";
const STATE_FILE: &str = "manager-state.json";
/// The script that does PartyUp's half. A PartyUp without it can't be asked.
const SCRIPT: &str = "mod/scripts/vscripts/ui/partyup_manager.nut";
/// The one that gets and loads mods without restarting the game.
const SYNC_SCRIPT: &str = "mod/scripts/vscripts/ui/partyup_sync.nut";

/// The way to a PartyUp that's switched on and new enough.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    dir: PathBuf,
    /// This PartyUp can get a server's mods and load them while the game runs.
    pub syncs: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Where {
    #[default]
    Menu,
    Loading,
    Lobby,
    /// A private match lobby, yours or someone else's.
    Private,
    Match,
    Campaign,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Idle,
    Joining,
    /// The game asks whether to leave the match you're in.
    Asking,
    Joined,
    Failed,
}

/// What PartyUp says is going on in the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub at: Where,
    pub server: String,
    /// A private match on this PC.
    pub own: bool,
    /// Open to your party.
    pub hosting: bool,
    /// How many are in your party, you included.
    pub party: u32,
    /// The others' names (none in Streamer Mode).
    pub with: Vec<String>,
    pub leader: bool,
    pub not_ready: u32,
    /// The last request PartyUp took, and how it's going.
    pub ask: String,
    pub step: Step,
    pub why: String,
    pub joining: String,
}

/// What PartyUp calls the private match a party leader hosts.
const PRIVATE_MATCH: &str = "Private Match";

impl State {
    pub fn in_match(&self) -> bool {
        matches!(self.at, Where::Match | Where::Private)
    }
    /// On this server right now. PartyUp gives the name the way the game has it, which can be shorter.
    pub fn on(&self, s: &crate::servers::Server) -> bool {
        self.in_match() && !self.own && !self.server.is_empty() && (self.server == s.name || self.server == crate::servers::game_name(&s.full_name))
    }
    /// A private match the party leader hosts, or your own.
    pub fn private_match(&self) -> bool {
        self.in_match() && (self.own || self.server == PRIVATE_MATCH)
    }
    pub fn follower(&self) -> bool {
        self.party > 1 && !self.leader
    }
    /// "Thunder and Cole", or "2 others" when the names are hidden.
    pub fn company(&self) -> Option<String> {
        let others = self.party.saturating_sub(1);
        Some(match self.with.as_slice() {
            _ if others == 0 => return None,
            [] => if others == 1 { t!("link.1_other").into() } else { t!("link.others", others) },
            [a] => a.clone(),
            [a, b] => t!("link.and", a, b),
            [a, b, rest @ ..] => t!("link.and_more", a, b, rest = rest.len()),
        })
    }
}

impl Link {
    pub fn find(r2: &Path, installed: &[Entry]) -> Option<Link> {
        let part = installed.iter().flat_map(|e| &e.mods).find(|m| m.enabled && m.info.name == crate::core::MOD_NAME && m.dir.join(SCRIPT).is_file())?;
        // Northstar names a mod's save folder after the folder the mod is in.
        Some(Link { dir: r2.join("save_data").join(part.dir.file_name()?), syncs: part.dir.join(SYNC_SCRIPT).is_file() })
    }

    /// Leaves a request to join, with `sync` if PartyUp should get and switch mods for it. Returns
    /// its number, which PartyUp puts in its state once it has it.
    pub fn ask(&self, server: &Server, password: &str, sync: bool) -> Result<String, String> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let now = crate::sys::unix_time();
        let ask = format!("{now}-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let request = serde_json::json!({ "ask": ask, "at": now, "id": server.id, "name": server.full_name, "password": password, "sync": sync });
        fs::create_dir_all(&self.dir).map_err(|e| crate::core::denied(&self.dir, e))?;
        // Written under another name first, so the game never reads half of it.
        let (file, tmp) = (self.dir.join(JOIN_FILE), self.dir.join("manager-join.tmp"));
        fs::write(&tmp, request.to_string()).and_then(|_| fs::rename(&tmp, &file)).map_err(|e| crate::core::denied(&file, e))?;
        Ok(ask)
    }

    /// Takes a request back. False if PartyUp already has it.
    pub fn take_back(&self) -> bool {
        take_away(&self.dir.join(JOIN_FILE))
    }

    /// Takes back this request if PartyUp still hasn't picked it up, and leaves any newer one.
    pub fn expire(&self, ask: &str) {
        let waiting = fs::read(self.dir.join(JOIN_FILE)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if waiting.is_some_and(|w| w["ask"] == ask) {
            self.take_back();
        }
    }

    pub fn state(&self) -> Option<State> {
        parse_state(&fs::read(self.dir.join(STATE_FILE)).ok()?)
    }

    /// The game closed: what it said last doesn't count any more.
    pub fn forget_state(&self) {
        let _ = fs::remove_file(self.dir.join(STATE_FILE));
    }
}

/// Takes back whatever request is still lying around in this R2Northstar folder.
pub fn take_back_all(r2: &Path) {
    for dir in fs::read_dir(r2.join("save_data")).into_iter().flatten().flatten() {
        take_away(&dir.path().join(JOIN_FILE));
    }
}

/// Deletes a file the game looks for while it runs. False if it wasn't there. It gets another name first: while
/// Windows deletes a file, whoever looks for it is told "access denied" for a moment, and Northstar closes the game
/// over that. Nobody looks for the other name.
pub fn take_away(file: &Path) -> bool {
    let away = file.with_extension("old");
    let there = fs::rename(file, &away).is_ok();
    // There can be a server's password in it, so one that was left behind goes too.
    let _ = fs::remove_file(&away);
    there
}

pub fn parse_state(body: &[u8]) -> Option<State> {
    let j: serde_json::Value = serde_json::from_str(&String::from_utf8_lossy(body)).ok()?;
    let text = |k: &str| j[k].as_str().unwrap_or("").to_string();
    Some(State {
        at: match j["where"].as_str()? {
            "loading" => Where::Loading,
            "lobby" => Where::Lobby,
            "private" => Where::Private,
            "match" => Where::Match,
            "campaign" => Where::Campaign,
            _ => Where::Menu,
        },
        server: plain_name(&text("server")),
        own: j["own"].as_bool().unwrap_or(false),
        hosting: j["hosting"].as_bool().unwrap_or(false),
        party: j["party"].as_u64().unwrap_or(1) as u32,
        with: j["with"].as_array().map(|a| a.iter().filter_map(|n| n.as_str()).map(str::to_string).collect()).unwrap_or_default(),
        leader: j["leader"].as_bool().unwrap_or(true),
        not_ready: j["notReady"].as_u64().unwrap_or(0) as u32,
        ask: text("ask"),
        step: match j["step"].as_str().unwrap_or("") {
            "joining" => Step::Joining,
            "asking" => Step::Asking,
            "joined" => Step::Joined,
            "failed" => Step::Failed,
            _ => Step::Idle,
        },
        why: plain_name(&text("why")),
        joining: plain_name(&text("joining")),
    })
}
