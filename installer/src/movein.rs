//! Moving in from r2modman or the Thunderstore Mod Manager: copies a profile's mods into the game's
//! own folder, and makes a mod profile with the ones that were on. Their files are only read.
//!
//! Their profile holds the mod folders of every package in one "mods" folder. mods.yml next to it
//! says which packages those are, and a package that's off is only in their cache. With both, each
//! one arrives as the package it was, so it gets updates here too.

use crate::core::{backup_dir, denied, installed_packages, is_ours, installed_version, version_cmp, AUTHOR, BACKUP, MOD_NAME, STAGING};
use crate::http::{size_text, cancelled};
use crate::modman::{installed, is_core, parse_mod_json, EnabledMods, Entry, ModFolder, PackageId, Place};
use crate::profiles::{self, Mods};
use crate::swap::{self, Swap};
use crate::{servers, sys};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Moved {
    /// The profile that was made for them.
    pub profile: String,
    pub mods: usize,
    /// A newer PartyUp came along.
    pub partyup: Option<String>,
}

/// One folder that's coming.
struct Coming {
    from: Vec<(PathBuf, String)>,
    /// Where it goes in the R2Northstar folder.
    to: String,
}

/// A package in their list.
#[derive(Debug, PartialEq)]
struct Listed {
    id: PackageId,
    on: bool,
}

/// mods.yml, as far as it's needed: a list with "name", "enabled" and three version numbers each.
fn read_list(text: &str) -> Vec<Listed> {
    let mut out = Vec::new();
    let mut now: Option<(String, [String; 3], bool)> = None;
    let mut finish = |now: &mut Option<(String, [String; 3], bool)>| {
        if let Some((name, v, on)) = now.take() {
            if let Some(id) = PackageId::parse(&format!("{name}-{}", v.join("."))) {
                out.push(Listed { id, on });
            }
        }
    };
    for line in text.lines() {
        if line.starts_with("- ") {
            finish(&mut now);
            now = Some((String::new(), Default::default(), true));
        }
        // Only the package's own lines, not the ones of what it needs.
        let deep = line.len() - line.trim_start_matches([' ', '-']).len();
        let Some((key, value)) = line.trim_start_matches([' ', '-']).split_once(':') else { continue };
        let value = value.trim().trim_matches(['"', '\'']);
        let Some((name, v, on)) = &mut now else { continue };
        match (deep, key) {
            (2, "name") => *name = value.into(),
            (2, "enabled") => *on = value != "false",
            (4, "major") => v[0] = value.into(),
            (4, "minor") => v[1] = value.into(),
            (4, "patch") => v[2] = value.into(),
            _ => {}
        }
    }
    finish(&mut now);
    out
}

