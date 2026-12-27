//! Northstar's server list: who's playing, what each server needs, getting your mods in sync with
//! one, and handing the game a request to join it. No UI here.

use crate::http::*;
use crate::modman::{is_core, EnabledMods, Entry};
use crate::thunderstore::{Catalog, Pick};
use std::fs;
use std::path::Path;

const SERVERS_URL: &str = "https://northstar.tf/client/servers";

#[derive(Clone, Debug)]
pub struct Server {
    pub id: String,
    pub name: String,
    /// With its color codes, the way the game has it.
    pub full_name: String,
    pub description: String,
    pub players: u32,
    pub max: u32,
    pub map: String,
    pub mode: String,
    pub region: String,
    pub password: bool,
    /// Mods everyone needs (name, version), without Northstar's own.
    pub needs: Vec<(String, String)>,
}

impl Server {
    /// "Attrition on Glitch"
    pub fn playing(&self) -> String {
        if self.map == LOBBY {
            t!("servers.in_the_lobby", mode = self.mode)
        } else {
            t!("servers.on", mode = self.mode, what = self.map)
        }
    }
    pub fn full(&self) -> bool {
        self.max > 0 && self.players >= self.max
    }
}

/// Northstar's list in the game cuts names off after this many bytes, colors included.
const LIST_NAME_MOST: usize = 63;

/// A server's name the way the game says it, from its full one.
pub fn game_name(full: &str) -> String {
    let mut end = full.len().min(LIST_NAME_MOST);
    while !full.is_char_boundary(end) {
        end -= 1;
    }
    let cut = &full[..end];
    // A color at the very end that was cut off, too.
    let half = cut.rfind('^').filter(|at| end < full.len() && cut.len() - at < 9 && cut[at + 1..].chars().all(|c| c.is_ascii_hexdigit()));
    plain_name(&cut[..half.unwrap_or(cut.len())])
}

