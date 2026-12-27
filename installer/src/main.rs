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
//! For scripts: PartyUp-Manager.exe /install | /update | /uninstall | /finish | /zip "<package.zip>"
//! [/channel stable|beta|alpha|labs] [/path "<Titanfall 2 folder>"] [/quiet] [/manager].
//! /install and /update install the newest build on the channel (default: the one picked in the
//! manager, else stable). /finish only finishes an install that was cut off, which opening the
//! manager does too. /quiet shows
//! no windows; the exit code is 0 on success. The browser starts it with /link "ror2mm://..." for
//! Thunderstore's install button (see button.rs).
//!
//! /remove opens the page that takes PartyUp out again, which is what Windows' Installed Apps starts. With
//! /quiet it does that without a window: [/normal] puts Titanfall 2 back to how it came, [/forget] takes your
//! settings, too, and [/keep-manager] leaves the manager.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[macro_use]
mod text;

mod app;
mod button;
mod check;
mod core;
mod deps;
mod friends;
mod health;
mod http;
mod leave;
mod link;
mod modman;
mod movein;
mod northstar;
#[cfg(not(windows))]
mod outside;
#[cfg(windows)]
mod own;
/// The game and the manager look at the PC with the same code.
#[path = "../../plugin/src/pc.rs"]
#[allow(dead_code)]
mod pc;
mod prefix;
mod profiles;
mod proton;
mod repair;
mod servers;
#[cfg(not(windows))]
mod setup;
mod shared;
mod shortcuts;
mod sources;
mod steam;
mod swap;
mod sys;
#[cfg(test)]
mod tests;
mod theme;
mod thunderstore;

/// What Linux knows the manager by: its menu entry, its icon and its window.
pub const APP_ID: &str = "io.github.zerofoxtrotalpha.PartyUpManager";

