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

/// A fresh R2Northstar folder.
fn r2(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("partyup-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("R2Northstar/mods")).unwrap();
    fs::create_dir_all(dir.join("R2Northstar/packages")).unwrap();
    dir.join("R2Northstar")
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
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true).unwrap();
    let entry = installed(&r).remove(0);
    assert!(entry.on());
    switch(&r, &entry, false).unwrap();
    install_package(&r, &id("Me-Pack-1.1.0"), &package("My Mod", "1.1.0", false), true).unwrap();
    assert_eq!(names(&r), ["Me-Pack-1.1.0"]);
    assert_eq!(enabled(&r)["My Mod"], serde_json::json!({ "1.1.0": false }));
    assert!(!r.join("partyup-staging").exists());
}

#[test]
fn a_failed_install_changes_nothing() {
    let r = r2("rollback");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true).unwrap();
    let before = enabled(&r);
    // Not a zip, not a mod, and a zip that breaks off halfway.
    let whole = package("My Mod", "2.0.0", false);
    for bad in [b"nope".to_vec(), zip(&[("manifest.json", "{}"), ("skin/a.dds", "x")]), whole[..whole.len() / 2].to_vec()] {
        assert!(install_package(&r, &id("Me-Pack-2.0.0"), &bad, true).is_err());
        assert_eq!((names(&r), enabled(&r)), (vec!["Me-Pack-1.0.0".to_string()], before.clone()));
        assert!(installed(&r)[0].on());
    }
    // The list can't be written: the old version goes back.
    fs::remove_file(r.join("enabledmods.json")).unwrap();
    fs::create_dir(r.join("enabledmods.json")).unwrap();
    assert!(install_package(&r, &id("Me-Pack-2.0.0"), &whole, true).is_err());
    assert_eq!(names(&r), ["Me-Pack-1.0.0"]);
}

#[test]
fn zips_cannot_write_outside_their_folder() {
    let r = r2("slip");
    let bad = zip(&[("mods/A/mod.json", &mod_json("Evil", "1.0.0", false)), ("../../../evil.txt", "x"), ("mods/../../../../evil2.txt", "x")]);
    install_package(&r, &id("Me-Evil-1.0.0"), &bad, true).unwrap();
    let root = r.parent().unwrap().parent().unwrap();
    assert!(!root.join("evil.txt").exists() && !root.join("evil2.txt").exists() && !r.join("evil.txt").exists() && !r.parent().unwrap().join("evil2.txt").exists());
}

#[test]
fn an_install_cut_off_midway_is_repaired_on_the_next_start() {
    let r = r2("cutoff");
    fs::create_dir_all(r.join("partyup-staging/old/Me-Pack-1.0.0/mods/A")).unwrap();
    fs::create_dir_all(r.join("partyup-staging/new")).unwrap();
    clean_up(&r);
    assert_eq!(names(&r), ["Me-Pack-1.0.0"]);
    assert!(!r.join("partyup-staging").exists());
}

#[test]
fn remove_and_undo() {
    let r = r2("undo");
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true).unwrap();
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
    install_package(&r, &id("Me-Pack-1.0.0"), &package("My Mod", "1.0.0", false), true).unwrap();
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
    install_package(&r, &id("Avalar-TF1_Airbase-1.0.3"), &package("Avalar.TF1.Airbase", "1.0.3", true), true).unwrap();
    install_package(&r, &id("Me-Maps-1.0.0"), &package("Maps", "1.0.0", true), true).unwrap();
    install_package(&r, &id("Me-Hud-1.0.0"), &package("Hud", "1.0.0", false), true).unwrap();
    let start = states_of(&installed(&r));
    let s = server(&[("Avalar.TF1.Airbase", "1.0.1")]);
    let c = catalog();

    let plan = Plan::new(&s, &installed(&r), Some(&c));
    assert!(matches!(&plan.mods[0].2, Some(Have::Get(p)) if p.id.version == "1.0.1"));
    assert_eq!(plan.switch_off, ["Maps"]);
    assert!(Plan::new(&s, &installed(&r), None).checking(), "without the catalog it can't say yet");

    // The server's version goes next to yours.
    install_package(&r, &id("Avalar-TF1_Airbase-1.0.1"), &package("Avalar.TF1.Airbase", "1.0.1", true), false).unwrap();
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
    install_package(&r, &id("Me-Maps-1.0.0"), &package("Maps", "1.0.0", true), true).unwrap();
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
    assert!(stray_copies(r.parent().unwrap()).is_empty(), "not mistaken for an old PartyUp");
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
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.6.1"), &partyup("1.6.1", false), true).unwrap();
    assert!(find(&r).is_none(), "too old to ask");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true).unwrap();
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