/// Server names carry color codes like ^FFA20000. Shows the text without them.
pub fn plain_name(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '^' && b.len() >= i + 9 && b[i + 1..i + 9].iter().all(|c| c.is_ascii_hexdigit()) {
            i += 9;
        } else {
            out.push(if b[i].is_control() { ' ' } else { b[i] });
            i += 1;
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn fetch_servers() -> Result<Vec<Server>, String> {
    parse_servers(&http_get_timeout(SERVERS_URL, "application/json", 15)?)
}

pub fn parse_servers(body: &[u8]) -> Result<Vec<Server>, String> {
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| t!("servers.the_northstar_server_list_sent"))?;
    let list = json.as_array().ok_or(t!("servers.the_northstar_server_list_sent"))?;
    let mut out: Vec<Server> = list
        .iter()
        .filter_map(|s| {
            let t = |k: &str| s[k].as_str().unwrap_or("").to_string();
            let needs = s["modInfo"]["Mods"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
            let mut needs: Vec<(String, String)> = needs
                .iter()
                .filter(|m| m["RequiredOnClient"].as_bool().unwrap_or(false))
                .filter_map(|m| Some((m["Name"].as_str()?.to_string(), m["Version"].as_str()?.to_string())))
                .filter(|(n, _)| !is_core(n))
                .collect();
            needs.dedup();
            let full_name = t("name");
            let name = plain_name(&full_name);
            Some(Server {
                id: Some(t("id")).filter(|i| !i.is_empty())?,
                name: if name.is_empty() { t!("servers.unnamed_server").into() } else { name },
                full_name,
                description: plain_name(&t("description")),
                players: s["playerCount"].as_u64().unwrap_or(0) as u32,
                max: s["maxPlayers"].as_u64().unwrap_or(0) as u32,
                map: map_title(&t("map")),
                mode: mode_title(&t("playlist")),
                region: t("region"),
                password: s["hasPassword"].as_bool().unwrap_or(false),
                needs,
            })
        })
        .collect();
    out.sort_by(|a, b| b.players.cmp(&a.players).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

const LOBBY: &str = "Lobby";

/// The names the game shows for its maps; custom ones are tidied up from their file name.
pub fn map_title(map: &str) -> String {
    let known = match map {
        "mp_lobby" => LOBBY,
        "mp_angel_city" => t!("servers.angel_city"),
        "mp_black_water_canal" => t!("servers.black_water_canal"),
        "mp_coliseum" => t!("servers.coliseum"),
        "mp_coliseum_column" => t!("servers.pillars"),
        "mp_colony02" => t!("servers.colony"),
        "mp_complex3" => t!("servers.complex"),
        "mp_crashsite3" => t!("servers.crash_site"),
        "mp_drydock" => t!("servers.drydock"),
        "mp_eden" => t!("servers.eden"),
        "mp_forwardbase_kodai" => t!("servers.forwardbase_kodai"),
        "mp_glitch" => t!("servers.glitch"),
        "mp_grave" => t!("servers.boomtown"),
        "mp_homestead" => t!("servers.homestead"),
        "mp_lf_deck" => t!("servers.deck"),
        "mp_lf_meadow" => t!("servers.meadow"),
        "mp_lf_stacks" => t!("servers.stacks"),
        "mp_lf_township" => t!("servers.township"),
        "mp_lf_traffic" => t!("servers.traffic"),
        "mp_lf_uma" => "UMA",
        "mp_relic02" => t!("servers.relic"),
        "mp_rise" => t!("servers.rise"),
        "mp_thaw" => t!("servers.exoplanet"),
        "mp_wargames" => t!("servers.war_games"),
        "sp_training" => t!("servers.the_pilots_gauntlet"),
        "" => t!("servers.unknown_map"),
        _ => return tidy(map.trim_start_matches("mp_").trim_start_matches("sp_").trim_start_matches("lf_").trim_start_matches("tf1_")),
    };
    known.into()
}

pub fn mode_title(mode: &str) -> String {
    let known = match mode.to_ascii_lowercase().as_str() {
        "aitdm" => t!("servers.attrition"),
        "tdm" => t!("servers.skirmish"),
        "ps" => t!("servers.pilots_vs_pilots"),
        "at" => t!("servers.bounty_hunt"),
        "cp" => t!("servers.amped_hardpoint"),
        "ctf" => t!("servers.capture_the_flag"),
        "ctf_comp" => t!("servers.competitive_ctf"),
        "lts" => t!("servers.last_titan_standing"),
        "ffa" => t!("servers.free_for_all"),
        "mfd" => t!("servers.marked_for_death"),
        "ttdm" => t!("servers.titan_brawl"),
        "coliseum" => t!("servers.coliseum"),
        "lf" | "speedball" => t!("servers.live_fire"),
        "turbo_ttdm" => t!("servers.turbo_titan_brawl"),
        "turbo_lts" => t!("servers.turbo_last_titan_standing"),
        "alts" => t!("servers.aegis_last_titan_standing"),
        "attdm" => t!("servers.aegis_titan_brawl"),
        "fd_easy" => t!("servers.frontier_defense_easy"),
        "fd_normal" | "fd" => t!("servers.frontier_defense_regular"),
        "fd_hard" => t!("servers.frontier_defense_hard"),
        "fd_master" => t!("servers.frontier_defense_master"),
        "fd_insane" => t!("servers.frontier_defense_insane"),
        "private_match" => t!("servers.private_match"),
        "gg" => t!("servers.gun_game"),
        "tt" => t!("servers.titan_tag"),
        "chamber" => t!("servers.one_in_the_chamber"),
        "hidden" => t!("servers.the_hidden"),
        "sns" => t!("servers.sticks_and_stones"),
        "inf" => t!("servers.infection"),
        "tffa" => t!("servers.titan_free_for_all"),
        "hs" => t!("servers.hide_and_seek"),
        "fw" => t!("servers.frontier_war"),
        "kr" => t!("servers.amped_killrace"),
        "fastball" => t!("servers.fastball"),
        "sbox" => t!("servers.sandbox"),
        "pk" => t!("servers.parkour"),
        "solo" => t!("servers.campaign"),
        "" => t!("servers.unknown_mode"),
        _ => return tidy(mode),
    };
    known.into()
}

fn tidy(s: &str) -> String {
    s.split(['_', ' ']).filter(|w| !w.is_empty()).map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    }).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- getting in sync with a server

#[derive(Clone, Debug)]
pub enum Have {
    /// Installed and on.
    Ready,
    /// The right version is installed but switched off (or another version is on instead).
    SwitchOn,
    /// On Thunderstore.
    Get(Pick),
    /// Not found anywhere the manager looks.
    Unknown,
}

/// What it takes to join a server.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// (mod, version, state), in the server's order.
    pub mods: Vec<(String, String, Option<Have>)>,
    /// Mods that change the game for everyone and that this server doesn't run: they have to be
    /// off to join, the same as when joining from Northstar's own server browser.
    pub switch_off: Vec<String>,
}

impl Plan {
    pub fn new(server: &Server, installed: &[Entry], catalog: Option<&Catalog>) -> Plan {
        let all = || installed.iter().flat_map(|e| &e.mods);
        let mods = server
            .needs
            .iter()
            .map(|(name, version)| {
                let same: Vec<_> = all().filter(|m| &m.info.name == name).collect();
                let right = same.iter().find(|m| &m.info.version == version);
                let have = match right {
                    // Two versions on at once turn each other off, so that needs fixing too.
                    Some(r) if r.enabled && same.iter().filter(|m| m.enabled).count() == 1 => Some(Have::Ready),
                    Some(_) => Some(Have::SwitchOn),
                    None => catalog.map(|c| c.find_mod(name, version).map(Have::Get).unwrap_or(Have::Unknown)),
                };
                (name.clone(), version.clone(), have)
            })
            .collect();
        let mut switch_off: Vec<String> = all()
            .filter(|m| m.enabled && m.info.required_on_client && !is_core(&m.info.name))
            .filter(|m| !server.needs.iter().any(|(n, _)| n == &m.info.name))
            .map(|m| m.info.name.clone())
            .collect();
        switch_off.dedup();
        Plan { mods, switch_off }
    }

    pub fn picks(&self) -> Vec<Pick> {
        let mut out: Vec<Pick> = Vec::new();
        for (_, _, have) in &self.mods {
            if let Some(Have::Get(p)) = have {
                if !out.iter().any(|o| o.id == p.id) {
                    out.push(p.clone());
                }
            }
        }
        out
    }
    pub fn unknown(&self) -> usize {
        self.mods.iter().filter(|(_, _, h)| matches!(h, Some(Have::Unknown))).count()
    }
    /// Still waiting for Thunderstore's list.
    pub fn checking(&self) -> bool {
        self.mods.iter().any(|(_, _, h)| h.is_none())
    }
    pub fn changes(&self) -> bool {
        !self.switch_off.is_empty() || self.mods.iter().any(|(_, _, h)| !matches!(h, Some(Have::Ready)))
    }
}

/// (mod, version, on) for everything installed.
pub type States = Vec<(String, String, bool)>;

pub fn states_of(installed: &[Entry]) -> States {
    installed.iter().flat_map(|e| &e.mods).map(|m| (m.info.name.clone(), m.info.version.clone(), m.enabled)).collect()
}

/// Turns on exactly the versions the server runs, and turns off what it doesn't allow. Run after
/// the missing mods are installed. `before` is how things were before that: whatever joining
/// changes is remembered, and the next normal Play puts it back (mods a server needs would
/// otherwise stay on in your own private matches, and friends without them couldn't join).
pub fn match_server(r2: &Path, server: &Server, installed: &[Entry], before: &States) -> Result<(), String> {
    let mut list = EnabledMods::load(r2)?;
    let mut undo = States::new();
    for m in installed.iter().flat_map(|e| &e.mods).filter(|m| !is_core(&m.info.name)) {
        let (name, version) = (&m.info.name, &m.info.version);
        let on = match server.needs.iter().find(|(n, _)| n == name) {
            Some((_, v)) => v == version,
            None => m.enabled && !m.info.required_on_client,
        };
        // A mod that wasn't there before goes back to off.
        let was = before.iter().find(|(n, v, _)| n == name && v == version).map(|b| b.2).unwrap_or(false);
        if on != was {
            undo.push((name.clone(), version.clone(), was));
        }
        list.set(name, version, on);
    }
    list.save()?;
    let file = r2.join(UNDO_FILE);
    if undo.is_empty() {
        let _ = fs::remove_file(file);
        Ok(())
    } else {
        fs::write(&file, serde_json::to_string(&undo).unwrap_or_default()).map_err(|e| crate::core::denied(&file, e))
    }
}

/// Undoes a join that didn't happen: every mod as it was `before`, and new ones off.
pub fn put_back(r2: &Path, installed: &[Entry], before: &States) -> Result<(), String> {
    let mut list = EnabledMods::load(r2)?;
    for m in installed.iter().flat_map(|e| &e.mods).filter(|m| !is_core(&m.info.name)) {
        let on = before.iter().find(|(n, v, _)| n == &m.info.name && v == &m.info.version).map(|b| b.2).unwrap_or(false);
        list.set(&m.info.name, &m.info.version, on);
    }
    let _ = fs::remove_file(r2.join(UNDO_FILE));
    list.save()
}

const UNDO_FILE: &str = "partyup-join-undo.json";

/// Puts mods back the way they were before the last join. `installed` tells which still exist.
pub fn restore_after_join(r2: &Path, installed: &[Entry]) -> Result<bool, String> {
    let file = r2.join(UNDO_FILE);
    let Some(undo) = fs::read(&file).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return Ok(false) };
    let mut list = EnabledMods::load(r2)?;
    let mut changed = false;
    for u in undo.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if let (Some(name), Some(version), Some(on)) = (u[0].as_str(), u[1].as_str(), u[2].as_bool()) {
            if installed.iter().flat_map(|e| &e.mods).any(|m| m.info.name == name && m.info.version == version) {
                list.set(name, version, on);
                changed = true;
            }
        }
    }
    if changed {
        list.save()?;
    }
    let _ = fs::remove_file(file);
    Ok(changed)
}