fn folders(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(p).map(|e| e.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Their older versions switch a mod off by adding ".old" to its files.
fn is_put_away(dir: &Path) -> bool {
    dir.join("mod.json.old").is_file() && !dir.join("mod.json").exists()
}

fn read_mod(dir: &Path) -> Option<crate::modman::ModInfo> {
    let file = dir.join(if is_put_away(dir) { "mod.json.old" } else { "mod.json" });
    let mut info = parse_mod_json(&fs::read(file).ok()?);
    if info.name.is_empty() {
        info.name = name_of(dir);
    }
    Some(info)
}

struct Copier<'a> {
    done: u64,
    total: u64,
    say: &'a mut dyn FnMut(u64, u64) -> bool,
}

fn size(dir: &Path) -> u64 {
    fs::read_dir(dir).map(|e| e.flatten().map(|e| if e.file_type().is_ok_and(|t| t.is_dir()) { size(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum()).unwrap_or(0)
}

impl Copier<'_> {
    /// `back`: also takes the ".old" off its files' names.
    fn folder(&mut self, from: &Path, to: &Path, back: bool) -> Result<(), String> {
        let back = back || is_put_away(from);
        fs::create_dir_all(to).map_err(|e| denied(to, e))?;
        for e in fs::read_dir(from).map_err(|e| t!("movein.cant_read", from = from.display(), e))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                self.folder(&e.path(), &to.join(name), back)?;
            } else {
                let name = if back { name.strip_suffix(".old").unwrap_or(&name) } else { &name };
                self.file(&e.path(), &to.join(name))?;
            }
        }
        Ok(())
    }
    fn file(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        if !(self.say)(self.done, self.total) {
            return Err(cancelled().into());
        }
        self.done += fs::copy(from, to).map_err(|e| denied(to, e))?;
        Ok(())
    }
}

/// How many mods a profile has, for the list to pick from.
pub fn count(place: &Place) -> usize {
    let here = installed(&place.r2).iter().filter(|e| !e.is_core() && !e.is_partyup()).count();
    let list = place.r2.parent().and_then(|p| fs::read_to_string(p.join("mods.yml")).ok()).map(|t| read_list(&t)).unwrap_or_default();
    // What's off is only in their cache, or put away in the profile.
    here + list.iter().filter(|l| !l.on).count() + folders(&place.r2.join("mods")).iter().filter(|d| is_put_away(d)).count()
}

/// Copies one of their profiles into `r2`, the game's own folder. `say(done, total)` answers false to stop.
pub fn move_in(place: &Place, r2: &Path, say: &mut dyn FnMut(u64, u64) -> bool) -> Result<Moved, String> {
    servers::restore_after_join(r2, &installed(r2))?;
    let profile = place.r2.parent().ok_or(t!("movein.that_profiles_folder_isnt_there"))?;
    let cache = profile.parent().and_then(Path::parent).map(|p| p.join("cache")).unwrap_or_default();
    let list = fs::read_to_string(profile.join("mods.yml")).map(|t| read_list(&t)).unwrap_or_default();
    let states = EnabledMods::load(&place.r2)?;
    let ours = installed(r2);

    let mut coming: Vec<Coming> = Vec::new();
    let mut new: Vec<Entry> = Vec::new();
    let mut mods = Mods::new();
    let mut partyup: Option<(String, Coming)> = None;
    let mut covered: Vec<String> = Vec::new();
    let note = |mods: &mut Mods, info: &crate::modman::ModInfo, on: bool| {
        mods.entry(info.name.clone()).or_default().insert(info.version.clone(), on);
    };
    let entry = |to: &str, package: Option<PackageId>, found: &[(crate::modman::ModInfo, String)]| Entry {
        title: String::new(),
        version: String::new(),
        description: String::new(),
        dir: r2.join(to),
        mods: found.iter().map(|(info, at)| ModFolder { info: info.clone(), dir: r2.join(to).join(at), enabled: false }).collect(),
        package,
        plugin: false,
        source: None,
    };

    // Packages they keep a copy of, whole.
    for l in &list {
        let whole = cache.join(l.id.key()).join(&l.id.version);
        let inside: Vec<PathBuf> = folders(&whole.join("mods")).into_iter().filter(|d| d.join("mod.json").is_file()).collect();
        if inside.is_empty() || inside.iter().any(|d| read_mod(d).is_some_and(|m| is_core(&m.name))) {
            continue;
        }
        let mut found = Vec::new();
        let mut from = Vec::new();
        let mut live = Vec::new();
        for dir in &inside {
            let name = name_of(dir);
            // The one in the profile may have settings of yours in it.
            let theirs = place.r2.join("mods").join(&name);
            let info = read_mod(if theirs.join("mod.json").is_file() { &theirs } else { dir });
            let Some(info) = info else { continue };
            if theirs.join("mod.json").is_file() {
                from.push((theirs.clone(), format!("mods/{name}")));
                live.push(name.clone());
            }
            let on = l.on && theirs.join("mod.json").is_file() && states.is_on(&info.name, &info.version);
            covered.push(name.clone());
            found.push((info, on, name));
        }
        // Everything but the mods that come from the profile.
        for part in folders(&whole) {
            if !name_of(&part).eq_ignore_ascii_case("mods") {
                from.push((part.clone(), name_of(&part)));
            }
        }
        for dir in inside.iter().filter(|d| !live.contains(&name_of(d))) {
            from.push((dir.clone(), format!("mods/{}", name_of(dir))));
        }
        for file in fs::read_dir(&whole).into_iter().flatten().flatten().filter(|e| e.path().is_file()) {
            from.push((file.path(), name_of(&file.path())));
        }
        let to = format!("packages/{}", l.id.full());
        if found.iter().any(|(i, ..)| i.name == MOD_NAME) {
            if l.on && partyup.as_ref().is_none_or(|(v, _)| version_cmp(&l.id.version, v).is_gt()) {
                partyup = Some((l.id.version.clone(), Coming { from, to: format!("packages/{AUTHOR}-{MOD_NAME}-{}", l.id.version) }));
            }
            continue;
        }
        for (info, on, _) in &found {
            note(&mut mods, info, *on);
        }
        if !ours.iter().any(|e| e.package.as_ref() == Some(&l.id)) && !coming.iter().any(|c| c.to == to) {
            new.push(entry(&to, Some(l.id.clone()), &found.iter().map(|(i, _, n)| (i.clone(), format!("mods/{n}"))).collect::<Vec<_>>()));
            coming.push(Coming { from, to });
        }
    }

    // Everything else in the profile, folder by folder.
    let theirs = installed(&place.r2);
    for e in theirs.iter().filter(|e| e.package.is_some() && !e.is_core()) {
        let Some(id) = &e.package else { continue };
        let to = format!("packages/{}", id.full());
        if e.is_partyup() {
            if partyup.as_ref().is_none_or(|(v, _)| version_cmp(&e.version, v).is_gt()) {
                partyup = Some((e.version.clone(), Coming { from: vec![(e.dir.clone(), String::new())], to }));
            }
            continue;
        }
        for m in &e.mods {
            note(&mut mods, &m.info, m.enabled);
        }
        if !ours.iter().any(|o| o.package.as_ref() == Some(id)) && !coming.iter().any(|c| c.to == to) {
            new.push(entry(&to, Some(id.clone()), &e.mods.iter().map(|m| (m.info.clone(), format!("mods/{}", name_of(&m.dir)))).collect::<Vec<_>>()));
            coming.push(Coming { from: vec![(e.dir.clone(), String::new())], to });
        }
    }
    for dir in folders(&place.r2.join("mods")) {
        let name = name_of(&dir);
        let Some(info) = read_mod(&dir).filter(|i| !is_core(&i.name) && !is_ours(&i.name)) else { continue };
        if covered.contains(&name) || name == servers::JOIN_MOD_DIR {
            continue;
        }
        note(&mut mods, &info, !is_put_away(&dir) && states.is_on(&info.name, &info.version));
        if ours.iter().flat_map(|e| &e.mods).any(|m| m.info.name == info.name && m.info.version == info.version) {
            continue;
        }
        let taken = |to: &str| r2.join(to).exists() || coming.iter().any(|c| c.to == to);
        let to = std::iter::once(format!("mods/{name}")).chain((1..).map(|n| if n == 1 { format!("mods/{name}-{}", info.version) } else { format!("mods/{name}-{}-{n}", info.version) })).find(|t| !taken(t)).unwrap_or_default();
        new.push(entry(&to, None, &[(info, String::new())]));
        coming.push(Coming { from: vec![(dir, String::new())], to });
    }

    // Only a PartyUp that's newer than yours comes along.
    let newer = partyup.filter(|(v, _)| installed_version(r2).is_none_or(|h| version_cmp(v, &h).is_gt()));
    let count = mods.len();
    if count == 0 && newer.is_none() {
        return Err(t!("movein.there_are_no_mods_in", place = place.label()));
    }
    let settings: Vec<Coming> = folders(&place.r2.join("save_data")).into_iter().filter(|d| !r2.join("save_data").join(name_of(d)).exists()).map(|d| Coming { to: format!("save_data/{}", name_of(&d)), from: vec![(d, String::new())] }).collect();

    let every = || coming.iter().chain(&settings).chain(newer.iter().map(|n| &n.1));
    let total: u64 = every().flat_map(|c| &c.from).map(|(p, _)| if p.is_dir() { size(p) } else { p.metadata().map(|m| m.len()).unwrap_or(0) }).sum();
    if let Some(free) = sys::free_space(r2).filter(|free| *free < total + (64 << 20)) {
        return Err(t!("movein.these_mods_take_and_there", total = size_text(total), free = size_text(free)));
    }
    let mut swap = Swap::new(r2, STAGING)?;
    let mut copier = Copier { done: 0, total, say };
    for (i, c) in every().enumerate() {
        let fresh = swap.fresh(&format!("moving-{i}"));
        fs::create_dir_all(&fresh).map_err(|e| denied(&fresh, e))?;
        for (from, at) in &c.from {
            let to = if at.is_empty() { fresh.clone() } else { fresh.join(at) };
            if from.is_dir() {
                copier.folder(from, &to, false)?;
            } else {
                copier.file(from, &to)?;
            }
        }
    }
    let targets: Vec<String> = every().map(|c| c.to.clone()).collect();
    if newer.is_some() {
        // Yours becomes the backup, like with any other update.
        let mine = installed_packages(&r2.join("packages"));
        if !mine.is_empty() && backup_dir(r2).exists() {
            swap.remove(BACKUP);
        }
        for p in mine {
            swap.rename(&format!("packages/{}", name_of(&p)), &format!("{BACKUP}/{}", name_of(&p)));
        }
    }
    for (i, to) in targets.iter().enumerate() {
        swap.rename(&format!("{STAGING}/new/moving-{i}"), to);
    }
    let mut now = EnabledMods::load(r2)?;
    let all: Vec<Entry> = ours.iter().chain(&new).cloned().collect();
    let name = profiles::add_in(&mut swap, r2, &mut now, &place.name, mods, &all)?;
    if let Some((v, _)) = &newer {
        now.set(MOD_NAME, v, true);
    }
    now.save_in(&mut swap)?;
    swap.commit().map_err(swap::explain)?;
    Ok(Moved { profile: name, mods: count, partyup: newer.map(|n| n.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn their_list() {
        let text = "- manifestVersion: 1\n  name: northstar-Northstar\n  versionNumber:\n    major: 1\n    minor: 31\n    patch: 16\n  enabled: true\n- manifestVersion: 1\n  name: Me-Quiet_Titans\n  authorName: Me\n  dependencies:\n    - northstar-Northstar-1.31.0\n  dependencyString: x\n  versionNumber:\n    major: 0\n    minor: 3\n    patch: 1\n  enabled: false\n  icon: \"C:\\\\x: y\"\n";
        let l = read_list(text);
        assert_eq!(l.len(), 2);
        assert_eq!((l[1].id.full().as_str(), l[1].on), ("Me-Quiet_Titans-0.3.1", false));
        assert!(l[0].on);
        assert_eq!(read_list("not a list"), []);
    }
}
