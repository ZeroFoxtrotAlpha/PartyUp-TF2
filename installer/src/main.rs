//! PartyUp-Setup: install, update or uninstall the PartyUp Northstar mod.
//!
//! FlightCore won't install mods that contain a plugin, so this puts PartyUp where Northstar
//! loads it: Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/.
//!
//! The manager window shows the Titanfall 2 folder, the installed version, whether the game is
//! running and whether a newer release is online, and offers:
//!   - Install / update (one click to the newest online release, or the version built into this setup)
//!   - Choose a version online (stable, beta, alpha), with its release notes
//!   - Launch Northstar
//!   - Tools: open the mod or log folder, restore the previous version, turn PartyUp back on in
//!     Northstar, change the Titanfall 2 folder, uninstall (optionally with saved settings)
//!   - Check My Network: can this PC host a private match (UPnP, CGNAT, double NAT, IPv6,
//!     Windows Firewall), with a one-click firewall fix
//!   - Labs: shows you're on a Labs playtest, sends a bug report zip, Leave Labs
//! Installing closes Titanfall 2 first if you say so, and keeps a backup of the old version that
//! is put back automatically if the install fails.
//!
//! Double-clicking installs right away when PartyUp is missing or older than the version built in
//! (Titanfall 2 is closed first if you say so), then opens the manager with an "installed" note.
//! /manager opens the manager without installing.
//!
//! For scripts: PartyUp-Setup.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]
//! /update installs the newest GitHub release (/beta or /alpha includes pre-releases). /quiet shows no windows;
//! the exit code is 0 on success.
#![windows_subsystem = "windows"]

use rfd::FileDialog;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const PACKAGE_ZIP: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/PartyUp.zip"));
const SETUP_LABEL: &str = env!("PARTYUP_LABEL");
const AUTHOR: &str = "zerofoxtrotalpha";
const MOD_NAME: &str = "PartyUp";
const TITANFALL_APPID: &str = "1237970";
const TITLE: &str = "PartyUp Manager";
const RELEASES_API: &str = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=30";
const RELEASES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases";
const SETTINGS_KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