/// You switched this mod yourself since joining: keep that, not what was there before.
pub fn forget_undo(r2: &Path, entry: &Entry) {
    let file = r2.join(UNDO_FILE);
    let Some(serde_json::Value::Array(undo)) = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()) else { return };
    let left: Vec<_> = undo.into_iter().filter(|u| !entry.mods.iter().any(|m| u[0] == m.info.name.as_str() && u[1] == m.info.version.as_str())).collect();
    let _ = if left.is_empty() { fs::remove_file(&file) } else { fs::write(&file, serde_json::Value::Array(left).to_string()) };
}

// ---------------------------------------------------------------- joining

/// PartyUp 1.7 and newer joins servers for the manager by itself (see link.rs). For an older one,
/// or none, this small script mod does it: Northstar has no launch option for joining, so the
/// manager leaves the request in the mod's save folder and the script reads it once at the main
/// menu. It's only installed for a launch that joins something, and removed after.
pub const JOIN_MOD_DIR: &str = "ZeroFoxtrotAlpha.ManagerJoin";
const JOIN_MOD_JSON: &str = include_str!("../join-mod/mod.json");
const JOIN_MOD_SCRIPT: &str = include_str!("../join-mod/manager_join.nut");

pub fn prepare_join(r2: &Path, server: &Server, password: &str) -> Result<(), String> {
    let dir = r2.join("mods").join(JOIN_MOD_DIR);
    let scripts = dir.join("mod").join("scripts").join("vscripts").join("ui");
    let saves = r2.join("save_data").join(JOIN_MOD_DIR);
    for d in [&scripts, &saves] {
        fs::create_dir_all(d).map_err(|e| crate::core::denied(d, e))?;
    }
    let write = |p: std::path::PathBuf, text: &str| fs::write(&p, text).map_err(|e| crate::core::denied(&p, e));
    write(dir.join("mod.json"), JOIN_MOD_JSON)?;
    write(scripts.join("manager_join.nut"), JOIN_MOD_SCRIPT)?;
    let request = serde_json::json!({ "id": server.id, "name": server.name, "password": password });
    write(saves.join("join.json"), &request.to_string())?;
    // In case it was switched off in the game's mod list.
    if r2.join("enabledmods.json").is_file() {
        let info = crate::modman::parse_mod_json(JOIN_MOD_JSON.as_bytes());
        let mut states = EnabledMods::load(r2)?;
        states.set(&info.name, &info.version, true);
        states.save()?;
    }
    Ok(())
}

/// Takes back a request the game hasn't picked up, so a later start by hand doesn't join anything.
pub fn expire_join(r2: &Path) {
    crate::link::take_away(&r2.join("save_data").join(JOIN_MOD_DIR).join("join.json"));
}

pub fn join_script_left(r2: &Path) -> bool {
    r2.join("mods").join(JOIN_MOD_DIR).is_dir()
}

/// Takes the join script and any unused request out again.
pub fn clear_join(r2: &Path) {
    crate::link::take_back_all(r2);
    let _ = fs::remove_dir_all(r2.join("mods").join(JOIN_MOD_DIR));
    let _ = fs::remove_dir_all(r2.join("save_data").join(JOIN_MOD_DIR));
    if r2.join("enabledmods.json").is_file() {
        if let Ok(mut states) = EnabledMods::load(r2) {
            states.forget(&crate::modman::parse_mod_json(JOIN_MOD_JSON.as_bytes()).name);
            let _ = states.save();
        }
    }
}
