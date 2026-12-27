//! Mod profiles: named lists of which mods are on, in R2Northstar/partyup-profiles.json. Every
//! profile shares the same installed mods.
//!
//! The mods of the profile you're on are simply the ones Northstar has on, so switching a mod in the
//! game or on the Mods page changes that profile. Its list is written down when you go to another one.
//! Northstar's own mods and PartyUp aren't part of it: they stay the way they are. No UI here.

use crate::core::{denied, is_ours, version_cmp, STAGING};
use crate::modman::{is_core, relaxed_json, EnabledMods, Entry, ModFolder};
use crate::servers::{restore_after_join, JOIN_MOD_DIR};
use crate::swap::Swap;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const FILE: &str = "partyup-profiles.json";
/// What the mods you have are called until you make a second profile. The file isn't there before that.
pub const FIRST: &str = "Default";
pub const LONGEST: usize = 30;

/// Mod, version, on.
pub type Mods = BTreeMap<String, BTreeMap<String, bool>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub mods: Mods,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profiles {
    pub now: String,
    /// Picked while the game was open. It counts from the next start.
    pub next: Option<String>,
    /// In the order they were made.
    pub list: Vec<Profile>,
}

impl Default for Profiles {
    fn default() -> Profiles {
        Profiles { now: FIRST.into(), next: None, list: vec![Profile { name: FIRST.into(), mods: Mods::new() }] }
    }
}

impl Profiles {
    /// A damaged file counts as none: which mods are on is in Northstar's own list.
    pub fn load(r2: &Path) -> Profiles {
        fs::read(r2.join(FILE)).ok().and_then(|b| relaxed_json(&String::from_utf8_lossy(&b))).and_then(|v| Profiles::read(&v)).unwrap_or_default()
    }