fn main() {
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
                ui::message(ui::Icon::Error, "This setup is damaged", &format!("{e}\n\nDownload it again from:\n{RELEASES_PAGE}"));
            }
            std::process::exit(2);
        }
    };

    let mut game = path_arg.or_else(saved_game_dir).or_else(find_titanfall).filter(|p| is_northstar_dir(p));

    // ---- scripted use
    if quiet || has("/install") || has("/update") || has("/uninstall") {
        let Some(dir) = game.clone().or_else(|| if quiet { None } else { pick_game_folder(None) }) else {
            std::process::exit(3);
        };
        if quiet {
            procs::kill(&["partyupsteam.exe"]);
        } else if !close_game_if_running() {
            std::process::exit(4);
        }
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
        if !quiet {
            match &result {
                Ok(done) => ui::message(ui::Icon::Info, "Done", done),
                Err(e) => ui::message(ui::Icon::Error, "Something went wrong", e),
            }
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    // ---- double-click: just install
    // If PartyUp is missing or older than the version in this exe, install it straight away and
    // only then offer the manager. Already up to date (or newer): open the manager.
    let installed_now = game.as_deref().and_then(installed_version);
    let needs_install = match &installed_now {
        None => true,
        Some(v) => version_cmp(v, &bundled).is_lt() || (version_cmp(v, &bundled).is_eq() && saved_label().as_deref() != Some(SETUP_LABEL)),
    };
    let mut just_installed = false;
    if needs_install && !has("/manager") {
        if let Some(dir) = ensure_folder(&mut game) {
            just_installed = run_step(&mut game, dir, |d| install_zip(d, PACKAGE_ZIP).map(|m| (m, SETUP_LABEL.to_string())), false);
        }
    }

    // ---- the manager window
    // Look online for a newer release (a few seconds at most, so offline PCs aren't held up).
    let online = std::thread::spawn(|| fetch_releases_timeout(4));
    let mut online = online.join().ok();
    loop {
        let installed = game.as_deref().and_then(installed_version);
        let running = running_game_processes();
        let channels = online.as_ref().and_then(|r| r.as_ref().ok()).map(|r| Channels::from(r.as_slice()));
        let newest = channels.as_ref().and_then(|c| c.best_for(installed.as_deref(), saved_channel().as_deref()));
        let disabled = game.as_deref().map(|g| is_disabled(&g.join("R2Northstar"))).unwrap_or(false);

        let folder_text = match &game {
            Some(p) => p.display().to_string(),
            None => "Not found yet. Choose it under Tools.".to_string(),
        };
        let installed_text = match (&installed, saved_label()) {
            (Some(v), Some(label)) if label.starts_with(v.as_str()) => format!("PartyUp {label}"),
            (Some(v), _) => format!("PartyUp {v}"),
            (None, _) => "Not installed".to_string(),
        };
        let online_text = match (&online, &newest) {
            (_, Some(rel)) => format!("Update available: PartyUp {} ({})", rel.label, rel.channel()),
            (Some(Ok(_)), None) if installed.is_some() => "Up to date.".to_string(),
            (Some(Ok(_)), None) => "Online: nothing newer than this setup.".to_string(),
            _ => "Couldn't check online (offline?).".to_string(),
        };
        let mut banner = String::new();
        if std::mem::take(&mut just_installed) {
            banner = format!("\u{2705} PartyUp {SETUP_LABEL} is installed. Press Launch Northstar, then open PartyUp > Party in the lobby.\n\n");
        }
        let on_labs = installed.is_some() && saved_label().map(|l| l.to_ascii_lowercase().contains("labs")).unwrap_or(false);
        let mut content = format!("{banner}Titanfall 2 folder:\n{folder_text}\n\nInstalled: {installed_text}\n{online_text}\nThis setup contains: PartyUp {SETUP_LABEL}");
        if on_labs {
            content.push_str("\n\n\u{1f9ea} You're on the Labs playtest. Thanks for testing! Send a bug report after each session.");
        }
        if disabled {
            content.push_str("\n\n\u{26a0} PartyUp is turned off in Northstar. Use Tools to turn it on.");
        }
        if !running.is_empty() {
            content.push_str(&format!("\n\n\u{26a0} Running now: {}. It will be closed before changes are made.", running.join(", ")));
        }

        let mut buttons = Vec::new();
        if let Some(rel) = &newest {
            buttons.push((5, format!("Update to PartyUp {}\nDownloads the newest {} release and shows what's new.", rel.label, rel.channel())));
        }
        let bundled_label = match &installed {
            None => format!("Install PartyUp {SETUP_LABEL}\nThe version built into this setup."),
            Some(v) if version_cmp(v, &bundled).is_lt() => format!("Update to PartyUp {SETUP_LABEL}\nReplaces {v} with the version built into this setup."),
            Some(v) if version_cmp(v, &bundled).is_gt() => format!("Install PartyUp {SETUP_LABEL} (older)\nReplaces the newer {v} you have now."),
            Some(_) => format!("Repair PartyUp {SETUP_LABEL}\nReinstalls the files. Your settings and groups are kept."),
        };
        buttons.push((1, bundled_label));
        if installed.is_some() && game.as_deref().map(|g| g.join("NorthstarLauncher.exe").is_file()).unwrap_or(false) {
            buttons.push((6, "Launch Northstar\nStarts Titanfall 2 with Northstar and PartyUp.".to_string()));
        }
        buttons.push((7, "Check My Network\nCan this PC host a private match? UPnP, CGNAT, Windows Firewall.".to_string()));
        if on_labs {
            buttons.push((8, "Send a Labs bug report\nPacks your logs and versions into a zip on your Desktop.".to_string()));
            buttons.push((9, "Leave Labs\nGo back to the stable (or alpha) version.".to_string()));
        }
        buttons.push((2, "Choose a version online\nStable, beta, alpha or Labs from GitHub, with release notes.".to_string()));
        buttons.push((3, "Tools\nFolders and logs, restore previous version, change folder, uninstall.".to_string()));

        let title = if on_labs { "PartyUp Manager (Labs playtest)" } else { "PartyUp Manager: Steam parties for Northstar" };
        match ui::choose(title, &content, &buttons) {
            Some(7) => network_check_flow(),
            Some(8) => {
                if let Some(dir) = &game {
                    bug_report(dir, installed.as_deref());
                }
            }
            Some(9) => {
                let Some(dir) = ensure_folder(&mut game) else { continue };
                if online.as_ref().map(|r| r.is_err()).unwrap_or(true) {
                    online = ui::busy_cancel("Checking GitHub...", "Looking for PartyUp releases. Cancel to stop.", || fetch_releases_timeout(30));
                }
                match &online {
                    Some(Ok(list)) => {
                        let ch = Channels::from(list.as_slice());
                        let mut opts = Vec::new();
                        if let Some(s) = &ch.stable {
                            opts.push((1, format!("Go back to stable {}\nThe recommended version.", s.label)));
                        }
                        if let Some(a) = &ch.alpha {
                            opts.push((2, format!("Go to alpha {}\nNewest features outside Labs.", a.label)));
                        }
                        if opts.is_empty() {
                            ui::message(ui::Icon::Info, "Nothing to go back to", &format!("No stable or alpha release was found online.\n\n{RELEASES_PAGE}"));
                        } else {
                            let pick = match ui::choose("Leave Labs", "Your saved groups and settings are kept. Thanks for testing!", &opts) {
                                Some(1) => ch.stable.clone(),
                                Some(2) => ch.alpha.clone(),
                                _ => None,
                            };
                            if let Some(rel) = pick {
                                install_release(&mut game, dir, &rel);
                            }
                        }
                    }
                    Some(Err(e)) => ui::message(ui::Icon::Error, "Couldn't reach GitHub", &format!("{e}\n\n{RELEASES_PAGE}")),
                    None => {}
                }
            }
            Some(1) => {
                let Some(dir) = ensure_folder(&mut game) else { continue };
                run_with_retry(&mut game, dir, |d| install_zip(d, PACKAGE_ZIP).map(|m| (m, SETUP_LABEL.to_string())));
            }
            Some(5) => {
                let (Some(rel), Some(dir)) = (newest.clone(), ensure_folder(&mut game)) else { continue };
                install_release(&mut game, dir, &rel);
            }
            Some(2) => {
                let Some(dir) = ensure_folder(&mut game) else { continue };
                if online.as_ref().map(|r| r.is_err()).unwrap_or(true) {
                    online = ui::busy_cancel("Checking GitHub...", "Looking for PartyUp releases. Cancel to stop.", || fetch_releases_timeout(30));
                }
                match &online {
                    Some(Ok(list)) => {
                        let list = list.clone();
                        choose_online(&mut game, dir, installed.as_deref(), &list);
                    }
                    Some(Err(e)) => ui::message(ui::Icon::Error, "Couldn't check for updates", &format!("{e}\n\nYou can download releases yourself from:\n{RELEASES_PAGE}")),
                    None => {}
                }
            }
            Some(6) => {
                if let Some(dir) = &game {
                    launch_northstar(dir);
                    return;
                }
            }
            Some(3) => tools(&mut game, installed.as_deref(), disabled),
            _ => return,
        }
    }
}

/// The Tools page.
fn tools(game: &mut Option<PathBuf>, installed: Option<&str>, disabled: bool) {
    let backup = game.as_deref().and_then(backup_version);
    let strays = game.as_deref().map(stray_copies).unwrap_or_default();
    let mut buttons = Vec::new();
    if game.is_some() {
        if installed.is_some() {
            buttons.push((1, "Open the PartyUp folder\nWhere the mod is installed.".to_string()));
        }
        buttons.push((2, "Open Northstar's logs\nFor bug reports: send the newest log.".to_string()));
    }
    if disabled {
        buttons.push((3, "Turn PartyUp on in Northstar\nIt's installed but switched off in your mod list.".to_string()));
    }
    if let Some(v) = &backup {
        buttons.push((4, format!("Restore the previous version ({v})\nSwaps back to the version you had before the last update.")));
    }
    if !strays.is_empty() {
        buttons.push((5, format!("Remove {} old or duplicate copie{}\nOld PartyUp copies in R2Northstar\\mods can load twice.", strays.len(), if strays.len() == 1 { "" } else { "s" })));
    }
    if !firewall_rule_exists() {
        buttons.push((8, "Allow hosting through Windows Firewall\nAdds one rule for UDP 37015 (admin prompt).".to_string()));
    }
    if game.is_some() && installed.is_some() {
        buttons.push((9, "Make a bug report\nYour logs, versions and a network check in a zip on your Desktop.".to_string()));
    }
    buttons.push((6, "Change Titanfall 2 folder\nPick the folder that contains NorthstarLauncher.exe.".to_string()));
    if installed.is_some() || !strays.is_empty() {
        buttons.push((7, "Uninstall PartyUp\nRemoves every installed version.".to_string()));
    }
    let Some(choice) = ui::choose("Tools", "", &buttons) else { return };
    let dir = game.clone();
    match (choice, dir) {
        (1, Some(d)) => {
            if let Some(p) = installed_packages(&d.join("R2Northstar").join("packages")).into_iter().next() {
                open_folder(&p);
            }
        }
        (2, Some(d)) => open_folder(&d.join("R2Northstar").join("logs")),
        (3, Some(d)) => match set_enabled(&d.join("R2Northstar"), installed) {
            Ok(()) => ui::message(ui::Icon::Info, "Done", "PartyUp is turned on. Restart Titanfall 2 if it's open."),
            Err(e) => ui::message(ui::Icon::Error, "Something went wrong", &e),
        },
        (4, Some(d)) => {
            if ui::confirm("Restore the previous version?", &format!("Puts back PartyUp {} and keeps the current one as the backup.", backup.unwrap_or_default()), "Restore") {
                run_with_retry(game, d, |g| restore_backup(g).map(|v| (format!("PartyUp {v} is back."), v)));
            }
        }
        (5, Some(d)) => {
            if close_game_if_running() {
                let removed = strays.iter().filter(|p| fs::remove_dir_all(p).is_ok()).count();
                ui::message(ui::Icon::Info, "Done", &format!("Removed {removed} of {}.", strays.len()));
                let _ = d;
            }
        }
        (8, _) => {
            add_firewall_rule();
            std::thread::sleep(std::time::Duration::from_secs(3));
            if firewall_rule_exists() {
                ui::message(ui::Icon::Info, "Done", "Windows Firewall now lets players reach your private match on UDP 37015.");
            }
        }
        (9, Some(d)) => bug_report(&d, installed),
        (6, _) => {
            if let Some(p) = pick_game_folder(game.as_deref()) {
                save_game_dir(&p);
                *game = Some(p);
            }
        }
        (7, Some(d)) => {
            let buttons = [
                (1, "Uninstall, keep my settings\nSaved groups, recent players and settings stay for next time.".to_string()),
                (2, "Uninstall and remove my settings\nAlso deletes %APPDATA%\\PartyUp.".to_string()),
            ];
            let Some(how) = ui::choose("Uninstall PartyUp?", &format!("This removes PartyUp from:\n{}", d.display()), &buttons) else { return };
            run_with_retry(game, d, move |g| {
                let msg = uninstall(g)?;
                if how == 2 {
                    if let Some(appdata) = std::env::var_os("APPDATA") {
                        let _ = fs::remove_dir_all(PathBuf::from(appdata).join("PartyUp"));
                    }
                }
                Ok((msg, String::new()))
            });
        }
        _ => {}
    }
}

/// Returns the game folder, asking for it if it isn't known yet.
fn ensure_folder(game: &mut Option<PathBuf>) -> Option<PathBuf> {
    if game.is_none() {
        if let Some(p) = pick_game_folder(None) {
            save_game_dir(&p);
            *game = Some(p);
        }
    }
    game.clone()
}

/// Runs an install/uninstall step, closing the game first and offering Try Again or another
/// folder if it fails. The step returns the message to show and the version label to remember.
fn run_with_retry(game: &mut Option<PathBuf>, dir: PathBuf, step: impl Fn(&Path) -> Result<(String, String), String> + Sync) {
    run_step(game, dir, step, true);
}

/// Like run_with_retry; `announce` false skips the "Done" message. True if it worked.
fn run_step(game: &mut Option<PathBuf>, mut dir: PathBuf, step: impl Fn(&Path) -> Result<(String, String), String> + Sync, announce: bool) -> bool {
    loop {
        if !close_game_if_running() {
            return false;
        }
        match ui::busy("Working...", "Installing PartyUp files.", || step(&dir)) {
            Ok((done, label)) => {
                save_game_dir(&dir);
                save_label(&label);
                *game = Some(dir);
                if announce {
                    ui::message(ui::Icon::Info, "Done", &done);
                }
                return true;
            }
            Err(e) => {
                let text = format!(
                    "{e}\n\nFolder: {}\n\nIf this is the wrong folder, choose the right one.",
                    dir.display()
                );
                let buttons = [
                    (1, "Try again".to_string()),
                    (2, "Choose another folder".to_string()),
                ];
                match ui::choose("That didn't work", &text, &buttons) {
                    Some(1) => continue,
                    Some(2) => match pick_game_folder(Some(&dir)) {
                        Some(p) => dir = p,
                        None => return false,
                    },
                    _ => return false,
                }
            }
        }
    }
}

/// Picks a stable, beta or alpha release from the list.
fn choose_online(game: &mut Option<PathBuf>, dir: PathBuf, installed: Option<&str>, releases: &[Release]) {
    let ch = Channels::from(releases);
    let mut text = format!("Installed: {}\n", installed.map(|v| format!("PartyUp {v}")).unwrap_or_else(|| "not installed".into()));
    let mut buttons = Vec::new();
    for (id, rel, what) in [
        (1, &ch.stable, "the recommended version"),
        (2, &ch.beta, "testing; may have bugs"),
        (3, &ch.alpha, "newest features, least tested"),
        (4, &ch.labs, "invited playtest of one experimental feature"),
    ] {
        if let Some(r) = rel {
            text.push_str(&format!("Newest {}: {}\n", r.channel(), r.label));
            let same = installed.map(|v| version_cmp(&r.version, v).is_eq()).unwrap_or(false);
            buttons.push((id, format!("{} {} {}\n{} ({what})", if same { "Reinstall" } else { "Install" }, r.channel(), r.label, r.name)));
        }
    }
    if buttons.is_empty() {
        ui::message(ui::Icon::Info, "No releases found", &format!("Couldn't find a downloadable PartyUp release.\n\n{RELEASES_PAGE}"));
        return;
    }
    let pick = match ui::choose("Choose a version", &text, &buttons) {
        Some(1) => ch.stable,
        Some(2) => ch.beta,
        Some(3) => ch.alpha,
        Some(4) => ch.labs,
        _ => None,
    };
    if let Some(release) = pick {
        install_release(game, dir, &release);
    }
}

/// Shows the release notes, then downloads and installs the release.
fn install_release(game: &mut Option<PathBuf>, dir: PathBuf, release: &Release) {
    let notes = plain_notes(&release.notes, 1400);
    let text = if notes.is_empty() { release.name.clone() } else { notes };
    if !ui::confirm(&format!("Install PartyUp {}?", release.label), &text, &format!("Download and install {}", release.label)) {
        return;
    }
    let url = release.zip_url.clone();
    let data = match ui::busy_cancel("Downloading...", &format!("PartyUp {} from GitHub. Cancel to stop.", release.label), move || download(&url)) {
        None => return,
        Some(Ok(d)) => d,
        Some(Err(e)) => {
            ui::message(ui::Icon::Error, "Download failed", &format!("{e}\n\nYou can download it yourself from:\n{RELEASES_PAGE}"));
            return;
        }
    };
    let label = release.label.clone();
    run_with_retry(game, dir, move |d| install_zip(d, &data).map(|m| (m, label.clone())));
}

/// Release notes from GitHub markdown, as short plain text.
fn plain_notes(md: &str, max: usize) -> String {
    let mut out = String::new();
    for line in md.lines() {
        let mut l = line.trim().trim_start_matches('#').trim_start_matches('>').trim().replace("**", "").replace('`', "");
        if l.starts_with("- ") || l.starts_with("* ") {
            l = format!("\u{2022} {}", &l[2..]);
        }
        if l.starts_with("![") || l.starts_with("<") {
            continue;
        }
        // [text](link) -> text
        while let (Some(a), Some(b)) = (l.find("]("), l.find('[')) {
            let Some(c) = l[a..].find(')') else { break };
            if b > a {
                break;
            }
            l = format!("{}{}{}", &l[..b], &l[b + 1..a], &l[a + c + 1..]);
        }
        if l.is_empty() && out.ends_with("\n\n") {
            continue;
        }
        out.push_str(&l);
        out.push('\n');
        if out.chars().count() > max {
            let cut: String = out.chars().take(max).collect();
            return format!("{}...\n\nFull notes: {RELEASES_PAGE}", cut.trim_end());
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------- Check My Network

const FIREWALL_RULE: &str = "PartyUp Northstar hosting (UDP 37015)";

fn network_check_flow() {
    let Some(lines) = ui::busy_cancel("Checking your network...", "UPnP, your internet address, IPv6 and Windows Firewall. Up to 10 seconds. Cancel to stop.", network_check) else { return };
    let firewall_ok = lines.iter().any(|l| l.starts_with("Windows Firewall: allowed"));
    let text = lines.join("\n");
    let mut buttons = Vec::new();
    if !firewall_ok {
        buttons.push((1, "Allow hosting through Windows Firewall\nAdds one rule for UDP 37015. Windows asks for admin permission.".to_string()));
    }
    buttons.push((2, "Copy the result\nPaste it into the Labs chat or a GitHub issue.".to_string()));
    match ui::choose("Can I host?", &text, &buttons) {
        Some(1) => {
            add_firewall_rule();
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if firewall_rule_exists() {
                    ui::message(ui::Icon::Info, "Done", "Windows Firewall now lets players reach your private match on UDP 37015.");
                    return;
                }
            }
            ui::message(ui::Icon::Error, "The firewall rule wasn't added", "Windows didn't add the rule (the admin prompt may have been declined). You can try again from Check My Network.");
        }
        Some(2) => copy_to_clipboard(&text),
        _ => {}
    }
}

fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

fn firewall_rule_exists() -> bool {
    let out = hidden(&mut std::process::Command::new("netsh").args(["advfirewall", "firewall", "show", "rule", &format!("name={FIREWALL_RULE}")])).output();
    match out {
        Ok(o) => o.status.success() && String::from_utf8_lossy(&o.stdout).contains("37015"),
        Err(_) => false,
    }
}

/// Adds the inbound rule through an admin prompt (UAC).
fn add_firewall_rule() {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let verb = wide("runas");
    let file = wide("netsh.exe");
    let params = wide(&format!("advfirewall firewall add rule name=\"{FIREWALL_RULE}\" dir=in action=allow protocol=UDP localport=37015"));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_HIDE) };
}

fn copy_to_clipboard(text: &str) {
    use std::io::Write;
    if let Ok(mut child) = hidden(&mut std::process::Command::new("clip")).stdin(std::process::Stdio::piped()).spawn() {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

fn local_ipv4() -> Option<std::net::Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

fn network_check() -> Vec<String> {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Duration;
    let text = |url: &str| http_get_timeout(url, "text/plain", 6).ok().map(|b| String::from_utf8_lossy(&b).trim().to_string());
    // The slow lookups run side by side.
    let ipv4_job = std::thread::spawn(move || text("https://api.ipify.org").and_then(|t| t.parse::<Ipv4Addr>().ok()));
    let ipv6_job = std::thread::spawn(move || text("https://api6.ipify.org").filter(|t| t.contains(':')));
    let firewall_job = std::thread::spawn(firewall_rule_exists);
    let mut lines = Vec::new();
    let local = local_ipv4();
    lines.push(format!("This PC: {}", local.map(|i| i.to_string()).unwrap_or_else(|| "not found (are you online?)".into())));
    let public = ipv4_job.join().ok().flatten();
    lines.push(format!("Public IPv4: {}", public.map(|i| i.to_string()).unwrap_or_else(|| "couldn't check".into())));

    let gw = igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(4)), ..Default::default() }).ok();
    let mut wan: Option<Ipv4Addr> = None;
    let mut mapped = false;
    match &gw {
        Some(gw) => {
            match gw.get_external_ip() {
                Ok(IpAddr::V4(ip)) => {
                    wan = Some(ip);
                    lines.push(format!("Router (UPnP): found, internet address {ip}"));
                }
                _ => lines.push("Router (UPnP): found, but it didn't give its address".into()),
            }
            if let Some(l) = local {
                match gw.add_port(igd_next::PortMappingProtocol::UDP, 37015, SocketAddr::new(IpAddr::V4(l), 37015), 60, "PartyUp network check") {
                    Ok(()) => {
                        mapped = true;
                        let _ = gw.remove_port(igd_next::PortMappingProtocol::UDP, 37015);
                        lines.push("UPnP port test: the router opened UDP 37015 (closed it again)".into());
                    }
                    Err(e) => lines.push(format!("UPnP port test: the router refused ({e})")),
                }
            }
        }
        None => lines.push("Router (UPnP): no answer (UPnP is off or unsupported)".into()),
    }
    let ipv6 = ipv6_job.join().ok().flatten();
    lines.push(format!("Public IPv6: {}", if ipv6.is_some() { "yes" } else { "no" }));
    let firewall = firewall_job.join().unwrap_or(false);
    lines.push(format!(
        "Windows Firewall: {}",
        if firewall { "allowed (PartyUp rule for UDP 37015)" } else { "no PartyUp rule yet (Windows may block players when you host)" }
    ));

    let cgnat = wan.map(|w| { let o = w.octets(); o[0] == 100 && (64..=127).contains(&o[1]) }).unwrap_or(false);
    let double_nat = wan.map(|w| (w.is_private() || w.is_link_local()) && !cgnat).unwrap_or(false);
    lines.push(String::new());
    let relay = "Host Private Match will use the Steam relay instead (no port forwarding; loadouts reset).";
    lines.push(if public.is_none() && gw.is_none() {
        "RESULT: couldn't reach the internet, so nothing could be checked.".to_string()
    } else if cgnat {
        format!("RESULT: CGNAT. Your provider shares one public address, so UPnP and port forwarding can't work. {relay}")
    } else if double_nat {
        format!("RESULT: double NAT (another router in front of yours). Put the modem in bridge mode, or: {relay}")
    } else if mapped {
        "RESULT: GOOD. UPnP works: Host Private Match opens the port for you, with normal sign-in and saved loadouts.".to_string()
    } else if gw.is_some() {
        format!("RESULT: UPnP is on but refused the port. Forward UDP 37015 by hand, or: {relay}")
    } else {
        format!("RESULT: no UPnP. Turn UPnP on in your router or forward UDP 37015 by hand. Otherwise: {relay}")
    });
    lines
}