use crate::core::*;
use crate::sys::message;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let _ = sys::own_file();
    // The part that asks Steam about friends (see friends.rs). Nothing else runs in that copy.
    if args.first().map(|a| a == "/friends").unwrap_or(false) {
        std::process::exit(friends::child_main());
    }
    // The part that asks the graphics card (see check.rs).
    if args.first().map(|a| a == "/pc").unwrap_or(false) {
        std::process::exit(check::child_main());
    }
    #[cfg(not(windows))]
    if let Some(code) = setup::command(&args) {
        std::process::exit(code);
    }
    // The part that passes Discord and Spotify on to the game (see outside.rs).
    #[cfg(not(windows))]
    if let [first, folder] = args.as_slice() {
        if first == outside::OUTSIDE {
            std::process::exit(!outside::serve(std::path::Path::new(folder)) as i32);
        }
    }
    if check::unsupported() {
        if args.iter().any(|a| a.eq_ignore_ascii_case("/quiet")) {
            eprintln!("{}", t!("main.not_on_this_processor_yet"));
        } else {
            message("PartyUp Manager", t!("main.not_on_this_processor_yet"), false);
        }
        std::process::exit(1);
    }
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")));
    let quiet = has("/quiet");
    let scripted = quiet || ["/install", "/update", "/uninstall", "/finish", "/zip"].iter().any(|f| has(f));
    // Opened from a download: it moves into its own place, and that one goes on from here.
    #[cfg(windows)]
    if let Some(home) = sys::own_file().ok().filter(|_| !scripted).and_then(|me| own::move_in(&me, has("/replace"))) {
        let mut cmd = std::process::Command::new(home);
        cmd.args(&args);
        if let (true, Ok(me)) = (has("/replace"), sys::own_file()) {
            // An update brought this file. What it replaced is next to it.
            let at = args.iter().position(|a| a.eq_ignore_ascii_case("/replace")).unwrap_or(0);
            cmd = std::process::Command::new(own::file());
            cmd.args(&args[..at]).arg("/replace").arg(me);
        }
        if sys::hidden(&mut cmd).spawn().is_ok() {
            return;
        }
    }
    // After a self-update the new manager is started with /replace <old exe>: delete the old one.
    let replaced = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/replace") || a.eq_ignore_ascii_case("-replace"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    cleanup_self_update(replaced);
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

    let game = match path_arg {
        Some(p) => Some(p).filter(|p| is_titanfall_dir(p)),
        None => game_dir(),
    };

    // ---- scripted use
    if quiet && has(leave::LEAVE) {
        let done = leave::quietly(&args, game.as_deref());
        if let Err(e) = &done {
            eprintln!("{}", in_full(e));
        }
        std::process::exit(done.is_err() as i32);
    }
    if scripted {
        let Some(dir) = game.clone() else {
            if !quiet {
                message(t!("main.titanfall_2_not_found"), t!("main.run_it_without_options"), true);
            }
            std::process::exit(3);
        };
        sys::kill(&[HELPER]);
        let result = if has("/finish") {
            finish_installs(&dir).map(|_| t!("main.every_install_is_finished").into())
        } else if has("/uninstall") {
            uninstall(&dir.join("R2Northstar"))
        } else if let Some(zip) = arg_after("/zip") {
            read_package_zip(std::path::Path::new(&zip)).and_then(|(data, label)| {
                install_zip(&dir.join("R2Northstar"), &data).map(|m| {
                    save_label(&label);
                    m
                })
            })
        } else {
            match fetch_releases() {
                Ok(list) => match Channels::from(&list).newest_on(&channel) {
                    Some(rel) => download(&rel, &mut |_, _| true).and_then(|zip| install_zip(&dir.join("R2Northstar"), &zip)).map(|m| {
                        save_label(&rel.label);
                        m
                    }),
                    None => Err(t!("main.no_build_on_github", channel)),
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
                Err(e) => message(t!("main.something_went_wrong"), &in_full(e), true),
            }
        } else if let Err(e) = &result {
            eprintln!("{}", in_full(e));
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    // ---- the manager window
    // Thunderstore's install button. The open window picks the link up.
    if let Some(link) = arg_after("/link") {
        button::leave(&link);
    }
    // Installed Apps: the window opens on that page, also one that's open already.
    if has(leave::LEAVE) {
        button::leave(leave::LEAVE);
    }
    // Opened twice: show the one that's there. After a self-update the old one is still closing.
    if !has("/replace") && sys::show_other_manager() {
        return;
    }
    // For the PartyUp Manager button in the game.
    if let Ok(me) = sys::own_file() {
        #[cfg(windows)]
        delete_soon(own::settle(&me).into_iter().collect());
        sys::set_setting("ManagerPath", &me.to_string_lossy());
        button::follow(&me);
    }
    if let Some(prefix) = game.as_deref().and_then(prefix::Prefix::of) {
        prefix.tell_game();
    }
    #[cfg(not(windows))]
    if let Some(game) = game.clone().filter(|_| !has(leave::LEAVE)) {
        std::thread::spawn(move || setup::outside(&game));
    }
    let auto_install = !has("/manager") && !has(leave::LEAVE) && sys::setting(leave::REMOVED).is_none() && match game.as_deref() {
            Some(g) => installed_version(&g.join("R2Northstar")).is_none() || northstar::northstar_version(g).is_none(),
            // It goes on by itself once the game is there.
            None => saved_label().is_none(),
        };

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("PartyUp Manager")
        .with_inner_size(app::saved_size().unwrap_or([1140.0, 740.0]))
        .with_min_inner_size(app::SMALLEST)
        .with_app_id(APP_ID)
        .with_fullscreen(sys::gaming_mode())
        // A test's window opens behind the game that's being tested at the same time.
        .with_active(sys::test_folder().is_none());
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../package/icon.png"))) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result = eframe::run_native("PartyUp Manager", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, game, auto_install)))));
    app::finish_watching();
    leave::last();
    if let Err(e) = result {
        let program = sys::own_file().ok().and_then(|f| Some(f.file_name()?.to_string_lossy().into_owned())).unwrap_or("PartyUp-Manager.exe".into());
        message(t!("main.no_window"), &t!("main.you_can_still_install", e, program), true);
    }
}
