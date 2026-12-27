//! Puts back a script or page of PartyUp's own that's missing or was cut off, by a full disk, a
//! crash or a virus scanner. Northstar loads plugins before mods, so it's fixed before anything
//! reads it. Without this, one missing script keeps every menu in the game from loading.
//!
//! A file somebody changed on purpose isn't damaged, and stays the way it is. Neither is a mod of ours
//! whose whole folder is gone: Frontier Defense can be left out.

use crate::log;
use std::fs;
use std::path::Path;

static FILES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/files.bin"));
const MOD: &str = "ZeroFoxtrotAlpha.PartyUp/";
const ABOUT: &str = "ZeroFoxtrotAlpha.PartyUp/mod.json";

/// Splits "length, name, length, contents, ..." up.
fn unpack(mut all: &[u8]) -> Vec<(&str, &[u8])> {
    let mut out = Vec::new();
    let mut part = || {
        let (len, rest) = all.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        all = rest;
        Some(part)
    };
    while let (Some(name), Some(data)) = (part(), part()) {
        out.push((std::str::from_utf8(name).unwrap_or_default(), data));
    }
    out
}

/// Missing, cut off, or full of the zeros a power cut leaves behind.
fn damaged(now: Option<&[u8]>, ours: &[u8]) -> bool {
    match now {
        None => true,
        Some(now) => (now.len() < ours.len() && ours.starts_with(now)) || (now.contains(&0) && !ours.contains(&0)),
    }
}

/// How many files were put back in this mods folder.
pub fn repair(mods: &Path) -> usize {
    if !mods.join(MOD).is_dir() {
        return 0;
    }
    let Ok(all) = miniz_oxide::inflate::decompress_to_vec(FILES) else { return 0 };
    let files = unpack(&all);
    // Files of another version, put in by hand: this copy doesn't know them.
    let version = |data: &[u8]| serde_json::from_slice::<serde_json::Value>(data).ok().and_then(|v| Some(v["Version"].as_str()?.to_string()));
    let ours = files.iter().find(|(name, _)| *name == ABOUT).and_then(|(_, data)| version(data));
    let there = fs::read(mods.join(ABOUT)).ok().and_then(|data| version(&data));
    if there.is_some() && there != ours {
        return 0;
    }
    let kept = |name: &str| name.split('/').next().is_some_and(|folder| mods.join(folder).is_dir());
    let mut fixed = 0;
    for (name, data) in files.into_iter().filter(|(name, _)| kept(name)) {
        let path = mods.join(name);
        if !damaged(fs::read(&path).ok().as_deref(), data) {
            continue;
        }
        let tmp = path.with_extension("partyup-tmp");
        let put = path.parent().map(fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| fs::write(&tmp, data)).and_then(|_| fs::rename(&tmp, &path));
        match put {
            Ok(()) => {
                fixed += 1;
                log::warn!("{name} was damaged and has been put back");
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                log::error!("{name} is damaged and can't be put back: {e}");
            }
        }
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_back_what_is_damaged_and_nothing_else() {
        let mods = std::env::temp_dir().join(format!("partyup-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&mods);
        assert_eq!(repair(&mods), 0);
        fs::create_dir_all(mods.join(MOD)).unwrap();

        // Empty: everything comes back, exactly as it is in the package.
        let whole = Path::new("../package/mods");
        let all = repair(&mods);
        assert!(all > 20, "{all}");
        assert_eq!(repair(&mods), 0);
        let script = "ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/partyup_voice.nut";
        let original = fs::read(whole.join(script)).unwrap();
        assert_eq!(fs::read(mods.join(script)).unwrap(), original);

        for broken in [&original[..original.len() / 2], b"", &vec![0; original.len()]] {
            fs::write(mods.join(script), broken).unwrap();
            assert_eq!(repair(&mods), 1);
            assert_eq!(fs::read(mods.join(script)).unwrap(), original);
        }
        // Frontier Defense was left out. When it's there, it's looked after too.
        let other = mods.join("ZeroFoxtrotAlpha.PartyUp.FrontierDefense");
        assert!(!other.exists());
        fs::create_dir_all(&other).unwrap();
        assert!(repair(&mods) > 5 && other.join("mod.json").is_file());
        assert_eq!(repair(&mods), 0);
        // Changed on purpose.
        fs::write(mods.join(script), b"// mine").unwrap();
        assert_eq!(repair(&mods), 0);
        // Another version's files.
        fs::write(mods.join(ABOUT), br#"{"Name":"PartyUp","Version":"0.0.1"}"#).unwrap();
        fs::remove_file(mods.join(script)).unwrap();
        assert_eq!(repair(&mods), 0);
        fs::remove_dir_all(&mods).unwrap();
    }
}