#[test]
fn a_request_expires_without_touching_a_newer_one() {
    let r = r2("expire");
    install_package(&r, &id("zerofoxtrotalpha-PartyUp-1.7.0"), &partyup("1.7.0", true), true).unwrap();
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
    install_zip(game, &partyup_zip("1.6.0")).unwrap();
    install_zip(game, &partyup_zip("1.6.1")).unwrap();
    assert_eq!((installed_version(game).as_deref(), backup_version(game).as_deref()), (Some("1.6.1"), Some("1.6.0")));
    // Something is in the way of the new backup.
    fs::write(r.join("partyup-backup-new"), "a file").unwrap();
    assert!(install_zip(game, &partyup_zip("1.7.0")).is_err());
    assert_eq!((installed_version(game).as_deref(), backup_version(game).as_deref()), (Some("1.6.1"), Some("1.6.0")));
    fs::remove_file(r.join("partyup-backup-new")).unwrap();
    install_zip(game, &partyup_zip("1.7.0")).unwrap();
    assert_eq!((installed_version(game).as_deref(), backup_version(game).as_deref()), (Some("1.7.0"), Some("1.6.1")));
    restore_backup(game).unwrap();
    assert_eq!((installed_version(game).as_deref(), backup_version(game).as_deref()), (Some("1.6.1"), Some("1.7.0")));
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
    install_zip(game, &zip_of("1.6.0")).unwrap();
    install_zip(game, &zip_of("1.6.1")).unwrap();
    assert_eq!((installed_version(game), backup_version(game)), (Some("1.6.1".into()), Some("1.6.0".into())));
    assert_eq!(restore_backup(game).unwrap(), "1.6.0");
    assert_eq!((installed_version(game), backup_version(game)), (Some("1.6.0".into()), Some("1.6.1".into())));
    assert!(install_zip(game, &package("Other", "1.0.0", false)).is_err());
    assert_eq!(installed_version(game), Some("1.6.0".into()));
    let e = installed(&r).remove(0);
    assert!(e.is_partyup() && e.plugin);
    uninstall(game).unwrap();
    assert!(installed_version(game).is_none() && backup_version(game).is_none());
}

#[test]
fn test_builds_keep_their_full_label() {
    let r = r2("labels");
    let game = r.parent().unwrap();
    let zip_of = |label: &str| {
        let v = label.split('-').next().unwrap();
        zip(&[("manifest.json", &format!(r#"{{"name":"PartyUp","version_number":"{v}"}}"#)), ("CHANGELOG.md", &format!("# Changelog\n\n## {label} (test)\n\n- text\n\n## 1.0.0\n")), ("mods/P/mod.json", &mod_json("PartyUp", v, false))])
    };
    let said = install_zip(game, &zip_of("1.7.0-labs.1")).unwrap();
    assert!(said.contains("1.7.0-labs.1"), "{said}");
    install_zip(game, &zip_of("1.7.0-labs.2")).unwrap();
    assert_eq!((installed_label(game).as_deref(), backup_label(game).as_deref()), (Some("1.7.0-labs.2"), Some("1.7.0-labs.1")));
    assert_eq!(installed_version(game).as_deref(), Some("1.7.0"), "Northstar's own name for it stays plain");
    assert_eq!(restore_backup(game).unwrap(), "1.7.0-labs.1");
    assert_eq!((installed_label(game).as_deref(), backup_label(game).as_deref()), (Some("1.7.0-labs.1"), Some("1.7.0-labs.2")));
    let file = game.join("p.zip");
    fs::write(&file, zip_of("1.6.2-beta.1")).unwrap();
    assert_eq!(read_package_zip(&file).unwrap().1, "1.6.2-beta.1");
}

fn release(label: &str, prerelease: bool) -> Release {
    Release { label: label.into(), version: label.into(), prerelease, zip_url: "zip".into(), ..Default::default() }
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
fn northstar_update_keeps_your_things() {
    let r = r2("northstar");
    let game = r.parent().unwrap();
    fs::write(game.join("ns_startup_args.txt"), "-mine").unwrap();
    fs::create_dir_all(r.join("mods/Northstar.Client/gone")).unwrap();
    fs::create_dir_all(r.join("mods/Mine")).unwrap();
    let z = zip(&[("NorthstarLauncher.exe", "x"), ("ns_startup_args.txt", "-default"), ("R2Northstar/mods/Northstar.Client/mod.json", &mod_json("Northstar.Client", "1.31.16", false))]);
    crate::northstar::install_northstar(game, &z).unwrap();
    assert_eq!(crate::northstar::northstar_version(game).as_deref(), Some("1.31.16"));
    assert_eq!(fs::read_to_string(game.join("ns_startup_args.txt")).unwrap(), "-mine");
    assert!(r.join("mods/Mine").is_dir() && !r.join("mods/Northstar.Client/gone").exists());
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
    crate::core::uninstall(game).unwrap();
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
    install_zip(game, &partyup_zip("1.7.0")).unwrap();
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
    fs::File::open(r.join("packages")).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(40)).unwrap();
    assert_eq!(health.check(&r), None, "something was installed since");
}