// ---------------------------------------------------------------- Labs bug report

fn desktop_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    for d in [home.join("Desktop"), home.join("OneDrive").join("Desktop")] {
        if d.is_dir() {
            return d;
        }
    }
    home
}

fn bug_report(game: &Path, installed: Option<&str>) {
    if !ui::confirm(
        "Send a Labs bug report?",
        "This makes a zip on your Desktop with:\n\u{2022} your two newest Northstar logs (they include your Steam name)\n\u{2022} your Northstar mod list\n\u{2022} PartyUp versions and a network check\n\nNothing is uploaded. Send the zip to the PartyUp dev (Discord or a GitHub issue).",
        "Make the bug report",
    ) {
        return;
    }
    let game = game.to_path_buf();
    let installed = installed.map(str::to_string);
    let Some(result) = ui::busy_cancel("Making the bug report...", "Collecting logs and running a network check. Cancel to stop.", move || make_bug_report(&game, installed.as_deref())) else { return };
    match result {
        Ok(path) => {
            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
            ui::message(ui::Icon::Info, "Bug report ready", &format!("Saved to:\n{}\n\nSend it with a short note on what you were doing when it went wrong.", path.display()));
        }
        Err(e) => ui::message(ui::Icon::Error, "Couldn't make the bug report", &e),
    }
}

