//! Tests for everything that changes files or decides what to install. They run on Linux too:
//! `cargo test`.

use crate::core::*;
use crate::link::{parse_state, Link, Step, Where};
use crate::modman::*;
use crate::servers::{self, match_server, parse_servers, plain_name, restore_after_join, states_of, Have, Plan};
use crate::thunderstore::{test_catalog, Catalog, Query, Sort};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A fresh R2Northstar folder, gone again at the end of the test. After a failed test it stays.
struct R2(PathBuf);

impl std::ops::Deref for R2 {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for R2 {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }
}

fn r2(name: &str) -> R2 {
    let dir = std::env::temp_dir().join(format!("partyup-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("R2Northstar/mods")).unwrap();
    fs::create_dir_all(dir.join("R2Northstar/packages")).unwrap();
    R2(dir.join("R2Northstar"))
}

fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn mod_json(name: &str, version: &str, required: bool) -> String {
    format!(r#"{{"Name":"{name}","Version":"{version}","RequiredOnClient":{required}}}"#)
}

fn package(name: &str, version: &str, required: bool) -> Vec<u8> {
    zip(&[("manifest.json", "{}"), ("mods/A/mod.json", &mod_json(name, version, required)), ("mods/A/mod/scripts/x.nut", "code")])
}

fn id(full: &str) -> PackageId {
    PackageId::parse(full).unwrap()
}

fn names(r2: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(r2.join("packages")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn enabled(r2: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(r2.join("enabledmods.json")).unwrap()).unwrap()
}

// ---------------------------------------------------------------- names and JSON

#[test]
fn package_names_follow_northstars_rule() {
    assert!(PackageId::parse("Avalar-TF1_Airbase-1.0.1").is_some());
    for bad in ["Avalar-TF1_Airbase", "Avalar-TF1_Airbase-1.0", "Avalar-TF1_Airbase-1.0.x", "../x-y-1.0.0", "a-b c-1.0.0", "a-b-1.0.0/..", "--1.0.0", "a-b-1.0.0-beta"] {
        assert!(PackageId::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn mod_json_with_comments_and_loose_commas() {
    let m = parse_mod_json(b"\xEF\xBB\xBF{\n // a comment with \"quotes\"\n \"Name\": \"Http://x, }\", /* more */ \"Version\": \"1.2.3\",\n \"RequiredOnClient\": true,\n \"Scripts\": [ {\"a\": 1,}, ],\n}");
    assert_eq!((m.name.as_str(), m.version.as_str(), m.required_on_client), ("Http://x, }", "1.2.3", true));
    // Broken beyond that: still picks out what matters.
    let m = parse_mod_json(b"{ \"Name\": \"Broken\" \"Version\" : \"2.0.0\" \"RequiredOnClient\" : true ");
    assert_eq!((m.name.as_str(), m.version.as_str(), m.required_on_client), ("Broken", "2.0.0", true));
}

#[test]
fn server_names_lose_their_color_codes() {
    assert_eq!(plain_name("^e0a0d000previous ikhadhonger | aegis"), "previous ikhadhonger | aegis");
    assert_eq!(plain_name("^008cff00Neko ^FFFFFFFF| Frontier Defense ^FFA50000[Regular]"), "Neko | Frontier Defense [Regular]");
    assert_eq!(plain_name("50^2 ^nothex99 \u{7}ok^FFFF"), "50^2 ^nothex99 ok^FFFF");
    assert_eq!(plain_name("^FFFFFFFF"), "");
}

// ---------------------------------------------------------------- enabledmods.json

#[test]
fn enabled_mods_new_file_has_northstars_version_number() {
    let r = r2("newfile");
    let mut e = EnabledMods::load(&r).unwrap();
    assert!(e.is_on("Anything", "1.0.0"), "Northstar turns on what isn't listed");
    e.set("A", "1.0.0", false);
    e.save().unwrap();
    // Without a "Version" number Northstar would throw the whole list away.
    assert_eq!(enabled(&r), serde_json::json!({ "Version": 1, "A": { "1.0.0": false } }));
}

#[test]
fn enabled_mods_old_format_stays_in_its_own_style() {
    let r = r2("oldformat");
    fs::write(r.join("enabledmods.json"), r#"{"Northstar.Client": true, "A": false}"#).unwrap();
    let mut e = EnabledMods::load(&r).unwrap();
    assert!(!e.is_on("A", "9.9.9") && e.all_off("A"));
    e.set("A", "9.9.9", true);
    e.save().unwrap();
    assert_eq!(enabled(&r), serde_json::json!({ "Northstar.Client": true, "A": true }));
}

// ---------------------------------------------------------------- installing

#[test]
fn update_replaces_the_old_version_and_keeps_it_off() {
    let r = r2("update");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true, None).unwrap();
    let entry = installed(&r).remove(0);
    assert!(entry.on());
    switch(&r, &entry, false).unwrap();
    install_package(&r, &id("Me-Pack-1.1.0"), &package("My Mod", "1.1.0", false), true, None).unwrap();
    assert_eq!(names(&r), ["Me-Pack-1.1.0"]);
    assert_eq!(enabled(&r)["My Mod"], serde_json::json!({ "1.1.0": false }));
    assert!(!r.join("partyup-staging").exists());
}

#[test]
fn only_a_real_copy_of_partyup_is_one() {
    let r = r2("strays");
    for (dir, name) in [("PartyUp-old", "PartyUp"), ("Someone.PartyUpSkins", "Someone.PartyUpSkins"), ("Other", "PartyUp")] {
        fs::create_dir_all(r.join("mods").join(dir)).unwrap();
        fs::write(r.join("mods").join(dir).join("mod.json"), mod_json(name, "1.0.0", false)).unwrap();
    }
    fs::create_dir_all(r.join("mods/my partyup pictures")).unwrap();
    uninstall(&r).unwrap();
    let mut left: Vec<_> = fs::read_dir(r.join("mods")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, ["Someone.PartyUpSkins", "my partyup pictures"]);
}

#[test]
fn a_failed_install_changes_nothing() {
    let r = r2("rollback");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true, None).unwrap();
    let before = enabled(&r);
    // Not a zip, not a mod, and a zip that breaks off halfway.
    let whole = package("My Mod", "2.0.0", false);
    for bad in [b"nope".to_vec(), zip(&[("manifest.json", "{}"), ("skin/a.dds", "x")]), whole[..whole.len() / 2].to_vec()] {
        assert!(install_package(&r, &id("Me-Pack-2.0.0"), &bad, true, None).is_err());
        assert_eq!((names(&r), enabled(&r)), (vec!["Me-Pack-1.0.0".to_string()], before.clone()));
        assert!(installed(&r)[0].on());
    }
    // The list can't be written: the old version goes back.
    fs::remove_file(r.join("enabledmods.json")).unwrap();
    fs::create_dir(r.join("enabledmods.json")).unwrap();
    assert!(install_package(&r, &id("Me-Pack-2.0.0"), &whole, true, None).is_err());
    assert_eq!(names(&r), ["Me-Pack-1.0.0"]);
}

#[test]
fn zips_cannot_write_outside_their_folder() {
    let r = r2("slip");
    let bad = zip(&[("mods/A/mod.json", &mod_json("Evil", "1.0.0", false)), ("../../../evil.txt", "x"), ("mods/../../../../evil2.txt", "x")]);
    install_package(&r, &id("Me-Evil-1.0.0"), &bad, true, None).unwrap();
    let root = r.parent().unwrap().parent().unwrap();
    assert!(!root.join("evil.txt").exists() && !root.join("evil2.txt").exists() && !r.join("evil.txt").exists() && !r.parent().unwrap().join("evil2.txt").exists());
    // All of it in one more folder, that's taken off: what's left must not lead out either.
    let before = contents(r.parent().unwrap());
    let deep = zip(&[("a/b/c/d/mods/A/mod.json", &mod_json("Evil", "1.0.1", false)), ("a/b/c/d/../../../../up4.txt", "x"), ("a/b/c/d/../up1.txt", "x"), ("a/b/c/d\\..\\..\\up2.txt", "x")]);
    install_package(&r, &id("Me-Evil-1.0.1"), &deep, false, None).unwrap();
    let after = contents(r.parent().unwrap());
    let new: Vec<_> = after.keys().filter(|k| !before.contains_key(*k) && !k.ends_with("enabledmods.json")).collect();
    assert_eq!(new, ["R2Northstar/packages/Me-Evil-1.0.1/mods/A/mod.json"]);
    let northstar = zip(&[("a/b/NorthstarLauncher.exe", "1"), ("a/b/R2Northstar/mods/Northstar.Client/mod.json", &mod_json("Northstar.Client", "1.0.0", false)), ("a/b/../../out.txt", "x"), ("a/b/R2Northstar/../../../out.txt", "x")]);
    crate::northstar::install_northstar(r.parent().unwrap(), &northstar).unwrap();
    let new: Vec<_> = contents(r.parent().unwrap()).into_keys().filter(|k| !after.contains_key(k)).collect();
    assert_eq!(new, ["NorthstarLauncher.exe", "R2Northstar/mods/Northstar.Client/mod.json"]);
    assert!(!r.parent().unwrap().parent().unwrap().join("out.txt").exists());
    // PartyUp's version ends up in a folder's name.
    for bad in ["../../x", "1.10", "1.10.0/..", ""] {
        assert!(zip_version(&zip(&[("manifest.json", &format!(r#"{{"name":"PartyUp","version_number":"{bad}"}}"#))])).is_err(), "{bad}");
    }
}

#[test]
fn an_install_cut_off_midway_is_repaired_on_the_next_start() {
    let r = r2("cutoff");
    fs::create_dir_all(r.join("partyup-staging/old/Me-Pack-1.0.0/mods/A")).unwrap();
    fs::create_dir_all(r.join("partyup-staging/new")).unwrap();
    clean_up(&r).unwrap();
    assert_eq!(names(&r), ["Me-Pack-1.0.0"]);
    assert!(!r.join("partyup-staging").exists());
}

#[test]
fn remove_and_undo() {
    let r = r2("undo");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true, None).unwrap();
    let e = installed(&r).remove(0);
    switch(&r, &e, false).unwrap();
    let removed = remove(&r, &installed(&r)[0]).unwrap();
    assert!(installed(&r).is_empty() && enabled(&r).get("My Mod").is_none());
    undo_remove(&removed).unwrap();
    assert!(!installed(&r)[0].on(), "comes back the way it was");
    // Only folders directly inside mods or packages can ever be removed.
    let mut outside = e.clone();
    outside.dir = r.clone();
    assert!(remove(&r, &outside).is_err());
}

#[test]
fn the_same_mod_twice_is_noticed() {
    let r = r2("twice");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true, None).unwrap();
    fs::create_dir_all(r.join("mods/ByHand")).unwrap();
    fs::write(r.join("mods/ByHand/mod.json"), mod_json("My Mod", "0.9.0", false)).unwrap();
    assert_eq!(doubled(&installed(&r)), ["My Mod"]);
    let hand = installed(&r).into_iter().find(|e| e.package.is_none()).unwrap();
    switch(&r, &hand, false).unwrap();
    assert!(doubled(&installed(&r)).is_empty());
}

// ---------------------------------------------------------------- Thunderstore

fn entry(owner: &str, name: &str, versions: &[&str], deps: &[&str]) -> serde_json::Value {
    let v: Vec<_> = versions
        .iter()
        .map(|n| serde_json::json!({ "version_number": n, "description": format!("{name} for tests"), "icon": "", "download_url": format!("https://thunderstore.io/package/download/{owner}/{name}/{n}/"), "dependencies": deps, "downloads": 5, "file_size": 1000, "is_active": true }))
        .collect();
    serde_json::json!({ "owner": owner, "name": name, "package_url": "", "date_created": "", "date_updated": "", "rating_score": 1, "is_deprecated": false, "has_nsfw_content": false, "categories": ["Mods"], "versions": v })
}

fn catalog() -> Catalog {
    let list = serde_json::json!([
        entry("Avalar", "TF1_Airbase", &["1.0.3", "1.0.10", "1.0.1"], &[]),
        entry("AllusiveWheat", "Lagoon", &["1.0.0"], &[]),
        entry("Avalar", "TF1_Lagoon", &["1.0.5"], &[]),
        entry("M2Crew", "PugRebalance", &["1.2.4", "1.2.1"], &[]),
        entry("Aoloach", "PugRebalance", &["5.4.0"], &[]),
        entry("Dinorush", "DinorushBrute4", &["1.8.14"], &[]),
        entry("Me", "Lib", &["2.0.0"], &["northstar-Northstar-1.0.0"]),
        entry("Me", "Loop_A", &["1.0.0"], &["Me-Loop_B-1.0.0"]),
        entry("Me", "Loop_B", &["1.0.0"], &["Me-Loop_A-1.0.0", "Me-Lib-1.0.0", "EladNLG-ModSettings-1.0.0", "Gone-Missing-1.0.0"]),
        entry("northstar", "Northstar", &["1.31.16"], &[]),
        entry("ebkr", "r2modman", &["3.0.0"], &[]),
        entry("Bad", "Sla/sh", &["1.0.0"], &[]),
    ]);
    let verified = serde_json::json!({
        "Allusive.TrainingGround": { "Versions": [{ "Version": "1.0.2", "DownloadLink": "https://gcdn.thunderstore.io/live/repository/packages/AllusiveWheat-TraningGround-1.0.2.zip", "Checksum": "ABC", "Platform": "thunderstore" }] },
        "Elsewhere": { "Versions": [{ "Version": "1.0.0", "DownloadLink": "https://storage.modworkshop.net/x.zip", "Checksum": "ABC", "Platform": "modworkshop" }] }
    });
    test_catalog(&list.to_string(), &verified.to_string())
}

#[test]
fn finds_the_package_behind_a_servers_mod() {
    let c = catalog();
    let found = |n: &str, v: &str| c.find_mod(n, v).map(|p| p.id.full());
    assert_eq!(found("Avalar.TF1.Airbase", "1.0.1").as_deref(), Some("Avalar-TF1_Airbase-1.0.1"));
    assert_eq!(found("Avalar.TF1.Lagoon", "1.0.5").as_deref(), Some("Avalar-TF1_Lagoon-1.0.5"), "not the other Lagoon");
    assert_eq!(found("Allusive.Lagoon", "1.0.0").as_deref(), Some("AllusiveWheat-Lagoon-1.0.0"));
    assert_eq!(found("M2.PugRebalance", "1.2.1").as_deref(), Some("M2Crew-PugRebalance-1.2.1"), "not the other PugRebalance");
    assert_eq!(found("Dinorush.Brute4", "1.8.14").as_deref(), Some("Dinorush-DinorushBrute4-1.8.14"));
    // From Northstar's verified list, with its checksum.
    let v = c.find_mod("Allusive.TrainingGround", "1.0.2").unwrap();
    assert_eq!((v.id.full().as_str(), v.sha256.as_deref()), ("AllusiveWheat-TraningGround-1.0.2", Some("abc")));
    // A version that was never on Thunderstore, a mod that isn't, and Northstar's own.
    for (n, v) in [("Avalar.TF1.Airbase", "9.9.9"), ("Berdox.surf_game_mod", "1.1.9"), ("Elsewhere", "1.0.0"), ("Northstar.Custom", "1.0.0")] {
        assert!(c.find_mod(n, v).is_none(), "{n}");
    }
}

#[test]
fn dependencies_come_first_and_loops_end() {
    let c = catalog();
    let p = c.get("Me-Loop_A").unwrap().clone();
    let order: Vec<String> = c.with_dependencies(&p, p.newest(), &[]).iter().map(|p| p.id.full()).collect();
    assert_eq!(order, ["Me-Lib-2.0.0", "Me-Loop_B-1.0.0", "Me-Loop_A-1.0.0"]);
}

#[test]
fn search_and_versions() {
    let c = catalog();
    assert!(c.get("northstar-Northstar").is_none() && c.get("ebkr-r2modman").is_none(), "not mods");
    assert!(c.packages.iter().all(|p| p.owner != "Bad"), "names Northstar can't load are left out");
    assert_eq!(c.get("avalar-tf1_airbase").unwrap().newest().number, "1.0.10", "numbers, not text");
    assert_eq!(c.update_for(&id("Avalar-TF1_Airbase-1.0.3")).unwrap().1.number, "1.0.10");
    assert!(c.update_for(&id("Avalar-TF1_Airbase-1.0.10")).is_none());
    let q = |t: &str| c.search(&Query { text: t.into(), sort: Sort::Name, ..Default::default() }).iter().map(|p| p.key()).collect::<Vec<_>>();
    assert_eq!(q("lagoon avalar"), ["Avalar-TF1_Lagoon"]);
    assert_eq!(q("tf1air"), ["Avalar-TF1_Airbase"]);
    assert!(q("zzz").is_empty());
}

// ---------------------------------------------------------------- servers

fn server(needs: &[(&str, &str)]) -> servers::Server {
    let mods: Vec<_> = needs.iter().map(|(n, v)| serde_json::json!({ "Name": n, "Version": v, "RequiredOnClient": true })).chain([serde_json::json!({ "Name": "Northstar.Custom", "Version": "1.0.0", "RequiredOnClient": true }), serde_json::json!({ "Name": "Server Only", "Version": "1.0.0", "RequiredOnClient": false })]).collect();
    let body = serde_json::json!([{ "id": "x", "name": "^FF000000Test", "description": "", "playerCount": 3, "maxPlayers": 4, "map": "mp_glitch", "playlist": "aitdm", "hasPassword": false, "modInfo": { "Mods": mods } }]);
    parse_servers(body.to_string().as_bytes()).unwrap().remove(0)
}

#[test]
fn reads_the_server_list() {
    let s = server(&[("Avalar.TF1.Airbase", "1.0.1")]);
    assert_eq!((s.name.as_str(), s.playing().as_str(), s.players, s.full()), ("Test", "Attrition on Glitch", 3, false));
    assert_eq!(s.needs, [("Avalar.TF1.Airbase".to_string(), "1.0.1".to_string())], "without Northstar's own and server-only mods");
    assert!(parse_servers(b"<html>").is_err());
    assert!(parse_servers(br#"[{"name":"no id"}, 5, null]"#).unwrap().is_empty());
}

#[test]
fn joining_matches_the_server_and_play_undoes_it() {
    let r = r2("join");
    // On: a newer Airbase than the server's, a map pack it doesn't run, a client-side mod.
    install_package(&r, &id("Avalar-TF1_Airbase-1.0.3"), &package("Avalar.TF1.Airbase", "1.0.3", true), true, None).unwrap();
    install_package(&r, &id("Me-Maps-1.0.0"), &package("Maps", "1.0.0", true), true, None).unwrap();
    install_package(&r, &id("Me-Hud-1.0.0"), &package("Hud", "1.0.0", false), true, None).unwrap();
    let start = states_of(&installed(&r));
    let s = server(&[("Avalar.TF1.Airbase", "1.0.1")]);
    let c = catalog();

    let plan = Plan::new(&s, &installed(&r), Some(&c));
    assert!(matches!(&plan.mods[0].2, Some(Have::Get(p)) if p.id.version == "1.0.1"));
    assert_eq!(plan.switch_off, ["Maps"]);
    assert!(Plan::new(&s, &installed(&r), None).checking(), "without the catalog it can't say yet");

    // The server's version goes next to yours.
    install_package(&r, &id("Avalar-TF1_Airbase-1.0.1"), &package("Avalar.TF1.Airbase", "1.0.1", true), false, None).unwrap();
    match_server(&r, &s, &installed(&r), &start).unwrap();
    let on: Vec<String> = states_of(&installed(&r)).into_iter().filter(|m| m.2).map(|m| format!("{} {}", m.0, m.1)).collect();
    assert_eq!(on, ["Hud 1.0.0", "Avalar.TF1.Airbase 1.0.1"]);
    assert!(doubled(&installed(&r)).is_empty());
    assert!(!Plan::new(&s, &installed(&r), Some(&c)).changes());

    // A join that fails here puts everything back, with nothing left to undo later.
    servers::put_back(&r, &installed(&r), &start).unwrap();
    assert!(start.iter().all(|m| states_of(&installed(&r)).contains(m)));
    assert!(!restore_after_join(&r, &installed(&r)).unwrap());
    match_server(&r, &s, &installed(&r), &start).unwrap();

    // Back to how it was; the extra version is there but off.
    assert!(restore_after_join(&r, &installed(&r)).unwrap());
    let back = states_of(&installed(&r));
    for m in &start {
        assert!(back.contains(m), "{m:?}");
    }
    assert!(back.contains(&("Avalar.TF1.Airbase".into(), "1.0.1".into(), false)));
    assert!(!restore_after_join(&r, &installed(&r)).unwrap(), "only once");
}

#[test]
fn switching_a_mod_yourself_after_a_join_sticks() {
    let r = r2("stick");
    install_package(&r, &id("Me-Maps-1.0.0"), &package("Maps", "1.0.0", true), true, None).unwrap();
    let start = states_of(&installed(&r));
    match_server(&r, &server(&[]), &installed(&r), &start).unwrap();
    assert!(!installed(&r)[0].on());
    // You wanted it off anyway.
    switch(&r, &installed(&r)[0], false).unwrap();
    servers::forget_undo(&r, &installed(&r)[0]);
    assert!(!restore_after_join(&r, &installed(&r)).unwrap());
    assert!(!installed(&r)[0].on());
}

#[test]
fn the_join_request_and_its_cleanup() {
    let r = r2("request");
    fs::write(r.join("enabledmods.json"), r#"{"Version": 1, "PartyUp Manager Join": {"1.0.0": false}}"#).unwrap();
    servers::prepare_join(&r, &server(&[]), "p\"w").unwrap();
    let request: serde_json::Value = serde_json::from_slice(&fs::read(r.join("save_data").join(servers::JOIN_MOD_DIR).join("join.json")).unwrap()).unwrap();
    assert_eq!((request["id"].as_str(), request["password"].as_str()), (Some("x"), Some("p\"w")));
    let me = installed(&r).into_iter().find(|e| e.is_join_helper()).unwrap();
    assert!(me.on(), "even if it was switched off in the game");
    assert_eq!(me.mods[0].info.name, "PartyUp Manager Join");
    assert!(stray_copies(&r).is_empty(), "not mistaken for an old PartyUp");
    servers::expire_join(&r);
    assert!(!r.join("save_data").join(servers::JOIN_MOD_DIR).join("join.json").exists());
    servers::clear_join(&r);
    assert!(installed(&r).is_empty());
    assert_eq!(enabled(&r), serde_json::json!({ "Version": 1 }));
}

/// A PartyUp release zip.
fn partyup_zip(version: &str) -> Vec<u8> {
    zip(&[("manifest.json", &format!(r#"{{"name":"PartyUp","version_number":"{version}"}}"#)), ("mods/P/mod.json", &mod_json("PartyUp", version, false)), ("plugins/PartyUp.dll", "x")])
}

/// A PartyUp package, with or without the script that takes requests from the manager.
fn partyup(version: &str, asks: bool) -> Vec<u8> {
    let info = mod_json("PartyUp", version, false);
    let mut files = vec![("manifest.json", "{}"), ("mods/ZeroFoxtrotAlpha.PartyUp/mod.json", info.as_str())];
    if asks {
        files.push(("mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/partyup_manager.nut", "code"));
    }
    zip(&files)
}

#[test]
fn a_new_partyup_joins_by_itself() {
    let r = r2("link");
    let find = |r: &Path| Link::find(r, &installed(r));
    assert!(find(&r).is_none(), "no PartyUp");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.6.1"), &partyup("1.6.1", false), true, None).unwrap();
    assert!(find(&r).is_none(), "too old to ask");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true, None).unwrap();
    let link = find(&r).unwrap();

    let saves = r.join("save_data/ZeroFoxtrotAlpha.PartyUp");
    let ask = link.ask(&server(&[]), "p\"w", false).unwrap();
    let request: serde_json::Value = serde_json::from_slice(&fs::read(saves.join("manager-join.json")).unwrap()).unwrap();
    // The name keeps its colors: that's how the game has it.
    assert_eq!((request["ask"].as_str(), request["id"].as_str(), request["name"].as_str(), request["password"].as_str()), (Some(ask.as_str()), Some("x"), Some("^FF000000Test"), Some("p\"w")));
    assert!(request["at"].is_u64() && request["sync"] == false);
    assert_eq!(fs::read_dir(&saves).unwrap().count(), 1, "nothing half-written left behind");
    assert_ne!(ask, link.ask(&server(&[]), "", false).unwrap());
    assert!(link.take_back());
    assert!(!link.take_back(), "PartyUp has it, or it's gone");
    link.ask(&server(&[]), "", false).unwrap();
    servers::clear_join(&r);
    assert!(!link.take_back());

    // Only one with Sync and Join is asked to load mods while the game runs.
    assert!(!link.syncs);
    let entry = installed(&r).into_iter().find(|e| e.is_partyup()).unwrap();
    fs::write(entry.mods[0].dir.join("mod/scripts/vscripts/ui/partyup_sync.nut"), "code").unwrap();
    let link = find(&r).unwrap();
    assert!(link.syncs);
    link.ask(&server(&[]), "", true).unwrap();
    let request: serde_json::Value = serde_json::from_slice(&fs::read(saves.join("manager-join.json")).unwrap()).unwrap();
    assert_eq!(request["sync"], true);

    // Switched off, it can't be asked.
    let entry = installed(&r).into_iter().find(|e| e.is_partyup()).unwrap();
    switch(&r, &entry, false).unwrap();
    assert!(find(&r).is_none());
}

/// Northstar closes the game when it looks for a file and Windows says "access denied".
#[test]
fn taking_a_request_back_never_gets_in_the_games_way() {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
    let r = r2("taking");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true, None).unwrap();
    let link = Link::find(&r, &installed(&r)).unwrap();
    let saves = r.join("save_data/ZeroFoxtrotAlpha.PartyUp");
    let (done, denied, seen) = (AtomicBool::new(false), AtomicU32::new(0), AtomicU32::new(0));
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while !done.load(Relaxed) {
                    match fs::File::open(saves.join("manager-join.json")) {
                        Ok(_) => seen.fetch_add(1, Relaxed),
                        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => denied.fetch_add(1, Relaxed),
                        Err(_) => 0,
                    };
                }
            });
        }
        for _ in 0..1500 {
            // While somebody has it open, Windows can refuse. The Manager tries again then, too.
            while link.ask(&server(&[]), "secret", false).is_err() {}
            while !link.take_back() {}
        }
        done.store(true, Relaxed);
    });
    assert_eq!(denied.into_inner(), 0, "{} looks found it", seen.into_inner());
    assert_eq!(fs::read_dir(&saves).unwrap().count(), 0, "the password is gone");
    // One that was left behind goes with the next.
    fs::write(saves.join("manager-join.old"), "secret").unwrap();
    servers::clear_join(&r);
    assert_eq!(fs::read_dir(&saves).unwrap().count(), 0);
}

#[test]
fn a_request_expires_without_touching_a_newer_one() {
    let r = r2("expire");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true, None).unwrap();
    let link = Link::find(&r, &installed(&r)).unwrap();
    let first = link.ask(&server(&[]), "secret", false).unwrap();
    let second = link.ask(&server(&[]), "secret", false).unwrap();
    link.expire(&first);
    assert!(r.join("save_data/ZeroFoxtrotAlpha.PartyUp/manager-join.json").is_file());
    link.expire(&second);
    assert!(!link.take_back());
}

#[test]
fn a_blocked_install_keeps_the_version_and_the_backup() {
    let r = r2("blocked");
    let game = r.parent().unwrap();
    install_zip(&game.join("R2Northstar"), &partyup_zip("1.6.0")).unwrap();
    install_zip(&game.join("R2Northstar"), &partyup_zip("1.6.1")).unwrap();
    assert_eq!((installed_version(&game.join("R2Northstar")).as_deref(), backup_version(&game.join("R2Northstar")).as_deref()), (Some("1.6.1"), Some("1.6.0")));
    // Something is in the way of the new version.
    fs::write(r.join(STAGING), "a file").unwrap();
    assert!(install_zip(&game.join("R2Northstar"), &partyup_zip("1.7.0")).is_err());
    assert_eq!((installed_version(&game.join("R2Northstar")).as_deref(), backup_version(&game.join("R2Northstar")).as_deref()), (Some("1.6.1"), Some("1.6.0")));
    fs::remove_file(r.join(STAGING)).unwrap();
    install_zip(&game.join("R2Northstar"), &partyup_zip("1.7.0")).unwrap();
    assert_eq!((installed_version(&game.join("R2Northstar")).as_deref(), backup_version(&game.join("R2Northstar")).as_deref()), (Some("1.7.0"), Some("1.6.1")));
    restore_backup(&game.join("R2Northstar")).unwrap();
    assert_eq!((installed_version(&game.join("R2Northstar")).as_deref(), backup_version(&game.join("R2Northstar")).as_deref()), (Some("1.6.1"), Some("1.7.0")));
}

/// PartyUp's package has a second mod, which has its own switch.
#[test]
fn frontier_defense_has_a_switch_of_its_own() {
    use crate::health::{culprit, Broken};
    let both = |v: &str| {
        let manifest = format!(r#"{{"name":"PartyUp","version_number":"{v}"}}"#);
        zip(&[("manifest.json", &manifest), ("mods/ZeroFoxtrotAlpha.PartyUp/mod.json", &mod_json(MOD_NAME, v, false)), ("mods/ZeroFoxtrotAlpha.PartyUp.FrontierDefense/mod.json", &mod_json(FRONTIER, v, false))])
    };
    let r = r2("frontier");
    let ours = || installed(&r).into_iter().find(|e| e.is_partyup()).unwrap();
    let on = || ours().mods.iter().map(|m| (m.info.name.clone(), m.enabled)).collect::<std::collections::BTreeMap<_, _>>();
    let is = |partyup, frontier| std::collections::BTreeMap::from([(MOD_NAME.to_string(), partyup), (FRONTIER.to_string(), frontier)]);
    install_zip(&r, &both("1.10.0")).unwrap();
    assert_eq!(on(), is(true, true));

    // It broke the game: only that one goes off.
    let broken = Broken { name: FRONTIER.into(), menus: false };
    let entry = culprit(&broken, &installed(&r)).unwrap();
    assert_eq!((entry.title.as_str(), entry.mods.len()), (FRONTIER, 1));
    switch(&r, &entry, false).unwrap();
    assert_eq!(on(), is(true, false));
    assert!(ours().on() && culprit(&broken, &installed(&r)).is_none());

    // Off stays off: after an update, after going back, and in another profile.
    install_zip(&r, &both("1.10.1")).unwrap();
    assert_eq!(on(), is(true, false));
    restore_backup(&r).unwrap();
    assert_eq!((installed_version(&r).as_deref(), on()), (Some("1.10.0"), is(true, false)));
    crate::profiles::make(&r, "Weekend", false).unwrap();
    assert_eq!(on(), is(true, false));
    switch(&r, &ours(), true).unwrap();
    crate::profiles::switch(&r, "Default").unwrap();
    assert_eq!(on(), is(true, true));

    // An older one without it has nothing to say about it, and uninstalling leaves nothing behind.
    switch(&r, &culprit(&broken, &installed(&r)).unwrap(), false).unwrap();
    install_zip(&r, &partyup_zip("1.7.0")).unwrap();
    install_zip(&r, &both("1.10.0")).unwrap();
    assert_eq!(on(), is(true, false));
    crate::core::uninstall(&r).unwrap();
    assert!(enabled(&r).get(MOD_NAME).is_none() && enabled(&r).get(FRONTIER).is_none());
}

/// Everything in a folder, with what's in the files. Not the logs of how it got there.
fn contents(dir: &Path) -> std::collections::BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, String>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                walk(root, &e.path(), out);
            } else {
                out.insert(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read_to_string(e.path()).unwrap());
            }
        }
    }
    let mut out = Default::default();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn a_swap_cut_off_anywhere_is_finished_on_the_next_start() {
    use crate::swap::{repair, Swap};
    let fresh = |name: &str| {
        let r = r2(name);
        for (f, text) in [("packages/P-1/a", "old"), ("partyup-backup/P-0/a", "oldest"), ("enabledmods.json", "list")] {
            fs::create_dir_all(r.join(f).parent().unwrap()).unwrap();
            fs::write(r.join(f), text).unwrap();
        }
        r
    };
    let prepare = |r: &Path| {
        let mut s = Swap::new(r, "work").unwrap();
        fs::create_dir_all(s.fresh("package")).unwrap();
        fs::write(s.fresh("package").join("a"), "new").unwrap();
        fs::write(s.fresh("list"), "new list").unwrap();
        s.remove("partyup-backup");
        s.rename("packages/P-1", "partyup-backup/P-1");
        s.rename("work/new/package", "packages/P-2");
        s.put("list", "enabledmods.json");
        s
    };
    let (before, r) = (contents(&fresh("swap-before")), fresh("swap-whole"));
    prepare(&r).commit().unwrap();
    let after = contents(&r);
    assert_eq!(after.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(), ["enabledmods.json=new list", "packages/P-2/a=new", "partyup-backup/P-1/a=old"]);

    // The power goes out after each of the renames. What's left is what a real one leaves behind.
    let moves = [("partyup-backup", "work/was/0"), ("packages/P-1", "partyup-backup/P-1"), ("work/new/package", "packages/P-2"), ("enabledmods.json", "work/was/1"), ("work/new/list", "enabledmods.json")];
    for cut in 0..=moves.len() {
        let r = fresh(&format!("swap-{cut}"));
        std::mem::forget(prepare(&r));
        fs::write(r.join("work/plan.json"), serde_json::to_vec(&moves).unwrap()).unwrap();
        for (from, to) in &moves[..cut] {
            fs::create_dir_all(r.join(to).parent().unwrap()).unwrap();
            fs::rename(r.join(from), r.join(to)).unwrap();
        }
        repair(&r, "work").unwrap();
        assert_eq!(contents(&r), after, "cut off after {cut} renames");
        repair(&r, "work").unwrap();
        assert_eq!(contents(&r), after, "a second look changes nothing");
    }

    // Before the list was written, nothing had been changed. The same without a last step that works.
    let r = fresh("swap-early");
    std::mem::forget(prepare(&r));
    repair(&r, "work").unwrap();
    assert_eq!(contents(&r), before);
    let r = fresh("swap-undo");
    let mut s = prepare(&r);
    s.rename("not there", "anywhere");
    assert!(s.commit().is_err());
    assert_eq!(contents(&r), before);
    let r = fresh("swap-dropped");
    drop(prepare(&r));
    assert_eq!(contents(&r), before);
}

/// To Linux "Mods" and "mods" are two folders, and the game only finds one of them.
#[test]
#[cfg(not(windows))]
fn a_swap_goes_where_the_files_are_however_they_are_written() {
    use crate::swap::Swap;
    let r = r2("swap-names");
    for (f, text) in [("theirs/Mods/A.txt", "old"), ("theirs/Mods/Gone.txt", "old"), ("theirs/mine.txt", "mine")] {
        fs::create_dir_all(r.join(f).parent().unwrap()).unwrap();
        fs::write(r.join(f), text).unwrap();
    }
    let mut s = Swap::new(&r, "work").unwrap();
    for f in ["THEIRS/mods/a.txt", "THEIRS/MODS/New/b.txt"] {
        fs::create_dir_all(s.fresh(f).parent().unwrap()).unwrap();
        fs::write(s.fresh(f), "new").unwrap();
    }
    s.put("THEIRS/mods/a.txt", "THEIRS/mods/a.txt");
    s.put("THEIRS/MODS/New/b.txt", "THEIRS/MODS/New/b.txt");
    s.remove("THEIRS/MODS/GONE.TXT");
    s.remove("THEIRS/mods/never.txt");
    s.commit().unwrap();
    assert_eq!(contents(&r).into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(), ["theirs/Mods/A.txt=new", "theirs/Mods/New/b.txt=new", "theirs/mine.txt=mine"]);
}

/// Holds a file the way a running game does: others can read it, but not move it.
#[cfg(windows)]
fn hold(file: &Path) -> std::io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).share_mode(1).open(file)
}

#[test]
#[cfg(windows)]
fn a_swap_that_cannot_be_undone_loses_nothing_and_is_finished_later() {
    use crate::swap::{halfway, repair, Swap};
    let r = r2("swap-stuck");
    for (f, text) in [("mods/A/a", "old a"), ("mods/B/b", "old b")] {
        fs::create_dir_all(r.join(f).parent().unwrap()).unwrap();
        fs::write(r.join(f), text).unwrap();
    }
    let mut s = Swap::new(&r, "work").unwrap();
    for (f, text) in [("A/a", "new a"), ("B/b", "new b")] {
        fs::create_dir_all(s.fresh(f).parent().unwrap()).unwrap();
        fs::write(s.fresh(f), text).unwrap();
    }
    s.put("A", "mods/A");
    s.put("B", "mods/B");
    // B is in use, so the swap goes back. By then something has the old A open as well.
    let b = hold(&r.join("mods/B/b")).unwrap();
    let old = r.join("work/was/0/a");
    let a = std::thread::spawn(move || loop {
        if let Ok(f) = hold(&old) {
            return f;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    });
    let e = s.commit().unwrap_err();
    let a = a.join().unwrap();
    assert!(halfway(&e), "{e}");
    let kept = |r: &Path| {
        assert!(r.join("work/plan.json").is_file(), "the list is still there");
        let all: Vec<String> = contents(r).into_values().collect();
        for text in ["old a", "old b", "new a", "new b"] {
            assert!(all.iter().any(|t| t == text), "{text} is gone");
        }
    };
    kept(&r);
    // Another install doesn't start with an empty folder, and says why.
    assert!(halfway(&repair(&r, "work").unwrap_err()));
    kept(&r);
    assert!(halfway(&Swap::new(&r, "work").err().unwrap()));
    kept(&r);
    // As soon as the files are free, it's finished.
    drop((a, b));
    repair(&r, "work").unwrap();
    assert_eq!(contents(&r).into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(), ["mods/A/a=new a", "mods/B/b=new b"]);
    assert!(!r.join("work").exists());
}

#[test]
#[cfg(windows)]
fn leftovers_never_get_into_the_next_install() {
    use crate::swap::Swap;
    let r = r2("swap-leftovers");
    fs::create_dir_all(r.join("work/new/THEIRS")).unwrap();
    fs::write(r.join("work/new/THEIRS/old"), "old").unwrap();
    let open = hold(&r.join("work/new/THEIRS/old")).unwrap();
    assert!(Swap::new(&r, "work").is_err());
    drop(open);
    let s = Swap::new(&r, "work").unwrap();
    assert_eq!(fs::read_dir(r.join("work/new")).unwrap().count(), 0);
    drop(s);
    assert!(!r.join("work").exists());
}

#[test]
fn a_swap_nobody_can_read_is_kept_aside() {
    use crate::swap::{repair, Swap};
    let r = r2("swap-unreadable");
    fs::create_dir_all(r.join("work/was/0")).unwrap();
    fs::write(r.join("work/was/0/a"), "the only copy").unwrap();
    fs::write(r.join("work/plan.json"), "[[\"half a li").unwrap();
    repair(&r, "work").unwrap();
    assert_eq!(contents(&r).into_iter().filter(|(k, v)| k.starts_with("work-kept-") && v == "the only copy").count(), 1);
    assert!(Swap::new(&r, "work").is_ok());
}

#[test]
fn a_northstar_update_changes_everything_or_nothing() {
    let r = r2("northstar-whole");
    let game = r.parent().unwrap();
    let build = |v: &str| zip(&[("Northstar/NorthstarLauncher.exe", v), ("Northstar/R2Northstar/Northstar.dll", v), ("Northstar/R2Northstar/mods/Northstar.Client/mod.json", &mod_json("Northstar.Client", v, false))]);
    crate::northstar::install_northstar(game, &build("1.0.0")).unwrap();
    let before = contents(game);
    // A folder where a file has to go: the last step can't be done.
    let zip_with_a_block = zip(&[("NorthstarLauncher.exe", "2.0.0"), ("R2Northstar/Northstar.dll", "2.0.0"), ("R2Northstar/Northstar.dll/x", "y")]);
    assert!(crate::northstar::install_northstar(game, &zip_with_a_block).is_err());
    assert_eq!(contents(game), before);
    crate::northstar::install_northstar(game, &build("2.0.0")).unwrap();
    assert_eq!(crate::northstar::northstar_version(game).as_deref(), Some("2.0.0"));
    assert!(!r.join("partyup-northstar").exists());
}

#[test]
fn reads_what_partyup_says() {
    let s = parse_state(br#"{"where":"match","server":"^FF000000Test  One","party":3,"with":["Thunder","Cole"],"leader":true,"notReady":0,"ask":"1-2-3","step":"joined","why":"","joining":"Test One"}"#).unwrap();
    assert_eq!((s.at, s.server.as_str(), s.company().as_deref(), s.follower()), (Where::Match, "Test One", Some("Thunder and Cole"), false));
    assert_eq!((s.ask.as_str(), s.step), ("1-2-3", Step::Joined));
    // Streamer Mode leaves the names out.
    let s = parse_state(br#"{"where":"lobby","party":3,"with":[],"leader":false}"#).unwrap();
    assert_eq!((s.company().as_deref(), s.follower(), s.in_match()), (Some("2 others"), true, false));
    let s = parse_state(br#"{"where":"menu"}"#).unwrap();
    assert_eq!((s.company(), s.follower(), s.step), (None, false, Step::Idle));
    // Private matches: your own, and the party leader's.
    let s = parse_state(br#"{"where":"private","server":"Your Private Match","own":true}"#).unwrap();
    assert!(s.own && s.private_match());
    let s = parse_state(br#"{"where":"match","server":"Private Match","own":false}"#).unwrap();
    assert!(!s.own && s.private_match());
    // Half a file, while the game is still writing it.
    assert!(parse_state(br#"{"where":"men"#).is_none());
}

#[test]
fn finds_your_server_by_the_name_the_game_has() {
    use crate::servers::{game_name, parse_servers};
    let long = "^e0a0d000previous ikhadhonger | Aegis Titanbrawl | ran by Lexi |";
    assert_eq!(long.len(), 64);
    assert_eq!(game_name(long), "previous ikhadhonger | Aegis Titanbrawl | ran by Lexi");
    assert_eq!(game_name("^FF000000Short"), "Short");
    // Not through a letter of several bytes, nor leaving half a color behind.
    assert_eq!(game_name(&format!("{}é", "a".repeat(62))), "a".repeat(62));
    assert_eq!(game_name(&format!("{}^FF000000z", "a".repeat(58))), "a".repeat(58));
    let list = parse_servers(serde_json::json!([{ "id": "1", "name": long, "playerCount": 1, "maxPlayers": 20 }, { "id": "2", "name": "Other", "playerCount": 1, "maxPlayers": 20 }]).to_string().as_bytes()).unwrap();
    let on = |now: &str| {
        let state = parse_state(serde_json::json!({ "where": "match", "server": now }).to_string().as_bytes()).unwrap();
        list.iter().filter(|s| state.on(s)).map(|s| s.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(on("previous ikhadhonger | Aegis Titanbrawl | ran by Lexi"), ["1"]);
    assert_eq!(on(long), ["1"], "PartyUp 1.7.0-labs.3 gives the whole name");
    assert!(on("Private Match").is_empty() && on("").is_empty());
}

#[test]
fn downloads_have_to_match_the_checksum_github_lists() {
    use crate::http::{checked, sha256, Asset};
    let sum = sha256(b"the zip");
    let asset = |digest: serde_json::Value| Asset::read(&serde_json::json!({ "browser_download_url": "https://example.com/a.zip", "digest": digest })).sha256;
    assert_eq!(asset(format!("sha256:{sum}").into()), Some(sum.clone()));
    // Nothing to check against: older releases have none, and it could be another kind one day.
    for none in [serde_json::Value::Null, "".into(), "sha256:".into(), "sha512:abc".into(), sum.clone().into()] {
        assert_eq!(asset(none.clone()), None, "{none}");
    }
    assert!(checked(b"the zip".to_vec(), &sum.to_uppercase(), "It").is_ok());
    assert!(checked(b"another zip".to_vec(), &sum, "It").unwrap_err().starts_with("It didn't arrive"));
}

#[test]
fn release_dates_are_days() {
    assert_eq!(crate::core::day(&serde_json::json!("2026-12-25T12:04:00Z")), "2026-12-25");
    assert_eq!(crate::core::day(&serde_json::json!("2026-12-25")), "2026-12-25");
    assert_eq!(crate::core::day(&serde_json::json!(null)), "");
}

// ---------------------------------------------------------------- PartyUp and Northstar

#[test]
fn partyup_install_backup_and_restore() {
    let r = r2("partyup");
    let game = r.parent().unwrap();
    let zip_of = partyup_zip;
    install_zip(&game.join("R2Northstar"), &zip_of("1.6.0")).unwrap();
    install_zip(&game.join("R2Northstar"), &zip_of("1.6.1")).unwrap();
    assert_eq!((installed_version(&game.join("R2Northstar")), backup_version(&game.join("R2Northstar"))), (Some("1.6.1".into()), Some("1.6.0".into())));
    assert_eq!(restore_backup(&game.join("R2Northstar")).unwrap(), "1.6.0");
    assert_eq!((installed_version(&game.join("R2Northstar")), backup_version(&game.join("R2Northstar"))), (Some("1.6.0".into()), Some("1.6.1".into())));
    assert!(install_zip(&game.join("R2Northstar"), &package("Other", "1.0.0", false)).is_err());
    assert_eq!(installed_version(&game.join("R2Northstar")), Some("1.6.0".into()));
    let e = installed(&r).remove(0);
    assert!(e.is_partyup() && e.plugin);
    uninstall(&game.join("R2Northstar")).unwrap();
    assert!(installed_version(&game.join("R2Northstar")).is_none() && backup_version(&game.join("R2Northstar")).is_none());
}

#[test]
fn test_builds_keep_their_full_label() {
    let r = r2("labels");
    let game = r.parent().unwrap();
    let zip_of = |label: &str| {
        let v = label.split('-').next().unwrap();
        zip(&[("manifest.json", &format!(r#"{{"name":"PartyUp","version_number":"{v}"}}"#)), ("CHANGELOG.md", &format!("# Changelog\n\n## {label} (test)\n\n- text\n\n## 1.0.0\n")), ("mods/P/mod.json", &mod_json("PartyUp", v, false))])
    };
    let said = install_zip(&game.join("R2Northstar"), &zip_of("1.7.0-labs.1")).unwrap();
    assert!(said.contains("1.7.0-labs.1"), "{said}");
    install_zip(&game.join("R2Northstar"), &zip_of("1.7.0-labs.2")).unwrap();
    assert_eq!((installed_label(&game.join("R2Northstar")).as_deref(), backup_label(&game.join("R2Northstar")).as_deref()), (Some("1.7.0-labs.2"), Some("1.7.0-labs.1")));
    assert_eq!(installed_version(&game.join("R2Northstar")).as_deref(), Some("1.7.0"), "Northstar's own name for it stays plain");
    assert_eq!(restore_backup(&game.join("R2Northstar")).unwrap(), "1.7.0-labs.1");
    assert_eq!((installed_label(&game.join("R2Northstar")).as_deref(), backup_label(&game.join("R2Northstar")).as_deref()), (Some("1.7.0-labs.1"), Some("1.7.0-labs.2")));
    let file = game.join("p.zip");
    fs::write(&file, zip_of("1.6.2-beta.1")).unwrap();
    assert_eq!(read_package_zip(&file).unwrap().1, "1.6.2-beta.1");
}

fn release(label: &str, prerelease: bool) -> Release {
    Release { label: label.into(), version: label.into(), prerelease, ..Default::default() }
}

#[test]
fn labels_come_from_the_changelog() {
    let label = |v: &str, heading: &str| changelog_label(v, &format!("# Changelog\n\n{heading}\n\n- text\n\n## 1.0.0\n"));
    assert_eq!(label("1.7.0", "## 1.7.0-labs.1 (labs)").as_deref(), Some("1.7.0-labs.1"));
    assert_eq!(label("1.6.2", "## 1.6.2-beta.1 (beta)").as_deref(), Some("1.6.2-beta.1"));
    assert_eq!(label("1.4.0", "## 1.4.0 (alpha)").as_deref(), Some("1.4.0-alpha"));
    assert_eq!(label("1.6.1", "## 1.6.1").as_deref(), Some("1.6.1"));
    // The changelog wasn't updated for this build: don't guess.
    assert_eq!(label("1.7.0", "## 1.6.1"), None);
    assert_eq!(label("1.1.1", "## 1.1.10"), None);
    assert_eq!(changelog_label("1.7.0", ""), None);
}

#[test]
fn only_released_builds_of_your_channel_are_fine() {
    let list = [release("1.6.2-beta.1", true), release("1.6.2-alpha.1", true), release("1.6.1", false), release("1.6.0", false)];
    let on = |label: &str, picked: &str| Channels::standing(label, picked, Some(&list));
    assert_eq!(on("1.7.0-labs.1", "stable"), Standing::Unreleased);
    assert_eq!(on("1.7.0-labs.1", "labs"), Standing::Unreleased);
    assert_eq!(on("1.7.0", "stable"), Standing::Unreleased);
    assert_eq!(on("1.6.1", "stable"), Standing::Fine);
    assert_eq!(on("1.6.1", "beta"), Standing::Fine);
    assert_eq!(on("1.6.2-beta.1", "beta"), Standing::Fine);
    assert_eq!(on("1.6.2-beta.1", "stable"), Standing::OtherChannel);
    assert_eq!(on("1.6.2-alpha.1", "labs"), Standing::Fine); // no Labs build out: Labs gets alpha
    // GitHub can't be reached: go by the label.
    assert_eq!(Channels::standing("1.7.0-labs.1", "stable", None), Standing::OtherChannel);
    assert_eq!(Channels::standing("1.6.1", "stable", None), Standing::Fine);
}

#[test]
fn a_test_build_is_older_than_its_release() {
    let list = [release("1.7.0", false), release("1.6.1", false)];
    let newest = Channels::from(&list).newest_on("stable").unwrap();
    assert!(version_cmp(&newest.label, "1.7.0-labs.1").is_gt());
}

#[test]
fn a_number_that_was_given_up_gets_the_real_one() {
    let offered = |list: &[Release], have: &str| Channels::from(list).update("stable", Some(have)).map(|r| r.label);
    let list = [release("1.8.0", false), release("1.7.0", false)];
    assert_eq!(offered(&list, "1.10.0").as_deref(), Some("1.8.0"));
    assert_eq!(offered(&list, "1.9.0").as_deref(), Some("1.8.0"));
    assert_eq!(offered(&list, "1.8.0"), None);
    assert_eq!(offered(&list, "1.8.1-labs.1"), None, "a test build of a later version stays");
    // Once there's a real one with that number, it's like any other.
    let list = [release("1.9.0", false), release("1.8.0", false)];
    assert_eq!(offered(&list, "1.9.0"), None);
}

#[test]
fn northstar_update_keeps_your_things() {
    let r = r2("northstar");
    let game = r.parent().unwrap();
    fs::write(game.join("ns_startup_args.txt"), "-mine").unwrap();
    fs::create_dir_all(r.join("mods/Northstar.Client/gone")).unwrap();
    fs::create_dir_all(r.join("mods/Mine")).unwrap();
    let z = zip(&[("NorthstarLauncher.exe", "x"), ("R2Northstar/Northstar.dll", "x"), ("ns_startup_args.txt", "-default"), ("R2Northstar/mods/Northstar.Client/mod.json", &mod_json("Northstar.Client", "1.31.16", false))]);
    crate::northstar::install_northstar(game, &z).unwrap();
    assert_eq!(crate::northstar::northstar_version(game).as_deref(), Some("1.31.16"));
    assert_eq!(fs::read_to_string(game.join("ns_startup_args.txt")).unwrap(), "-mine");
    assert!(r.join("mods/Mine").is_dir() && !r.join("mods/Northstar.Client/gone").exists());
}

#[test]
fn mending_northstar_keeps_what_you_wrote_into_its_settings() {
    let r = r2("mended");
    let game = r.parent().unwrap();
    let (host, script) = (game.join("R2Northstar/mods/Northstar.CustomServers/mod/cfg/autoexec_ns_server.cfg"), game.join("R2Northstar/mods/Northstar.CustomServers/mod/a.nut"));
    let zip = zip(&[("NorthstarLauncher.exe", "exe"), ("R2Northstar/Northstar.dll", "dll"), ("R2Northstar/mods/Northstar.CustomServers/mod/cfg/autoexec_ns_server.cfg", "theirs"), ("R2Northstar/mods/Northstar.CustomServers/mod/a.nut", "script")]);
    fs::create_dir_all(host.parent().unwrap()).unwrap();
    fs::write(&host, "ns_server_name mine").unwrap();
    fs::write(&script, "half").unwrap();
    crate::northstar::mend_northstar(game, &zip).unwrap();
    assert_eq!((fs::read_to_string(&host).unwrap().as_str(), fs::read_to_string(&script).unwrap().as_str()), ("ns_server_name mine", "script"));
    // One that a virus scanner emptied comes back.
    fs::write(&host, "").unwrap();
    crate::northstar::mend_northstar(game, &zip).unwrap();
    assert_eq!(fs::read_to_string(&host).unwrap(), "theirs");
}

#[test]
fn northstars_discord_status_stays_off_until_partyup_goes() {
    let r = r2("discord");
    let game = r.parent().unwrap();
    let (on, off) = (r.join("plugins/DiscordRPC.dll"), r.join("plugins/DiscordRPC.dll.off"));
    let update = |dll: &str| zip(&[("NorthstarLauncher.exe", "x"), ("R2Northstar/plugins/DiscordRPC.dll", dll), ("R2Northstar/mods/Northstar.Client/mod.json", &mod_json("Northstar.Client", "1.31.16", false))]);
    crate::northstar::install_northstar(game, &update("one")).unwrap();
    assert!(on.is_file() && !off.exists());
    fs::rename(&on, &off).unwrap(); // what PartyUp does
    crate::northstar::install_northstar(game, &update("two")).unwrap();
    assert!(!on.exists() && fs::read_to_string(&off).unwrap() == "two");
    crate::core::uninstall(&game.join("R2Northstar")).unwrap();
    assert!(!off.exists() && fs::read_to_string(&on).unwrap() == "two");
    crate::northstar::discord_back_on(&r);
    assert!(on.is_file());
}

#[test]
fn versions_sort_like_the_branch_guide_says() {
    let mut v = ["1.5.0-labs.10", "1.5.0", "1.5.0-labs.2", "1.6.0", "1.5.0-rc.1", "1.5.0-labs.1"];
    v.sort_by(|a, b| version_cmp(a, b));
    assert_eq!(v, ["1.5.0-labs.1", "1.5.0-labs.2", "1.5.0-labs.10", "1.5.0-rc.1", "1.5.0", "1.6.0"]);
}

#[test]
fn finds_the_mod_that_broke_the_game() {
    use crate::health::{broken_by, culprit, Broken, Health};
    let init = "[2026-12-24] [16:51:45] [NORTHSTAR] [info] UI CodeCallback UICodeCallback_UIInit called\n";
    let error = |vm: &str, file: &str, name: &str| {
        format!("[2026-12-24] [16:51:50] [SCRIPT {vm}] [error] COMPILE ERROR Undefined variable \"x\"\n[2026-12-24] [16:51:50] [SCRIPT {vm}] [error] {file} line [281] column [1]\n[2026-12-24] [16:51:50] [SCRIPT {vm}] [error] This can be caused by a broken mod, or incompatibilities between mods.\n[2026-12-24] [16:51:50] [SCRIPT {vm}] [error] {file} belongs to {name}\r\n")
    };
    let menus = |name: &str| Some(Broken { name: name.into(), menus: true });
    assert_eq!(broken_by(init), None);
    assert_eq!(broken_by(&error("UI", "ui/partyup_hub.nut", "PartyUp")), menus("PartyUp"));
    assert_eq!(broken_by(&format!("{init}{}", error("UI", "ui/x.gnut", "Some Mod"))), menus("Some Mod"));
    assert_eq!(broken_by(&format!("{}{init}", error("UI", "ui/partyup_hub.nut", "PartyUp"))), None, "the menus loaded after it");
    assert_eq!(broken_by(&error("CL", "cl_x.nut", "Some Mod")), Some(Broken { name: "Some Mod".into(), menus: false }));
    assert_eq!(broken_by("[SCRIPT UI] [error] COMPILE ERROR x\n"), None, "Northstar doesn't say whose it is");

    // The build that did it and older ones aren't offered; newer ones and other channels are.
    let held = |label: &str| held_back(label, Some("1.7.0-labs.5"));
    assert!(held("1.7.0-labs.5") && held("1.7.0-labs.4") && !held("1.7.0-labs.6") && !held("1.6.1") && !held_back("1.7.0-labs.5", None));

    // With files: only the newest log counts, and not after the mods changed.
    let r = r2("health");
    let game = r.parent().unwrap();
    install_zip(&game.join("R2Northstar"), &partyup_zip("1.7.0")).unwrap();
    fs::create_dir_all(r.join("logs")).unwrap();
    let mut health = Health::default();
    assert_eq!(health.check(&r), None);
    let write = |name: &str, text: &str, ahead: u64| {
        let f = fs::File::create(r.join("logs").join(name)).unwrap();
        std::io::Write::write_all(&mut &f, text.as_bytes()).unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(ahead)).unwrap();
    };
    write("nslog2026-12-24 16-51-31.txt", &error("UI", "ui/partyup_hub.nut", MOD_NAME), 10);
    let broken = health.check(&r).unwrap();
    assert_eq!(broken.name, MOD_NAME);
    let entries = crate::modman::installed(&r);
    assert!(culprit(&broken, &entries).is_some_and(|e| e.is_partyup()));
    write("nslog2026-12-24 17-00-00.txt", init, 20);
    assert_eq!(health.check(&r), None);
    write("nslog2026-12-24 18-00-00.txt", &error("UI", "ui/partyup_hub.nut", MOD_NAME), 30);
    assert!(health.check(&r).is_some());
    let mut open = fs::OpenOptions::new();
    open.write(cfg!(windows)).read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut open, 0x0200_0000); // or Windows doesn't open folders
    open.open(r.join("packages")).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(40)).unwrap();
    assert_eq!(health.check(&r), None, "something was installed since");
}

// ---------------------------------------------------------------- mods from files and links

fn found(files: &[(&str, &str)], file: &str, from: Option<(&str, &str, &str)>) -> Result<Found, String> {
    match look_in(&zip(files), file, from)? {
        InZip::Mod(f) => Ok(f),
        InZip::PartyUp => Err("PartyUp".into()),
    }
}

#[test]
fn a_mod_is_found_in_any_kind_of_zip() {
    let mine = mod_json("Me.Quiet Titans", "0.3.1", false);
    let manifest = r#"{"name":"Quiet_Titans","version_number":"0.3.2","dependencies":["Me-Lib-1.0.0"]}"#;
    // A Thunderstore package, under the name Thunderstore gives it and under any other.
    let whole = [("manifest.json", manifest), ("mods/Me.Quiet/mod.json", mine.as_str()), ("plugins/q.dll", "x")];
    let f = found(&whole, "You-Quiet-9.9.9 (2).zip", None).unwrap();
    assert_eq!((f.id.full().as_str(), f.plugin, f.needs.as_slice()), ("You-Quiet-9.9.9", true, &["Me-Lib-1.0.0".to_string()][..]));
    assert_eq!(found(&whole, "download.zip", None).unwrap().id.full(), "Me-Quiet_Titans-0.3.2");
    // The folder of a mod, a project's own zip, and only a mod.json.
    assert_eq!(found(&[("Quiet/mod.json", &mine), ("Quiet/mod/x.nut", "")], "quiet.zip", None).unwrap().id.full(), "Me-Quiet_Titans-0.3.1");
    let f = found(&[("quiet-1.2/README.md", ""), ("quiet-1.2/mods/Q/mod.json", &mine)], "x.zip", Some(("me-too", "quiet.titans", "v1.2"))).unwrap();
    assert_eq!((f.id.full().as_str(), f.title.as_str()), ("me_too-quiet_titans-0.3.1", "Me.Quiet Titans"));
    assert_eq!(found(&[("mod.json", r#"{"Name":"Plain"}"#)], "x.zip", Some(("a", "b", "v2.1-beta"))).unwrap().id.full(), "a-b-2.1.0");
    // Not a mod.
    let why = |files: &[(&str, &str)]| found(files, "x.zip", None).unwrap_err();
    assert!(why(&[("skin/a.dds", "x")]).contains("no Northstar mod"));
    assert!(why(&[("NorthstarLauncher.exe", "x"), ("R2Northstar/mods/Northstar.Client/mod.json", "{}")]).contains("Northstar itself"));
    assert!(why(&[("Titanfall2VRLauncher.exe", "x"), ("TF2VR/mods/A.Mod/mod.json", r#"{"Name":"A.Mod","Version":"1.0.0"}"#)]).contains("Northstar mod"));
    assert!(matches!(look_in(&partyup_zip("1.7.0"), "x.zip", None), Ok(InZip::PartyUp)));
    assert!(look_in(b"nope", "x.zip", None).is_err());
}

#[test]
fn a_mod_from_a_link_is_a_package_like_any_other() {
    let r = r2("fromlink");
    let source = Source { page: "https://github.com/me/quiet".into(), tag: "v1".into() };
    let bare = zip(&[("quiet-main/mod.json", &mod_json("Me.Quiet: Titans", "1.0.0", false)), ("quiet-main/mod/scripts/x.nut", "code"), ("notes.txt", "x")]);
    install_package(&r, &id("me-quiet-1.0.0"), &bare, true, Some(&source)).unwrap();
    let e = installed(&r).remove(0);
    assert_eq!((e.source.as_ref(), e.mods.len(), e.on()), (Some(&source), 1, true));
    assert!(e.dir.join("mods/Me.Quiet_ Titans/mod/scripts/x.nut").is_file() && !e.dir.join("notes.txt").exists());
    // Another copy of the same mod doesn't end with both of them off.
    fs::create_dir_all(r.join("mods/ByHand")).unwrap();
    fs::write(r.join("mods/ByHand/mod.json"), mod_json("Me.Quiet: Titans", "0.9.0", false)).unwrap();
    install_package(&r, &id("me-quiet-1.1.0"), &package("Me.Quiet: Titans", "1.1.0", false), true, Some(&source)).unwrap();
    assert_eq!((names(&r), doubled(&installed(&r))), (vec!["me-quiet-1.1.0".to_string()], vec![]));
    assert!(installed(&r).iter().find(|e| e.package.is_some()).unwrap().on());
}

// ---------------------------------------------------------------- mod profiles

fn on(r2: &Path) -> Vec<String> {
    installed(r2).iter().flat_map(|e| &e.mods).filter(|m| m.enabled).map(|m| m.info.name.clone()).collect()
}

fn flip(r2: &Path, name: &str, to: bool) {
    let e = installed(r2).into_iter().find(|e| e.mods.iter().any(|m| m.info.name == name)).unwrap();
    switch(r2, &e, to).unwrap();
}

#[test]
fn profiles_remember_which_mods_are_on() {
    use crate::profiles::{self, Profiles};
    let r = r2("profiles");
    for (n, m) in [("Me-One-1.0.0", "One"), ("Me-Two-1.0.0", "Two")] {
        install_package(&r, &id(n), &package(m, "1.0.0", false), true, None).unwrap();
    }
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true, None).unwrap();
    // A new one starts with nothing on, but PartyUp isn't part of it.
    profiles::make(&r, " Vanilla ", false).unwrap();
    assert_eq!((on(&r), Profiles::load(&r).now.as_str()), (vec!["PartyUp".to_string()], "Vanilla"));
    flip(&r, "Two", true);
    profiles::switch(&r, "Default").unwrap();
    assert_eq!(on(&r), ["One", "PartyUp", "Two"]);
    profiles::switch(&r, "Vanilla").unwrap();
    assert_eq!(on(&r), ["PartyUp", "Two"], "what was switched since is remembered");
    // A mod that was updated is still the same mod.
    install_package(&r, &id("Me-One-1.1.0"), &package("One", "1.1.0", false), true, None).unwrap();
    profiles::switch(&r, "Default").unwrap();
    assert_eq!(on(&r), ["One", "PartyUp", "Two"]);
    // Picked while the game was open.
    profiles::later(&r, "Vanilla").unwrap();
    assert_eq!((on(&r).len(), Profiles::load(&r).picked().to_string()), (3, "Vanilla".to_string()));
    assert_eq!(profiles::catch_up(&r).unwrap().as_deref(), Some("Vanilla"));
    assert_eq!(profiles::catch_up(&r).unwrap(), None);
    // A copy has the same ones on, and deleting the one you're on goes to another.
    profiles::make(&r, "Copy", true).unwrap();
    let before = on(&r);
    profiles::delete(&r, "Copy").unwrap();
    profiles::switch(&r, "Vanilla").unwrap();
    assert_eq!(on(&r), before);
    profiles::delete(&r, "Vanilla").unwrap();
    assert!(profiles::delete(&r, "Default").is_err(), "there's always one");
    assert!(profiles::switch(&r, "Vanilla").is_err());
    // Names.
    let p = Profiles::load(&r);
    assert!(p.refuses("default", None).is_some() && p.refuses(" ", None).is_some() && p.refuses(&"x".repeat(31), None).is_some());
    assert!(p.refuses("DEFAULT", Some("Default")).is_none());
    assert_eq!(p.free_name("Default"), "Default 2");
    // A damaged list counts as none, and nothing changes.
    fs::write(r.join("partyup-profiles.json"), "{ nope").unwrap();
    assert_eq!(Profiles::load(&r), Profiles::default());
}

// ---------------------------------------------------------------- moving in

#[test]
fn moving_in_copies_a_profile_as_it_was() {
    use crate::{movein, profiles::Profiles};
    let r = r2("movein");
    let data = r.parent().unwrap().join("r2modmanPlus-local/Titanfall2");
    let theirs = data.join("profiles/Friday/R2Northstar");
    let write = |p: &Path, text: &str| {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    let item = |name: &str, v: [u32; 3], on: bool| format!("- manifestVersion: 1\n  name: {name}\n  versionNumber:\n    major: {}\n    minor: {}\n    patch: {}\n  enabled: {on}\n", v[0], v[1], v[2]);
    write(&data.join("profiles/Friday/mods.yml"), &[item("northstar-Northstar", [1, 31, 16], true), item("Me-One", [1, 2, 0], true), item("Me-Off", [2, 0, 0], false), item("ZeroFoxtrotAlpha-PartyUp", [1, 7, 0], true)].concat());
    for (package, folder, name, version) in [("northstar-Northstar/1.31.16", "Northstar.Client", "Northstar.Client", "1.31.16"), ("Me-One/1.2.0", "One", "One", "1.2.0"), ("Me-Off/2.0.0", "Off", "Off", "2.0.0"), ("ZeroFoxtrotAlpha-PartyUp/1.7.0", "P", "PartyUp", "1.7.0")] {
        let at = data.join("cache").join(package);
        write(&at.join("manifest.json"), "{}");
        write(&at.join("mods").join(folder).join("mod.json"), &mod_json(name, version, false));
        if name != "Off" {
            write(&theirs.join("mods").join(folder).join("mod.json"), &mod_json(name, version, false));
        }
    }
    write(&theirs.join("mods/One/mod/cfg/mine.cfg"), "changed by you");
    write(&theirs.join("mods/Loose/mod.json"), &mod_json("Loose", "0.1.0", false));
    write(&theirs.join("mods/Old/mod.json.old"), &mod_json("Old", "0.2.0", false));
    write(&theirs.join("save_data/One/settings.json"), "1");
    fs::write(theirs.join("enabledmods.json"), r#"{"Version":1,"Loose":{"0.1.0":false},"One":{"1.2.0":true}}"#).unwrap();
    // Here: another version of One, PartyUp, and a mod of its own.
    install_package(&r, &id("Me-One-1.0.0"), &package("One", "1.0.0", false), true, None).unwrap();
    install_package(&r, &id("Me-Here-1.0.0"), &package("Here", "1.0.0", false), true, None).unwrap();
    install_package(&r, &id("ZeroFoxtrotAlpha-PartyUp-1.6.1"), &partyup("1.6.1", false), true, None).unwrap();

    let place = Place { manager: Some("r2modman".into()), name: "Friday".into(), r2: theirs.clone() };
    assert_eq!(movein::count(&place), 4);
    let before = (names(&r), enabled(&r));
    // Stopped halfway, nothing has changed.
    assert!(movein::move_in(&place, &r, &mut |done, _| done == 0).is_err());
    assert_eq!((names(&r), enabled(&r)), before);
    let moved = movein::move_in(&place, &r, &mut |_, _| true).unwrap();
    assert_eq!((moved.profile.as_str(), moved.mods, moved.partyup.as_deref()), ("Friday", 4, Some("1.7.0")));
    // The versions they had are the ones that are on. PartyUp is only here once.
    assert_eq!(names(&r), ["Me-Here-1.0.0", "Me-Off-2.0.0", "Me-One-1.0.0", "Me-One-1.2.0", "zerofoxtrotalpha-PartyUp-1.7.0"]);
    let live: Vec<(String, String)> = installed(&r).iter().flat_map(|e| &e.mods).filter(|m| m.enabled).map(|m| (m.info.name.clone(), m.info.version.clone())).collect();
    assert_eq!(live, [("One".to_string(), "1.2.0".to_string()), ("PartyUp".into(), "1.7.0".into())]);
    assert_eq!(fs::read_to_string(r.join("packages/Me-One-1.2.0/mods/One/mod/cfg/mine.cfg")).unwrap(), "changed by you");
    assert!(r.join("mods/Loose/mod.json").is_file() && r.join("mods/Old/mod.json").is_file() && r.join("save_data/One/settings.json").is_file());
    assert!(backup_dir(&r).join("ZeroFoxtrotAlpha-PartyUp-1.6.1").is_dir());
    // The way it was before is still there, and theirs is as it was.
    crate::profiles::switch(&r, "Default").unwrap();
    let live: Vec<(String, String)> = installed(&r).iter().flat_map(|e| &e.mods).filter(|m| m.enabled).map(|m| (m.info.name.clone(), m.info.version.clone())).collect();
    assert_eq!(live, [("Here".to_string(), "1.0.0".to_string()), ("One".into(), "1.0.0".into()), ("PartyUp".into(), "1.7.0".into())]);
    assert!(theirs.join("mods/Old/mod.json.old").is_file() && !theirs.join("partyup-profiles.json").exists());
    assert_eq!(Profiles::load(&r).list.len(), 2);
}