    fn read(v: &Value) -> Option<Profiles> {
        let mut list: Vec<Profile> = Vec::new();
        for p in v["profiles"].as_array()? {
            let Some(name) = p["name"].as_str().filter(|n| !n.trim().is_empty()) else { continue };
            if list.iter().any(|o| same(&o.name, name)) {
                continue;
            }
            let versions = |v: &Value| v.as_object().map(|m| m.iter().filter_map(|(k, b)| Some((k.clone(), b.as_bool()?))).collect()).unwrap_or_default();
            let mods = p["mods"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), versions(v))).collect()).unwrap_or_default();
            list.push(Profile { name: name.into(), mods });
        }
        let known = |v: &Value| v.as_str().and_then(|n| list.iter().find(|p| p.name == n)).map(|p| p.name.clone());
        let (now, next) = (known(&v["now"]), known(&v["next"]));
        let now = now.or_else(|| list.first().map(|p| p.name.clone()))?;
        Some(Profiles { next: next.filter(|n| *n != now), now, list })
    }

    fn text(&self) -> String {
        let list: Vec<Value> = self.list.iter().map(|p| json!({ "name": p.name, "mods": p.mods })).collect();
        serde_json::to_string_pretty(&json!({ "now": self.now, "next": self.next, "profiles": list })).unwrap_or_default()
    }

    pub fn save(&self, r2: &Path) -> Result<(), String> {
        let (file, tmp) = (r2.join(FILE), r2.join("partyup-profiles.json.tmp"));
        fs::write(&tmp, self.text()).map_err(|e| denied(&file, e))?;
        fs::rename(&tmp, &file).map_err(|e| denied(&file, e))
    }

    pub fn save_in(&self, swap: &mut Swap) -> Result<(), String> {
        let fresh = swap.fresh(FILE);
        fs::write(&fresh, self.text()).map_err(|e| denied(&fresh, e))?;
        swap.put(FILE, FILE);
        Ok(())
    }

    /// The one that counts the next time the game starts.
    pub fn picked(&self) -> &str {
        self.next.as_deref().unwrap_or(&self.now)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|p| p.name.as_str())
    }

    /// What's wrong with a name for a new profile, or for `old` renamed.
    pub fn refuses(&self, name: &str, old: Option<&str>) -> Option<&'static str> {
        let name = name.trim();
        if name.is_empty() {
            Some(t!("profiles.give_it_a_name"))
        } else if name.chars().count() > LONGEST {
            Some(t!("profiles.that_name_is_too_long"))
        } else if self.names().any(|n| same(n, name) && old != Some(n)) {
            Some(t!("profiles.theres_a_profile_with_that"))
        } else {
            None
        }
    }

    /// A name like this one that isn't taken.
    pub fn free_name(&self, name: &str) -> String {
        let name: String = name.trim().chars().take(LONGEST - 4).collect();
        std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}"))).find(|n| self.refuses(n, None).is_none()).unwrap_or(name)
    }

    fn at(&mut self, name: &str) -> Option<&mut Profile> {
        self.list.iter_mut().find(|p| p.name == name)
    }

    /// Writes down what's on now, for the profile you're on.
    fn keep(&mut self, installed: &[Entry]) {
        let now = self.now.clone();
        if let Some(p) = self.at(&now) {
            // What isn't installed any more stays in the list, for when it comes back.
            for m in ours(installed) {
                p.mods.entry(m.info.name.clone()).or_default().insert(m.info.version.clone(), m.enabled);
            }
        }
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        let new = new.trim();
        for n in [Some(&mut self.now), self.next.as_mut()].into_iter().flatten().filter(|n| *n == old) {
            *n = new.into();
        }
        if let Some(p) = self.at(old) {
            p.name = new.into();
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The mods a profile is about.
fn ours(installed: &[Entry]) -> impl Iterator<Item = &ModFolder> {
    installed.iter().filter(|e| e.dir.file_name().map_or(true, |n| n != JOIN_MOD_DIR)).flat_map(|e| &e.mods).filter(|m| !is_core(&m.info.name) && !is_ours(&m.info.name))
}

/// Whether a profile has this copy of a mod on. A copy it doesn't know, because the mod was updated or
/// came later, takes after the ones it does know, and then only the newest copy goes on.
fn wants(mods: &Mods, m: &ModFolder, installed: &[Entry]) -> bool {
    let Some(known) = mods.get(&m.info.name) else { return false };
    let copies: Vec<&ModFolder> = ours(installed).filter(|o| o.info.name == m.info.name).collect();
    if copies.iter().any(|c| known.get(&c.info.version) == Some(&true)) {
        return known.get(&m.info.version) == Some(&true);
    }
    // The version that was on is gone.
    let gone = known.iter().any(|(v, on)| *on && !copies.iter().any(|c| &c.info.version == v));
    gone && copies.iter().max_by(|a, b| version_cmp(&a.info.version, &b.info.version)).is_some_and(|c| c.dir == m.dir)
}

/// Turns on what a profile has on, and the rest off, as part of a swap.
fn apply(states: &mut EnabledMods, mods: &Mods, installed: &[Entry]) {
    for m in ours(installed) {
        states.set(&m.info.name, &m.info.version, wants(mods, m, installed));
    }
}

/// Goes to another profile. Everything changes at once, or nothing does.
pub fn switch(r2: &Path, to: &str) -> Result<(), String> {
    // What a server needed isn't part of the profile you're on.
    restore_after_join(r2, &crate::modman::installed(r2))?;
    let mut all = Profiles::load(r2);
    all.next = None;
    if all.now != to {
        change(r2, &mut all, to)
    } else {
        all.save(r2)
    }
}

fn change(r2: &Path, all: &mut Profiles, to: &str) -> Result<(), String> {
    let installed = crate::modman::installed(r2);
    all.keep(&installed);
    let mods = all.at(to).map(|p| p.mods.clone()).ok_or_else(|| t!("profiles.theres_no_profile_named_any", to))?;
    all.now = to.into();
    let mut states = EnabledMods::load(r2)?;
    apply(&mut states, &mods, &installed);
    let mut swap = Swap::new(r2, STAGING)?;
    states.save_in(&mut swap)?;
    all.save_in(&mut swap)?;
    swap.commit().map_err(crate::swap::explain)
}

/// Remembers a profile for the next start, because the game is open.
pub fn later(r2: &Path, to: &str) -> Result<(), String> {
    let mut all = Profiles::load(r2);
    all.next = Some(to.to_string()).filter(|n| *n != all.now);
    all.save(r2)
}

/// Goes to the profile that was picked while the game was open. Its name, if there was one.
pub fn catch_up(r2: &Path) -> Result<Option<String>, String> {
    let Some(next) = Profiles::load(r2).next else { return Ok(None) };
    switch(r2, &next).map(|_| Some(next))
}

/// Makes a profile and goes to it: with the mods that are on now, or with all of them off.
pub fn make(r2: &Path, name: &str, copy: bool) -> Result<(), String> {
    restore_after_join(r2, &crate::modman::installed(r2))?;
    let mut all = Profiles::load(r2);
    all.next = None;
    all.keep(&crate::modman::installed(r2));
    let now = all.now.clone();
    let mods = if copy { all.at(&now).map(|p| p.mods.clone()).unwrap_or_default() } else { Mods::new() };
    let name = name.trim();
    all.list.push(Profile { name: name.into(), mods });
    change(r2, &mut all, name)
}

/// The mods stay installed. Deleting the one you're on goes to the first of the others.
pub fn delete(r2: &Path, name: &str) -> Result<(), String> {
    let mut all = Profiles::load(r2);
    let Some(other) = all.names().find(|n| *n != name).map(str::to_string) else { return Err(t!("profiles.the_last_profile_cant_be").into()) };
    if all.now == name {
        switch(r2, &other)?;
        all = Profiles::load(r2);
    }
    all.next = all.next.filter(|n| n != name);
    all.list.retain(|p| p.name != name);
    all.save(r2)
}

/// Adds a profile that was moved in, and goes to it, as part of the swap that brings its mods.
/// `installed` has those too. Returns the name it got.
pub fn add_in(swap: &mut Swap, r2: &Path, states: &mut EnabledMods, name: &str, mods: Mods, installed: &[Entry]) -> Result<String, String> {
    let mut all = Profiles::load(r2);
    all.next = None;
    all.keep(&crate::modman::installed(r2));
    let name = all.free_name(name);
    apply(states, &mods, installed);
    all.list.push(Profile { name: name.clone(), mods });
    all.now = name.clone();
    all.save_in(swap)?;
    Ok(name)
}