fn make_bug_report(game: &Path, installed: Option<&str>) -> Result<PathBuf, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = desktop_dir().join(format!("PartyUp-bug-report-{stamp}.zip"));
    let file = fs::File::create(&path).map_err(|e| format!("Can't create {}: {e}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let northstar = game.join("R2Northstar");
    let mut report = String::new();
    report.push_str(&format!("PartyUp Manager {SETUP_LABEL}\n"));
    report.push_str(&format!("Installed: {} (label {})\n", installed.unwrap_or("none"), saved_label().unwrap_or_default()));
    report.push_str(&format!("Game folder: {}\n", game.display()));
    report.push_str(&format!("Running: {}\n", running_game_processes().join(", ")));
    report.push_str(&format!("PartyUp disabled in Northstar: {}\n", is_disabled(&northstar)));
    report.push_str(&format!("Old copies in mods: {}\n", stray_copies(game).len()));
    if let Ok(o) = hidden(&mut std::process::Command::new("cmd").args(["/c", "ver"])).output() {
        report.push_str(&format!("Windows: {}\n", String::from_utf8_lossy(&o.stdout).trim()));
    }
    report.push_str("\nNetwork check:\n");
    for l in network_check() {
        report.push_str(&format!("  {l}\n"));
    }
    zip.start_file("report.txt", opts).map_err(|e| e.to_string())?;
    zip.write_all(report.as_bytes()).map_err(|e| e.to_string())?;

    if let Ok(text) = fs::read(northstar.join("enabledmods.json")) {
        zip.start_file("enabledmods.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(&text).map_err(|e| e.to_string())?;
    }
    let mut logs: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(northstar.join("logs"))
        .map(|d| d.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect())
        .unwrap_or_default();
    logs.retain(|(_, p)| p.extension().map(|x| x == "txt" || x == "log").unwrap_or(false));
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, log) in logs.into_iter().take(2) {
        if let Ok(data) = fs::read(&log) {
            zip.start_file(format!("logs/{}", log.file_name().unwrap_or_default().to_string_lossy()), opts).map_err(|e| e.to_string())?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(path)
}

// ---------------------------------------------------------------- GitHub releases

#[derive(Clone)]
struct Release {
    name: String,
    label: String, // tag as shown, e.g. "1.1.1-beta"
    version: String,
    prerelease: bool,
    zip_url: String,
    notes: String,
}

impl Release {
    fn is_alpha(&self) -> bool {
        self.label.to_ascii_lowercase().contains("alpha")
    }
    fn is_labs(&self) -> bool {
        self.label.to_ascii_lowercase().contains("labs")
    }
    fn channel(&self) -> &'static str {
        if !self.prerelease {
            "stable"
        } else if self.is_labs() {
            "labs"
        } else if self.is_alpha() {
            "alpha"
        } else {
            "beta"
        }
    }
}

/// The newest release of each channel. Pre-releases only count if they're newer than stable:
/// tags with "alpha" are the alpha channel, other pre-releases are beta.
struct Channels {
    stable: Option<Release>,
    beta: Option<Release>,
    alpha: Option<Release>,
    /// Labs playtests: only shown under "Choose a version online", only offered as an update to labs users.
    labs: Option<Release>,
}

impl Channels {
    fn from(releases: &[Release]) -> Self {
        let stable = releases.iter().find(|r| !r.prerelease).cloned();
        let newer = |r: &&Release| stable.as_ref().map(|s| version_cmp(&r.version, &s.version).is_gt()).unwrap_or(true);
        let beta = releases.iter().find(|r| r.prerelease && !r.is_alpha() && !r.is_labs()).filter(newer).cloned();
        let alpha = releases.iter().find(|r| r.prerelease && r.is_alpha() && !r.is_labs()).filter(newer).cloned();
        let labs = releases.iter().find(|r| r.prerelease && r.is_labs()).cloned();
        Channels { stable, beta, alpha, labs }
    }

    /// A newer release on the channel you're on (stable unless you installed a beta or alpha).
    fn best_for(&self, installed: Option<&str>, label: Option<&str>) -> Option<Release> {
        let have = installed?;
        let label = label.unwrap_or("").to_ascii_lowercase();
        let mut options = vec![&self.stable];
        if label.contains("beta") || label.contains("alpha") {
            options.push(&self.beta);
        }
        if label.contains("alpha") {
            options.push(&self.alpha);
        }
        if label.contains("labs") {
            options.push(&self.labs);
        }
        options
            .into_iter()
            .flatten()
            .filter(|r| version_cmp(&r.version, have).is_gt())
            .max_by(|a, b| version_cmp(&a.version, &b.version))
            .cloned()
    }
}

/// Downloadable releases, newest version first.
fn fetch_releases() -> Result<Vec<Release>, String> {
    fetch_releases_timeout(60)
}

fn fetch_releases_timeout(secs: u64) -> Result<Vec<Release>, String> {
    let body = http_get_timeout(RELEASES_API, "application/vnd.github+json", secs)?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("GitHub sent something unexpected ({e})."))?;
    let mut out = Vec::new();
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
        let zip = r["assets"].as_array().and_then(|assets| {
            assets.iter().find(|a| {
                let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
                n.starts_with("partyup-") && n.ends_with(".zip")
            })
        });
        let Some(zip) = zip else { continue };
        out.push(Release {
            name: r["name"].as_str().unwrap_or(&tag).to_string(),
            label: tag.clone(),
            version: tag,
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            zip_url: zip["browser_download_url"].as_str().unwrap_or("").to_string(),
            notes: r["body"].as_str().unwrap_or("").to_string(),
        });
    }
    out.retain(|r| !r.zip_url.is_empty());
    out.sort_by(|a, b| version_cmp(&b.version, &a.version));
    Ok(out)
}

