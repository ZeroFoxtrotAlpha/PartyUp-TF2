//! PartyUp Manager: install, update, repair and uninstall the PartyUp Northstar mod, check whether
//! this PC can host a private match, and make bug reports. One window, tabs, an activity log.
//!
//! FlightCore won't install mods that contain a plugin, so this puts PartyUp where Northstar
//! loads it: Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/.
//!
//! Double-click: opens the manager. If PartyUp is missing or older than the version built in,
//! it installs straight away in the window (asking to close Titanfall 2 if it's open).
//!
//! For scripts: PartyUp-Setup.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"]
//! [/beta] [/alpha] [/quiet] [/manager]. /update installs the newest GitHub release (/beta or /alpha
//! includes pre-releases; Labs builds are never picked). /quiet shows no windows; the exit code
//! is 0 on success. /manager opens the manager without installing.
#![windows_subsystem = "windows"]

mod app;
mod core;

use crate::core::*;
use std::path::PathBuf;

fn message(title: &str, text: &str, error: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, m) = (wide(title), wide(text));
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION }) };
}

fn main() {
    cleanup_self_update();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")));
    let quiet = has("/quiet");
    let path_arg = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/path") || a.eq_ignore_ascii_case("-path"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let bundled = match zip_version(PACKAGE_ZIP) {
        Ok(v) => v,
        Err(e) => {
            if !quiet {
                message("PartyUp Manager is damaged", &format!("{e}\n\nDownload it again from:\n{RELEASES_PAGE}"), true);
            }
            std::process::exit(2);
        }
    };

    let game = path_arg.or_else(saved_game_dir).or_else(find_titanfall).filter(|p| is_northstar_dir(p));

    // ---- scripted use
    if quiet || has("/install") || has("/update") || has("/uninstall") {
        let Some(dir) = game.clone() else {
            if !quiet {
                message("Titanfall 2 not found", "Run PartyUp-Setup.exe without options to choose the folder, or pass /path \"<Titanfall 2 folder>\".", true);
            }
            std::process::exit(3);
        };
        procs::kill(&["partyupsteam.exe"]);
        let result = if has("/uninstall") {
            uninstall(&dir)
        } else if has("/update") {
            match newest_online(has("/beta") || has("/alpha")) {
                Ok(Some(rel)) => download(&rel.zip_url).and_then(|zip| install_zip(&dir, &zip)).map(|m| {
                    save_label(&rel.label);
                    m
                }),
                Ok(None) => Err("No downloadable release found on GitHub.".into()),
                Err(e) => Err(e),
            }
        } else {
            install_zip(&dir, PACKAGE_ZIP).map(|m| {
                save_label(SETUP_LABEL);
                m
            })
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
    let installed = game.as_deref().and_then(installed_version);
    let auto_install = !has("/manager")
        && match &installed {
            None => true,
            Some(v) => version_cmp(v, &bundled).is_lt() || (version_cmp(v, &bundled).is_eq() && saved_label().as_deref() != Some(SETUP_LABEL)),
        };

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("PartyUp Manager")
        .with_inner_size([780.0, 600.0])
        .with_min_inner_size([620.0, 480.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../package/icon.png"))) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result = eframe::run_native("PartyUp Manager", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, game, auto_install)))));
    if let Err(e) = result {
        message("PartyUp Manager couldn't open its window", &format!("{e}\n\nYou can still install from a command prompt:\nPartyUp-Setup.exe /install"), true);
    }
}
