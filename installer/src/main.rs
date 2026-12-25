//! PartyUp Manager: launches Titanfall 2 with Northstar, finds servers and gets your mods in sync
//! with them, manages mods from Thunderstore, and installs, updates and repairs Northstar and
//! PartyUp. One window; every slow thing runs in the background.
//!
//! PartyUp goes where Northstar loads packages from:
//! Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/.
//!
//! The manager isn't tied to a PartyUp version: it installs whatever you pick from GitHub (by
//! channel: stable, beta, alpha, labs, ...) or from a zip file, and it updates itself.
//!
//! Double-click: opens the manager. If Northstar or PartyUp isn't installed yet, it installs both
//! straight away (asking to close Titanfall 2 if it's open).
//!
//! For scripts: PartyUp-Manager.exe /install | /update | /uninstall | /zip "<package.zip>"
//! [/channel stable|beta|alpha|labs] [/path "<Titanfall 2 folder>"] [/quiet] [/manager].
//! /install and /update install the newest build on the channel (default: the one picked in the
//! manager, else stable). /quiet shows no windows; the exit code is 0 on success.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod core;
mod deps;
mod friends;
mod health;
mod http;
mod link;
mod modman;
mod northstar;
mod servers;
mod sys;
#[cfg(test)]
mod tests;
mod theme;
mod thunderstore;

use crate::core::*;
use crate::sys::message;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The part that asks Steam about friends (see friends.rs). Nothing else runs in that copy.
    if args.first().map(|a| a == "/friends").unwrap_or(false) {
        std::process::exit(friends::child_main());
    }
    // After a self-update the new manager is started with /replace <old exe>: delete the old one.
    let replaced = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/replace") || a.eq_ignore_ascii_case("-replace"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    cleanup_self_update(replaced);
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")));
    let quiet = has("/quiet");
    let path_arg = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/path") || a.eq_ignore_ascii_case("-path"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let arg_after = |flag: &str| {
        args.iter()
            .position(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")))
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let channel = arg_after("/channel").map(|c| c.to_ascii_lowercase()).unwrap_or_else(|| {
        if has("/alpha") {
            "alpha".into()
        } else if has("/beta") {
            "beta".into()
        } else {
            default_channel()
        }
    });

    let game = path_arg.or_else(saved_game_dir).or_else(find_titanfall).filter(|p| is_titanfall_dir(p));

    // ---- scripted use
    if quiet || has("/install") || has("/update") || has("/uninstall") || has("/zip") {
        let Some(dir) = game.clone() else {
            if !quiet {
                message("Titanfall 2 not found", "Run PartyUp-Manager.exe without options to choose the folder, or pass /path \"<Titanfall 2 folder>\".", true);
            }
            std::process::exit(3);
        };
        sys::kill(&["partyupsteam.exe"]);
        let result = if has("/uninstall") {
            uninstall(&dir)
        } else if let Some(zip) = arg_after("/zip") {
            read_package_zip(std::path::Path::new(&zip)).and_then(|(data, label)| {
                install_zip(&dir, &data).map(|m| {
                    save_label(&label);
                    m
                })
            })
        } else {
            match fetch_releases() {
                Ok(list) => match Channels::from(&list).newest_on(&channel) {
                    Some(rel) => download(&rel.zip_url, &mut |_, _| true).and_then(|zip| install_zip(&dir, &zip)).map(|m| {
                        save_label(&rel.label);
                        m
                    }),
                    None => Err(format!("No {channel} build found on GitHub.")),
                },
                Err(e) => Err(e),
            }
        };
        if result.is_ok() {
            save_game_dir(&dir);
        }
        if !quiet {
            match &result {
                Ok(done) => message("PartyUp Manager", done, false),
                Err(e) => message("Something went wrong", e, true),
            }
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    // ---- the manager window
    // Opened twice: show the one that's there. After a self-update the old one is still closing.
    if !has("/replace") && sys::show_other_manager() {
        return;
    }
    // For the PartyUp Manager button in the game.
    if let Ok(me) = std::env::current_exe() {
        sys::set_setting("ManagerPath", &me.to_string_lossy());
    }
    let auto_install = !has("/manager") && game.as_deref().map(|g| installed_version(g).is_none() || northstar::northstar_version(g).is_none()).unwrap_or(false);

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("PartyUp Manager")
        .with_inner_size(app::saved_size().unwrap_or([1140.0, 740.0]))
        .with_min_inner_size([960.0, 620.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../package/icon.png"))) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result = eframe::run_native("PartyUp Manager", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, game, auto_install)))));
    if let Err(e) = result {
        message("PartyUp Manager couldn't open its window", &format!("{e}\n\nYou can still install from a command prompt:\nPartyUp-Manager.exe /install"), true);
    }
}