fn newest_online(include_beta: bool) -> Result<Option<Release>, String> {
    Ok(fetch_releases()?.into_iter().find(|r| !r.is_labs() && (include_beta || !r.prerelease)))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let data = http_get(url, "application/octet-stream")?;
    zip_version(&data).map_err(|e| format!("The downloaded file isn't a PartyUp package ({e})."))?;
    Ok(data)
}

fn http_get(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    http_get_timeout(url, accept, 120)
}

fn http_get_timeout(url: &str, accept: &str, secs: u64) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "PartyUp-Setup")
        .set("Accept", accept)
        .timeout(std::time::Duration::from_secs(secs))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("GitHub answered with error {code}."),
            other => format!("Couldn't reach GitHub ({other})."),
        })?;
    let mut data = Vec::new();
    resp.into_reader().take(100 * 1024 * 1024).read_to_end(&mut data).map_err(|e| format!("Download failed ({e})."))?;
    Ok(data)
}

/// Compares "1.2.3" style versions; anything after '-' (e.g. "-beta") sorts before the plain version.
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match v.split_once('-') {
            Some((c, _)) => (c, true),
            None => (v, false),
        };
        (core.split('.').map(|n| n.trim().parse().unwrap_or(0)).collect(), pre)
    }
    let (mut pa, prea) = parts(a);
    let (mut pb, preb) = parts(b);
    let len = pa.len().max(pb.len()).max(3);
    pa.resize(len, 0);
    pb.resize(len, 0);
    pa.cmp(&pb).then(preb.cmp(&prea))
}

// ---------------------------------------------------------------- finding the game

fn is_northstar_dir(p: &Path) -> bool {
    p.join("R2Northstar").is_dir()
}

/// Asks for the Titanfall 2 folder until it holds a Northstar install, or the user cancels.
fn pick_game_folder(start: Option<&Path>) -> Option<PathBuf> {
    loop {
        let mut dialog = FileDialog::new().set_title("Select your Titanfall 2 folder (the one with NorthstarLauncher.exe)");
        if let Some(dir) = start.filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        let picked = dialog.pick_folder()?;
        // Accept the R2Northstar folder itself too.
        let game = if picked.file_name().map(|n| n.eq_ignore_ascii_case("R2Northstar")).unwrap_or(false) {
            picked.parent().map(Path::to_path_buf).unwrap_or(picked)
        } else {
            picked
        };
        if is_northstar_dir(&game) {
            return Some(game);
        }
        let again = ui::choose(
            "Northstar isn't in that folder",
            &format!("{}\n\nPick the Titanfall 2 folder that contains NorthstarLauncher.exe and the R2Northstar folder.", game.display()),
            &[(1, "Choose again".to_string())],
        );
        if again != Some(1) {
            return None;
        }
    }
}

fn saved_game_dir() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    let path: String = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("GamePath").ok()?;
    Some(PathBuf::from(path))
}

fn save_game_dir(dir: &Path) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("GamePath", &dir.display().to_string());
    }
}

/// The label of the last version installed by this manager, e.g. "1.4.0-alpha".
fn saved_label() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("Installed").ok().filter(|s: &String| !s.is_empty())
}

fn saved_channel() -> Option<String> {
    saved_label()
}

fn save_label(label: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("Installed", &label.to_string());
    }
}

fn find_titanfall() -> Option<PathBuf> {
    let steam = steam_dir()?;
    steam_libraries(&steam)
        .into_iter()
        .map(|lib| lib.join("steamapps").join("common").join("Titanfall2"))
        .find(|p| is_northstar_dir(p))
}

fn steam_dir() -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let user: Option<String> = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value("SteamPath")).ok();
    let machine = || -> Option<String> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        hklm.open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
            .or_else(|_| hklm.open_subkey("SOFTWARE\\Valve\\Steam"))
            .and_then(|k| k.get_value("InstallPath"))
            .ok()
    };
    user.or_else(machine).map(|s| PathBuf::from(s.replace('/', "\\")))
}

/// Steam library folders from steamapps/libraryfolders.vdf; libraries that list Titanfall 2 first.
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    let vdf = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();

    let mut current: Option<PathBuf> = None;
    let mut with_tf2 = Vec::new();
    for line in vdf.lines() {
        let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        match quoted.as_slice() {
            ["path", value] => {
                let p = PathBuf::from(value.replace("\\\\", "\\"));
                if !libs.contains(&p) {
                    libs.push(p.clone());
                }
                current = Some(p);
            }
            [key, _] if *key == TITANFALL_APPID => {
                if let Some(p) = &current {
                    with_tf2.push(p.clone());
                }
            }
            _ => {}
        }
    }
    with_tf2.extend(libs.into_iter().filter(|l| !with_tf2.contains(l)).collect::<Vec<_>>());
    with_tf2
}

// ---------------------------------------------------------------- install / uninstall

fn zip_version(zip_bytes: &[u8]) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name("manifest.json").map_err(|e| e.to_string())?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !manifest["name"].as_str().map(|n| n.eq_ignore_ascii_case(MOD_NAME)).unwrap_or(false) {
        return Err("manifest.json isn't PartyUp's".into());
    }
    manifest["version_number"].as_str().map(str::to_string).ok_or_else(|| "manifest.json has no version_number".into())
}

/// Existing PartyUp package folders, any version.
fn installed_packages(packages: &Path) -> Vec<PathBuf> {
    let prefix = format!("{AUTHOR}-{MOD_NAME}-").to_lowercase();
    fs::read_dir(packages)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// Version of the installed PartyUp, from its manifest.json.
fn installed_version(game: &Path) -> Option<String> {
    installed_packages(&game.join("R2Northstar").join("packages")).into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        manifest["version_number"].as_str().map(str::to_string)
    })
}

/// Where the previous version is kept: R2Northstar\partyup-backup (outside packages, so
/// Northstar doesn't load it).
fn backup_dir(game: &Path) -> PathBuf {
    game.join("R2Northstar").join("partyup-backup")
}

fn backup_version(game: &Path) -> Option<String> {
    let dir = installed_packages(&backup_dir(game)).into_iter().next()?;
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest["version_number"].as_str().map(str::to_string)
}

/// Moves the installed copies into the backup folder, replacing the old backup.
fn move_to_backup(game: &Path) -> Result<Vec<PathBuf>, String> {
    let packages = game.join("R2Northstar").join("packages");
    let current = installed_packages(&packages);
    if current.is_empty() {
        return Ok(Vec::new());
    }
    let backup = backup_dir(game);
    let _ = fs::remove_dir_all(&backup);
    fs::create_dir_all(&backup).map_err(|e| format!("Can't create {}: {e}", backup.display()))?;
    let mut moved = Vec::new();
    for old in current {
        let to = backup.join(old.file_name().unwrap_or_default());
        fs::rename(&old, &to).map_err(|e| format!("Can't move the old version out of the way ({}): {e}", old.display()))?;
        moved.push(to);
    }
    Ok(moved)
}

/// Puts moved copies back after a failed install.
fn undo_backup(game: &Path, moved: &[PathBuf]) {
    let packages = game.join("R2Northstar").join("packages");
    for dir in moved {
        let _ = fs::rename(dir, packages.join(dir.file_name().unwrap_or_default()));
    }
}

fn install_zip(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    let version = zip_version(zip_bytes)?;
    let northstar = game.join("R2Northstar");
    let packages = northstar.join("packages");
    fs::create_dir_all(&packages).map_err(|e| format!("Can't create {}: {e}", packages.display()))?;

    let moved = move_to_backup(game)?;
    let target = packages.join(format!("{AUTHOR}-{MOD_NAME}-{version}"));
    if let Err(e) = extract(zip_bytes, &target).and_then(|_| set_enabled(&northstar, Some(&version))) {
        let _ = fs::remove_dir_all(&target);
        undo_backup(game, &moved);
        return Err(format!("{e}\n\nYour previous PartyUp was put back."));
    }
    Ok(format!(
        "PartyUp {version} is installed in:\n{}\n\nStart Titanfall 2 with Northstar as usual (FlightCore works), then open PartyUp > Party in the lobby.",
        target.display()
    ))
}

fn extract(zip_bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = target.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("Can't create {}: {e}", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Can't create {}: {e}", parent.display()))?;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| format!("Can't write {}: {e}", out.display()))?;
    }
    Ok(())
}

/// Swaps the backup and the installed version. Returns the restored version.
fn restore_backup(game: &Path) -> Result<String, String> {
    let backup = backup_dir(game);
    let saved: Vec<PathBuf> = installed_packages(&backup);
    let Some(version) = backup_version(game) else { return Err("There's no previous version to restore.".into()) };
    let packages = game.join("R2Northstar").join("packages");
    // Park the backup, move the current install into the backup slot, then bring the old one in.
    let parked = game.join("R2Northstar").join("partyup-restore");
    let _ = fs::remove_dir_all(&parked);
    fs::rename(&backup, &parked).map_err(|e| format!("Can't read the backup: {e}"))?;
    if let Err(e) = move_to_backup(game) {
        let _ = fs::rename(&parked, &backup);
        return Err(e);
    }
    for dir in saved {
        let name = dir.file_name().unwrap_or_default().to_owned();
        fs::rename(parked.join(&name), packages.join(&name)).map_err(|e| format!("Can't restore {}: {e}", name.to_string_lossy()))?;
    }
    let _ = fs::remove_dir_all(&parked);
    set_enabled(&game.join("R2Northstar"), Some(&version))?;
    Ok(version)
}

fn uninstall(game: &Path) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let mut found = installed_packages(&northstar.join("packages"));
    found.extend(stray_copies(game));
    for old in &found {
        fs::remove_dir_all(old).map_err(|e| format!("Can't remove {}: {e}", old.display()))?;
    }
    let _ = fs::remove_dir_all(backup_dir(game));
    set_enabled(&northstar, None)?;
    Ok(if found.is_empty() { "PartyUp wasn't installed. Nothing to remove.".into() } else { "PartyUp is uninstalled.".into() })
}

/// Old copies of PartyUp in R2Northstar\mods (manual installs), which would load twice.
fn stray_copies(game: &Path) -> Vec<PathBuf> {
    fs::read_dir(game.join("R2Northstar").join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase().contains("partyup")).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// True if enabledmods.json lists PartyUp with every version switched off.
fn is_disabled(northstar: &Path) -> bool {
    let Ok(text) = fs::read_to_string(northstar.join("enabledmods.json")) else { return false };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    match json.get(MOD_NAME) {
        Some(serde_json::Value::Bool(b)) => !b,
        Some(serde_json::Value::Object(versions)) => !versions.is_empty() && versions.values().all(|v| v == &serde_json::Value::Bool(false)),
        _ => false,
    }
}

// ---------------------------------------------------------------- the running game

/// Titanfall 2, Northstar and the PartyUp helper, if any are running.
fn running_game_processes() -> Vec<String> {
    let mut names: Vec<String> = procs::list()
        .into_iter()
        .filter_map(|(_, name)| {
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "titanfall2.exe" => Some("Titanfall 2".to_string()),
                "northstarlauncher.exe" => Some("Northstar".to_string()),
                "partyupsteam.exe" => Some("the PartyUp helper".to_string()),
                _ => None,
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Asks to close the game (and the helper) if they're running. False if the user backed out.
fn close_game_if_running() -> bool {
    loop {
        let running = running_game_processes();
        if running.is_empty() {
            return true;
        }
        let game_open = running.iter().any(|n| n != "the PartyUp helper");
        if !game_open {
            // Only the helper is left (it exits shortly after the game); close it quietly.
            procs::kill(&["partyupsteam.exe"]);
            std::thread::sleep(std::time::Duration::from_millis(500));
            continue;
        }
        let buttons = [
            (1, "Close Titanfall 2 for me\nUnsaved progress in a match is lost.".to_string()),
            (2, "I closed it, continue".to_string()),
        ];
        match ui::choose("Titanfall 2 is running", &format!("Running now: {}.\n\nPartyUp's files are in use while the game is open.", running.join(", ")), &buttons) {
            Some(1) => {
                procs::kill(&["titanfall2.exe", "northstarlauncher.exe", "partyupsteam.exe"]);
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            Some(2) => std::thread::sleep(std::time::Duration::from_millis(500)),
            _ => return false,
        }
    }
}

fn launch_northstar(game: &Path) {
    let exe = game.join("NorthstarLauncher.exe");
    if let Err(e) = std::process::Command::new(&exe).current_dir(game).spawn() {
        ui::message(ui::Icon::Error, "Couldn't start Northstar", &format!("{}: {e}", exe.display()));
    }
}

fn open_folder(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

mod procs {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    /// (process id, exe name) for every running process.
    pub fn list() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                    out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    pub fn kill(names: &[&str]) {
        for (pid, name) in list() {
            if names.iter().any(|n| name.eq_ignore_ascii_case(n)) {
                unsafe {
                    let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                    if !h.is_null() {
                        TerminateProcess(h, 0);
                        CloseHandle(h);
                    }
                }
            }
        }
    }
}

/// Marks PartyUp enabled for `version` in enabledmods.json, or removes its entry.
fn set_enabled(northstar: &Path, version: Option<&str>) -> Result<(), String> {
    let path = northstar.join("enabledmods.json");
    let mut json: serde_json::Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({})),
        // No file yet: Northstar enables new mods by default and writes the file itself.
        Err(_) => return Ok(()),
    };
    let Some(map) = json.as_object_mut() else { return Ok(()) };
    match version {
        Some(v) => {
            map.insert(MOD_NAME.into(), serde_json::json!({ v: true }));
        }
        None => {
            if map.remove(MOD_NAME).is_none() {
                return Ok(());
            }
        }
    }
    let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("Can't update {}: {e}", path.display()))
}

// ---------------------------------------------------------------- Windows task dialogs

mod ui {
    use super::TITLE;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Controls::*;

    pub enum Icon {
        Info,
        Error,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Shows a dialog with command-link buttons; returns the chosen id, or None for Close/Cancel.
    /// Button text: first line is the label, the rest is the smaller description.
    pub fn choose(heading: &str, content: &str, buttons: &[(i32, String)]) -> Option<i32> {
        show(heading, content, buttons, true, None)
    }

    pub fn message(icon: Icon, heading: &str, content: &str) {
        show(heading, content, &[], false, Some(icon));
    }

    pub fn confirm(heading: &str, content: &str, yes: &str) -> bool {
        show(heading, content, &[(1, yes.to_string())], false, None) == Some(1)
    }

    struct Busy {
        done: std::sync::atomic::AtomicBool,
        /// Cancel / X closes the window even if the work isn't finished.
        cancellable: bool,
    }

    unsafe extern "system" fn busy_callback(hwnd: windows_sys::Win32::Foundation::HWND, msg: TASKDIALOG_NOTIFICATIONS, _w: usize, _l: isize, data: isize) -> i32 {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, IDCANCEL};
        let busy = &*(data as *const Busy);
        let done = busy.done.load(std::sync::atomic::Ordering::SeqCst);
        match msg {
            m if m == TDN_CREATED => {
                SendMessageW(hwnd, TDM_SET_PROGRESS_BAR_MARQUEE as u32, 1, 30);
                0
            }
            m if m == TDN_TIMER => {
                if done {
                    SendMessageW(hwnd, TDM_CLICK_BUTTON as u32, IDCANCEL as usize, 0);
                }
                0
            }
            // Keep the window open until the work is finished.
            m if m == TDN_BUTTON_CLICKED => {
                if done || busy.cancellable {
                    0
                } else {
                    1
                }
            }
            _ => 0,
        }
    }

    /// Runs `work` on a background thread while a progress window is shown, and returns its result.
    pub fn busy<T: Send>(heading: &str, content: &str, work: impl FnOnce() -> T + Send) -> T {
        use std::sync::atomic::Ordering;
        use std::sync::Arc;
        let busy = Arc::new(Busy { done: std::sync::atomic::AtomicBool::new(false), cancellable: false });
        let flag = busy.clone();
        std::thread::scope(|scope| {
        let handle = scope.spawn(move || {
            let out = work();
            flag.done.store(true, Ordering::SeqCst);
            out
        });

        let title = wide(TITLE);
        let heading = wide(heading);
        let content = wide(content);
        unsafe {
            let mut cfg: TASKDIALOGCONFIG = std::mem::zeroed();
            cfg.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
            cfg.hInstance = GetModuleHandleW(std::ptr::null());
            cfg.dwFlags = TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER | TDF_POSITION_RELATIVE_TO_WINDOW;
            cfg.dwCommonButtons = TDCBF_CANCEL_BUTTON;
            cfg.pszWindowTitle = title.as_ptr();
            cfg.Anonymous1.pszMainIcon = 1 as _;
            cfg.pszMainInstruction = heading.as_ptr();
            cfg.pszContent = content.as_ptr();
            cfg.cxWidth = 260;
            cfg.pfCallback = Some(busy_callback);
            cfg.lpCallbackData = Arc::as_ptr(&busy) as isize;
            // Only show the window if the work takes a moment.
            std::thread::sleep(std::time::Duration::from_millis(150));
            if !busy.done.load(Ordering::SeqCst) {
                let mut pressed = 0i32;
                TaskDialogIndirect(&cfg, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut());
            }
        }
        handle.join().expect("background work failed")
        })
    }

    /// Like `busy`, but Cancel or the X closes the window right away and returns None; the work
    /// finishes in the background and its result is dropped.
    pub fn busy_cancel<T: Send + 'static>(heading: &str, content: &str, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        use std::sync::atomic::Ordering;
        use std::sync::{Arc, Mutex};
        let busy = Arc::new(Busy { done: std::sync::atomic::AtomicBool::new(false), cancellable: true });
        let result: Arc<Mutex<Option<T>>> = Arc::new(Mutex::new(None));
        let (flag, slot) = (busy.clone(), result.clone());
        std::thread::spawn(move || {
            let out = work();
            if let Ok(mut g) = slot.lock() {
                *g = Some(out);
            }
            flag.done.store(true, Ordering::SeqCst);
        });

        let title = wide(TITLE);
        let heading = wide(heading);
        let content = wide(content);
        unsafe {
            let mut cfg: TASKDIALOGCONFIG = std::mem::zeroed();
            cfg.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
            cfg.hInstance = GetModuleHandleW(std::ptr::null());
            cfg.dwFlags = TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER | TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION;
            cfg.dwCommonButtons = TDCBF_CANCEL_BUTTON;
            cfg.pszWindowTitle = title.as_ptr();
            cfg.Anonymous1.pszMainIcon = 1 as _;
            cfg.pszMainInstruction = heading.as_ptr();
            cfg.pszContent = content.as_ptr();
            cfg.cxWidth = 260;
            cfg.pfCallback = Some(busy_callback);
            cfg.lpCallbackData = Arc::as_ptr(&busy) as isize;
            std::thread::sleep(std::time::Duration::from_millis(150));
            if !busy.done.load(Ordering::SeqCst) {
                let mut pressed = 0i32;
                TaskDialogIndirect(&cfg, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut());
            }
        }
        if busy.done.load(Ordering::SeqCst) {
            result.lock().ok().and_then(|mut g| g.take())
        } else {
            None
        }
    }

    fn show(heading: &str, content: &str, buttons: &[(i32, String)], links: bool, icon: Option<Icon>) -> Option<i32> {
        let title = wide(TITLE);
        let heading = wide(heading);
        let content = wide(content);
        let texts: Vec<Vec<u16>> = buttons.iter().map(|(_, t)| wide(t)).collect();
        let tds: Vec<TASKDIALOG_BUTTON> =
            buttons.iter().zip(&texts).map(|((id, _), t)| TASKDIALOG_BUTTON { nButtonID: *id, pszButtonText: t.as_ptr() }).collect();

        unsafe {
            let mut cfg: TASKDIALOGCONFIG = std::mem::zeroed();
            cfg.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
            cfg.hInstance = GetModuleHandleW(std::ptr::null());
            cfg.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW | if links { TDF_USE_COMMAND_LINKS } else { 0 };
            cfg.dwCommonButtons = if buttons.is_empty() { TDCBF_OK_BUTTON } else { TDCBF_CLOSE_BUTTON };
            cfg.pszWindowTitle = title.as_ptr();
            cfg.Anonymous1.pszMainIcon = match icon {
                Some(Icon::Error) => TD_ERROR_ICON,
                Some(Icon::Info) => TD_INFORMATION_ICON,
                None => 1 as _, // our own icon (resource 1)
            };
            cfg.pszMainInstruction = heading.as_ptr();
            cfg.pszContent = content.as_ptr();
            cfg.cButtons = tds.len() as u32;
            cfg.pButtons = if tds.is_empty() { std::ptr::null() } else { tds.as_ptr() };
            cfg.cxWidth = 300;

            let mut pressed = 0i32;
            let hr = TaskDialogIndirect(&cfg, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut());
            if hr < 0 {
                return None;
            }
            if buttons.iter().any(|(id, _)| *id == pressed) {
                Some(pressed)
            } else {
                None
            }
        }
    }
}
