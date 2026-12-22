//! The PartyUp Manager window: one window with tabs, a status panel and an activity log.
//! Closing the window closes the manager. Slow work (downloads, installs, network checks,
//! bug reports) runs on a background thread and reports back through a channel.

use crate::core::*;
use crate::mods::*;
use crate::northstar::*;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Home,
    Versions,
    Mods,
    Network,
    Tools,
    Labs,
}

/// Things that change PartyUp's files: Titanfall 2 must be closed first.
#[derive(Clone)]
enum Action {
    InstallRelease(Release),
    /// A PartyUp package zip from disk (offline installs).
    InstallZip(PathBuf),
    /// Northstar itself, from GitHub (install or update, like FlightCore).
    InstallNorthstar(NorthstarRelease),
    /// A GitHub release into an r2modman / Thunderstore Mod Manager profile.
    InstallToProfile(ModProfile, Release),
    Restore,
    Uninstall { remove_settings: bool },
    RemoveStrays,
}

impl Action {
    fn describe(&self) -> String {
        match self {
            Action::InstallZip(p) => format!("Installing PartyUp from {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Action::InstallRelease(r) => format!("Installing PartyUp {}", r.label),
            Action::InstallNorthstar(n) => format!("Installing Northstar {}", n.version),
            Action::InstallToProfile(p, r) => format!("Installing PartyUp {} into the {} profile \"{}\"", r.label, p.manager, p.name),
            Action::Restore => "Restoring the previous version".into(),
            Action::Uninstall { .. } => "Uninstalling PartyUp".into(),
            Action::RemoveStrays => "Removing old PartyUp copies".into(),
        }
    }
}

enum Msg {
    Log(String),
    /// A job finished: Ok(message) or Err(error). `label` is remembered as the installed label.
    Done { result: Result<String, String>, label: Option<String> },
    Network(Vec<String>),
    Report(Result<PathBuf, String>),
    /// The manager updated itself: start this exe and close.
    Restart(Result<PathBuf, String>),
}

enum Modal {
    GameRunning(Action),
    ConfirmUninstall,
    Message { title: String, text: String, error: bool },
}

pub struct App {
    game: Option<PathBuf>,
    installed: Option<String>,
    running: Vec<String>,
    disabled: bool,
    backup: Option<String>,
    strays: usize,
    firewall: Option<bool>,
    releases: Option<Result<Vec<Release>, String>>,
    releases_rx: Option<Receiver<Result<Vec<Release>, String>>>,
    tab: Tab,
    job: Option<(String, Receiver<Msg>)>,
    log: Vec<String>,
    net_lines: Vec<String>,
    modal: Option<Modal>,
    remove_settings: bool,
    last_refresh: Instant,
    banner: Option<String>,
    last_firewall: Instant,
    /// The channel picked on Home (remembered).
    channel: String,
    /// First run: install the newest build on the channel once GitHub answers.
    auto_install: bool,
    /// Manager updates: "stable" or "testing".
    manager_track: String,
    /// Mod managers tab: the mods in the game folder and in each mod manager profile.
    game_mods: Vec<InstalledMod>,
    profiles: Vec<(ModProfile, Option<String>, Vec<InstalledMod>)>,
    show_core: bool,
    last_mods: Instant,
    /// Northstar: the installed version and the newest on GitHub.
    northstar: Option<String>,
    ns_latest: Option<Result<NorthstarRelease, String>>,
    ns_rx: Option<Receiver<Result<NorthstarRelease, String>>>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, game: Option<PathBuf>, auto_install: bool) -> App {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        cc.egui_ctx.set_style(style);

        let mut app = App {
            game,
            installed: None,
            running: Vec::new(),
            disabled: false,
            backup: None,
            strays: 0,
            firewall: None,
            releases: None,
            releases_rx: None,
            tab: Tab::Home,
            job: None,
            log: Vec::new(),
            net_lines: Vec::new(),
            modal: None,
            remove_settings: false,
            last_refresh: Instant::now() - Duration::from_secs(60),
            banner: None,
            last_firewall: Instant::now(),
            channel: default_channel(),
            auto_install,
            manager_track: manager_track(),
            game_mods: Vec::new(),
            profiles: Vec::new(),
            show_core: false,
            last_mods: Instant::now() - Duration::from_secs(60),
            northstar: None,
            ns_latest: None,
            ns_rx: None,
        };
        app.refresh();
        app.check_online();
        app.check_northstar();
        if app.game.is_some() && app.northstar.is_none() {
            app.log("Northstar isn't installed in that Titanfall 2 folder yet: use Install Northstar on Home or Tools.");
        }
        std::thread::spawn({
            let (tx, rx) = channel();
            app.firewall_rx(rx);
            move || {
                let _ = tx.send(firewall_rule_exists());
            }
        });
        if auto_install && app.game.is_some() {
            let msg = format!("PartyUp isn't installed yet: it'll install the newest {} build once GitHub answers.", app.channel);
            app.log(msg);
        } else if app.game.is_none() {
            app.log("Titanfall 2 wasn't found. Choose its folder on the Home tab.");
        }
        app
    }

    fn firewall_rx(&mut self, rx: Receiver<bool>) {
        // Small one-off: wait briefly for the firewall check so the first frame is right.
        if let Ok(v) = rx.recv_timeout(Duration::from_millis(1500)) {
            self.firewall = Some(v);
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        if self.log.len() > 200 {
            self.log.remove(0);
        }
        self.log.push(line);
    }

    fn label(&self) -> Option<String> {
        saved_label().filter(|l| self.installed.as_deref().map(|v| l.starts_with(v)).unwrap_or(false))
    }

    fn on_labs(&self) -> bool {
        self.label().map(|l| l.to_ascii_lowercase().contains("labs")).unwrap_or(false)
    }

    fn channels(&self) -> Option<Channels> {
        self.releases.as_ref().and_then(|r| r.as_ref().ok()).map(|r| Channels::from(r.as_slice()))
    }

    fn newest_for_me(&self) -> Option<Release> {
        self.channels().and_then(|c| c.best_for(self.installed.as_deref(), self.label().as_deref()))
    }

    /// Re-reads the install state from disk (cheap).
    fn refresh(&mut self) {
        self.last_refresh = Instant::now();
        self.running = running_game_processes();
        match &self.game {
            Some(g) => {
                self.installed = installed_version(g);
                self.northstar = northstar_version(g);
                self.disabled = is_disabled(&g.join("R2Northstar"));
                self.backup = backup_version(g);
                self.strays = stray_copies(g).len();
            }
            None => {
                self.installed = None;
                self.northstar = None;
                self.disabled = false;
                self.backup = None;
                self.strays = 0;
            }
        }
    }

    fn check_online(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_releases_timeout(20));
        });
        self.releases_rx = Some(rx);
    }

    fn check_northstar(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(northstar_latest());
        });
        self.ns_rx = Some(rx);
    }

    /// The Install / Update / Repair Northstar button, or None while GitHub hasn't answered.
    fn northstar_button(&self) -> Option<(String, NorthstarRelease)> {
        let n = self.ns_latest.as_ref()?.as_ref().ok()?.clone();
        let text = match &self.northstar {
            None => format!("Install Northstar {}", n.version),
            Some(h) if version_cmp(&n.version, h).is_gt() => format!("Update Northstar to {}", n.version),
            Some(h) if version_cmp(&n.version, h).is_lt() => format!("Switch to Northstar {}", n.version),
            Some(_) => format!("Repair Northstar {}", n.version),
        };
        Some((text, n))
    }

    fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn spawn_job(&mut self, name: &str, work: impl FnOnce(&Sender<Msg>) + Send + 'static) {
        let (tx, rx) = channel();
        self.log(format!("{name}..."));
        std::thread::spawn(move || work(&tx));
        self.job = Some((name.to_string(), rx));
    }

    /// Starts a file-changing action, first asking to close Titanfall 2 if it's running.
    fn start(&mut self, action: Action) {
        let Some(game) = self.game.clone() else {
            self.modal = Some(Modal::Message { title: "Titanfall 2 not found".into(), text: "Choose your Titanfall 2 folder on the Home tab first.".into(), error: true });
            return;
        };
        let running = running_game_processes();
        if running.iter().any(|n| n != "the PartyUp helper") {
            self.modal = Some(Modal::GameRunning(action));
            return;
        }
        procs::kill(&["partyupsteam.exe"]);
        let name = action.describe();
        self.spawn_job(&name, move |tx| {
            let log = |s: &str| {
                let _ = tx.send(Msg::Log(s.to_string()));
            };
            let (result, label) = match action {
                Action::InstallZip(path) => match read_package_zip(&path) {
                    Ok((data, version)) => (install_zip(&game, &data), Some(version)),
                    Err(e) => (Err(e), None),
                },
                Action::InstallRelease(rel) => {
                    log(&format!("Downloading {} from GitHub", rel.label));
                    match download(&rel.zip_url) {
                        Ok(data) => {
                            log("Download finished, installing");
                            (install_zip(&game, &data), Some(rel.label.clone()))
                        }
                        Err(e) => (Err(e), None),
                    }
                }
                Action::InstallNorthstar(n) => {
                    log(&format!("Downloading Northstar {} from GitHub", n.version));
                    match download_northstar(&n.zip_url) {
                        Ok(data) => {
                            log("Download finished, installing Northstar");
                            (install_northstar(&game, &data), None)
                        }
                        Err(e) => (Err(e), None),
                    }
                }
                Action::InstallToProfile(profile, rel) => {
                    log(&format!("Downloading {} from GitHub", rel.label));
                    match download(&rel.zip_url) {
                        Ok(data) => {
                            log("Download finished, installing into the profile");
                            let r = install_zip(&profile.root(), &data).map(|_| {
                                format!("PartyUp {} is installed in the {} profile \"{}\".\n\nStart it from {} (Start modded) or with Launch on the Mod managers tab.", rel.label, profile.manager, profile.name, profile.manager)
                            });
                            (r, None)
                        }
                        Err(e) => (Err(e), None),
                    }
                }
                Action::Restore => match restore_backup(&game) {
                    Ok(v) => (Ok(format!("PartyUp {v} is back.")), Some(v)),
                    Err(e) => (Err(e), None),
                },
                Action::Uninstall { remove_settings } => {
                    let r = uninstall(&game);
                    if remove_settings && r.is_ok() {
                        if let Some(appdata) = std::env::var_os("APPDATA") {
                            let _ = std::fs::remove_dir_all(PathBuf::from(appdata).join("PartyUp"));
                            log("Removed your saved PartyUp settings and groups");
                        }
                    }
                    (r, Some(String::new()))
                }
                Action::RemoveStrays => {
                    let strays = stray_copies(&game);
                    let removed = strays.iter().filter(|p| std::fs::remove_dir_all(p).is_ok()).count();
                    (Ok(format!("Removed {removed} of {} old copies.", strays.len())), None)
                }
            };
            let _ = tx.send(Msg::Done { result, label });
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.ns_rx {
            if let Ok(r) = rx.try_recv() {
                match &r {
                    Ok(n) => {
                        let msg = format!("Checked GitHub: Northstar {} is the newest.", n.version);
                        self.log(msg);
                    }
                    Err(e) => {
                        let msg = format!("Couldn't check Northstar's releases: {e}");
                        self.log(msg);
                    }
                }
                self.ns_latest = Some(r);
                self.ns_rx = None;
            }
        }
        if let Some(rx) = &self.releases_rx {
            if let Ok(r) = rx.try_recv() {
                match &r {
                    Ok(list) => {
                        let msg = format!("Checked GitHub: {} release{} found.", list.len(), if list.len() == 1 { "" } else { "s" });
                        self.log(msg);
                    }
                    Err(e) => {
                        let msg = format!("Couldn't check GitHub: {e}");
                        self.log(msg);
                    }
                }
                self.releases = Some(r);
                self.releases_rx = None;
                if std::mem::take(&mut self.auto_install) && self.installed.is_none() && self.game.is_some() && !self.busy() {
                    match self.channels().and_then(|c| c.newest_on(&self.channel)) {
                        Some(rel) => self.start(Action::InstallRelease(rel)),
                        None => {
                            let msg = format!("No {} build is online right now. Pick another channel on Home.", self.channel);
                            self.log(msg);
                        }
                    }
                }
            }
        }
        let mut finished = false;
        let mut msgs = Vec::new();
        if let Some((_, rx)) = &self.job {
            loop {
                match rx.try_recv() {
                    Ok(m) => msgs.push(m),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
        }
        for m in msgs {
            match m {
                Msg::Log(s) => self.log(s),
                Msg::Done { result, label } => {
                    finished = true;
                    match result {
                        Ok(text) => {
                            if let Some(l) = label {
                                save_label(&l);
                            }
                            if let Some(g) = &self.game {
                                save_game_dir(g);
                            }
                            let first = text.lines().next().unwrap_or("Done").to_string();
                            self.log(format!("Done: {first}"));
                            self.banner = Some(text);
                        }
                        Err(e) => {
                            self.log(format!("Failed: {e}"));
                            self.modal = Some(Modal::Message { title: "That didn't work".into(), text: e, error: true });
                        }
                    }
                }
                Msg::Network(lines) => {
                    finished = true;
                    self.log("Network check finished.");
                    self.firewall = Some(lines.iter().any(|l| l.starts_with("Old firewall rule")));
                    self.net_lines = lines;
                }
                Msg::Restart(r) => {
                    finished = true;
                    match r {
                        Ok(exe) => {
                            self.log("The new PartyUp Manager is in place. Restarting...");
                            // The new manager deletes this one once it has closed.
                            let mut cmd = std::process::Command::new(&exe);
                            cmd.arg("/manager");
                            if let Ok(me) = std::env::current_exe() {
                                cmd.arg("/replace").arg(me);
                            }
                            let _ = cmd.spawn();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => {
                            self.log(format!("Couldn't update the manager: {e}"));
                            self.modal = Some(Modal::Message { title: "Couldn't update the manager".into(), text: e, error: true });
                        }
                    }
                }
                Msg::Report(r) => {
                    finished = true;
                    match r {
                        Ok(path) => {
                            self.log(format!("Bug report saved: {}", path.display()));
                            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
                            self.modal = Some(Modal::Message {
                                title: "Bug report ready".into(),
                                text: format!("Saved to:\n{}\n\nSend it with a short note on what you were doing when it went wrong.", path.display()),
                                error: false,
                            });
                        }
                        Err(e) => {
                            self.log(format!("Bug report failed: {e}"));
                            self.modal = Some(Modal::Message { title: "Couldn't make the bug report".into(), text: e, error: true });
                        }
                    }
                }
            }
        }
        if finished {
            self.job = None;
            self.refresh();
        }
        // After the admin prompt to remove the old firewall rule, notice when it's gone.
        if self.tab == Tab::Network && self.firewall == Some(true) && self.last_firewall.elapsed() > Duration::from_secs(3) {
            self.last_firewall = Instant::now();
            self.firewall = Some(firewall_rule_exists());
        }
        if self.last_refresh.elapsed() > Duration::from_secs(2) && !self.busy() {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_millis(if self.busy() || self.releases_rx.is_some() { 100 } else { 1000 }));
    }

    fn pick_folder(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Select your Titanfall 2 folder (the one with Titanfall2.exe)");
        if let Some(g) = self.game.as_ref().filter(|g| g.is_dir()) {
            dialog = dialog.set_directory(g);
        }
        if let Some(picked) = dialog.pick_folder() {
            let game = if picked.file_name().map(|n| n.eq_ignore_ascii_case("R2Northstar")).unwrap_or(false) {
                picked.parent().map(|p| p.to_path_buf()).unwrap_or(picked)
            } else {
                picked
            };
            if is_titanfall_dir(&game) {
                save_game_dir(&game);
                self.log(format!("Titanfall 2 folder: {}", game.display()));
                self.game = Some(game);
                self.refresh();
                if self.northstar.is_none() {
                    self.log("Northstar isn't installed there yet: use Install Northstar on Home or Tools.");
                }
            } else {
                self.modal = Some(Modal::Message {
                    title: "Titanfall 2 isn't in that folder".into(),
                    text: format!("{}\n\nPick the Titanfall 2 folder: the one that contains Titanfall2.exe.", game.display()),
                    error: true,
                });
            }
        }
    }

    // ------------------------------------------------------------ drawing

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("PartyUp Manager").strong());
            if self.on_labs() {
                ui.label(RichText::new(" LABS PLAYTEST ").background_color(Color32::from_rgb(120, 60, 170)).color(Color32::WHITE).strong());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("manager {MANAGER_VERSION}")).weak());
            });
        });
        ui.label(RichText::new("Steam parties for Titanfall 2 Northstar: install, update, check your network, report bugs.").weak());
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tab, name) in [(Tab::Home, "Home"), (Tab::Versions, "Versions"), (Tab::Mods, "Mod managers"), (Tab::Network, "Network"), (Tab::Tools, "Tools"), (Tab::Labs, "Labs & bug reports")] {
                ui.selectable_value(&mut self.tab, tab, RichText::new(name).size(15.0));
            }
        });
    }

    fn activity(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some((name, _)) = &self.job {
                ui.spinner();
                ui.label(RichText::new(format!("{name}...")).strong());
            } else if self.releases_rx.is_some() {
                ui.spinner();
                ui.label("Checking GitHub for updates...");
            } else {
                ui.label(RichText::new("Ready").weak());
            }
        });
        egui::ScrollArea::vertical().max_height(90.0).stick_to_bottom(true).show(ui, |ui| {
            for line in &self.log {
                ui.label(RichText::new(line).monospace().size(12.0));
            }
        });
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        if let Some(b) = self.banner.clone() {
            egui::Frame::group(ui.style()).fill(Color32::from_rgb(30, 70, 40)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(b).color(Color32::WHITE));
                    if ui.small_button("x").clicked() {
                        self.banner = None;
                    }
                });
            });
            ui.add_space(4.0);
        }

        let manager_update = self.releases.as_ref().and_then(|r| r.as_ref().ok()).and_then(|list| Channels::manager_update(list, &self.manager_track));
        if let Some(m) = manager_update {
            egui::Frame::group(ui.style()).fill(Color32::from_rgb(35, 55, 90)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let older = version_cmp(&m.manager_version, MANAGER_VERSION).is_lt();
                    let (text, button) = if older {
                        (format!("Manager updates are set to Stable: go back to the stable PartyUp Manager {} (you have testing build {MANAGER_VERSION}).", m.manager_version), "Switch to the stable manager")
                    } else {
                        (format!("A newer PartyUp Manager is out: {} (you have {MANAGER_VERSION}).", m.manager_version), "Update the manager")
                    };
                    ui.label(RichText::new(text).color(Color32::WHITE));
                    if ui.add_enabled(!self.busy(), egui::Button::new(button)).clicked() {
                        let url = m.manager_url.clone();
                        let version = m.manager_version.clone();
                        self.spawn_job("Updating the PartyUp Manager", move |tx| {
                            let _ = tx.send(Msg::Restart(self_update(&url, &version)));
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }

        let newest = self.newest_for_me();
        egui::Grid::new("status").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Titanfall 2 folder");
            ui.horizontal(|ui| {
                match &self.game {
                    Some(g) => ui.label(g.display().to_string()),
                    None => ui.label(RichText::new("Not found").color(Color32::LIGHT_RED)),
                };
                if ui.add_enabled(!self.busy(), egui::Button::new("Change...")).clicked() {
                    self.pick_folder();
                }
            });
            ui.end_row();

            ui.label("Northstar");
            ui.horizontal(|ui| {
                match &self.northstar {
                    Some(v) => ui.label(format!("Northstar {v}")),
                    None if self.game.is_some() => ui.label(RichText::new("Not installed").color(Color32::LIGHT_RED)),
                    None => ui.label(RichText::new("-").weak()),
                };
                if let Some((text, n)) = self.northstar_button() {
                    let needed = self.northstar.as_ref().map(|h| version_cmp(&n.version, h).is_gt()).unwrap_or(true);
                    if needed && ui.add_enabled(!self.busy() && self.game.is_some(), egui::Button::new(text)).clicked() {
                        self.start(Action::InstallNorthstar(n));
                    }
                }
            });
            ui.end_row();

            ui.label("Installed");
            match (&self.installed, self.label()) {
                (Some(v), Some(l)) if !l.is_empty() => ui.label(RichText::new(format!("PartyUp {l}")).strong()),
                (Some(v), _) => ui.label(RichText::new(format!("PartyUp {v}")).strong()),
                (None, _) => ui.label(RichText::new("Not installed").color(Color32::LIGHT_RED)),
            };
            ui.end_row();

            ui.label("Channel");
            ui.horizontal(|ui| {
                let names = self.channels().map(|c| c.names()).unwrap_or_else(|| vec!["stable".into(), "beta".into(), "alpha".into(), "labs".into()]);
                let before = self.channel.clone();
                egui::ComboBox::from_id_salt("channel").selected_text(channel_title(&self.channel)).show_ui(ui, |ui| {
                    for n in &names {
                        ui.selectable_value(&mut self.channel, n.clone(), channel_title(n));
                    }
                });
                if self.channel != before {
                    save_channel_choice(&self.channel);
                }
                ui.label(RichText::new(channel_blurb(&self.channel)).weak());
            });
            ui.end_row();

            ui.label("Online");
            match (&self.releases, &newest) {
                (_, Some(r)) => ui.label(RichText::new(format!("Update available: {} ({})", r.label, r.channel())).color(Color32::LIGHT_GREEN)),
                (Some(Ok(_)), None) => ui.label("Up to date for your channel"),
                (Some(Err(_)), None) => ui.label(RichText::new("Couldn't reach GitHub").weak()),
                (None, None) => ui.label(RichText::new("Checking...").weak()),
            };
            ui.end_row();

            ui.label("Titanfall 2");
            if self.running.is_empty() {
                ui.label("Not running");
            } else {
                ui.label(RichText::new(format!("Running: {}", self.running.join(", "))).color(Color32::YELLOW));
            }
            ui.end_row();
        });

        if self.disabled {
            ui.horizontal(|ui| {
                ui.label(RichText::new("PartyUp is switched off in Northstar's mod list.").color(Color32::YELLOW));
                if ui.button("Turn it on").clicked() {
                    if let (Some(g), Some(v)) = (&self.game, &self.installed) {
                        match set_enabled(&g.join("R2Northstar"), Some(v)) {
                            Ok(()) => self.log("PartyUp turned on in Northstar."),
                            Err(e) => self.log(format!("Couldn't turn it on: {e}")),
                        }
                        self.refresh();
                    }
                }
            });
        }
        if self.strays > 0 {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} old PartyUp cop{} in R2Northstar\\mods can load twice.", self.strays, if self.strays == 1 { "y" } else { "ies" })).color(Color32::YELLOW));
                if ui.add_enabled(!self.busy(), egui::Button::new("Remove")).clicked() {
                    self.start(Action::RemoveStrays);
                }
            });
        }

        ui.add_space(10.0);
        let target = self.channels().and_then(|c| c.newest_on(&self.channel));
        let have = self.label().filter(|l| !l.is_empty()).or_else(|| self.installed.clone());
        let can = !self.busy() && self.game.is_some();
        ui.horizontal_wrapped(|ui| {
            match &target {
                Some(r) => {
                    let text = match &have {
                        None => format!("Install PartyUp {}", r.label),
                        Some(h) if version_cmp(&r.label, h).is_gt() => format!("Update to PartyUp {}", r.label),
                        Some(h) if version_cmp(&r.label, h).is_lt() => format!("Switch to PartyUp {}", r.label),
                        Some(_) => format!("Repair PartyUp {}", r.label),
                    };
                    if ui.add_enabled(can, egui::Button::new(RichText::new(text).strong().size(16.0))).clicked() {
                        self.start(Action::InstallRelease(r.clone()));
                    }
                }
                None => {
                    let text = match &self.releases {
                        None => "Checking GitHub...".to_string(),
                        Some(Err(_)) => "GitHub unreachable: Tools has Install from a zip file".to_string(),
                        Some(Ok(_)) => format!("No {} build online right now", self.channel),
                    };
                    ui.add_enabled(false, egui::Button::new(RichText::new(text).size(16.0)));
                }
            }
            let can_launch = self.installed.is_some() && self.northstar.is_some();
            let steam_copy = self.game.as_ref().and_then(|g| steam_launcher(g)).is_some();
            if steam_copy {
                if ui
                    .add_enabled(can_launch && !self.busy(), egui::Button::new(RichText::new("Launch with Steam").size(16.0)))
                    .on_hover_text("Steam starts Titanfall 2 with -northstar. The Steam overlay (Shift+Tab) works this way. Steam may ask once to allow the launch option.")
                    .clicked()
                {
                    if let Some(g) = &self.game {
                        match launch_with_steam(g, &[]) {
                            Ok(()) => self.log("Asked Steam to start Titanfall 2 with Northstar. In the lobby, open PartyUp > Party."),
                            Err(e) => self.log(e),
                        }
                    }
                }
            }
            let ea_label = if steam_copy { "Launch with EA app" } else { "Launch Game" };
            if ui
                .add_enabled(can_launch && !self.busy(), egui::Button::new(RichText::new(ea_label).size(16.0)))
                .on_hover_text("Starts NorthstarLauncher.exe directly, which goes through the EA app, like FlightCore does.")
                .clicked()
            {
                if let Some(g) = &self.game {
                    match launch_northstar(g) {
                        Ok(()) => self.log("Starting Titanfall 2 with Northstar. In the lobby, open PartyUp > Party."),
                        Err(e) => self.log(e),
                    }
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Installing keeps a backup of the version you had, and puts it back if something goes wrong. Your settings are kept.").weak());
    }

    fn versions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Pick any version from GitHub. Labs builds are invited playtests of one experimental feature.");
            if ui.add_enabled(self.releases_rx.is_none(), egui::Button::new("Refresh")).clicked() {
                self.check_online();
            }
        });
        let Some(ch) = self.channels() else {
            match &self.releases {
                Some(Err(e)) => ui.label(RichText::new(format!("Couldn't reach GitHub: {e}")).color(Color32::LIGHT_RED)),
                _ => ui.label("Checking GitHub..."),
            };
            return;
        };
        let can = !self.busy() && self.game.is_some();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut rows: Vec<(String, Option<Release>, String)> = vec![
                ("Stable".into(), ch.stable.clone(), "The recommended version.".into()),
                ("Beta".into(), ch.beta.clone(), "Fixes and features being tested.".into()),
                ("Alpha".into(), ch.alpha.clone(), "Newest features, least tested.".into()),
                ("Labs".into(), ch.labs.clone(), "Invited playtest of one experimental feature. May break.".into()),
            ];
            for o in &ch.others {
                let c = o.channel();
                let title = c[..1].to_ascii_uppercase() + &c[1..];
                rows.push((title, Some(o.clone()), "Pre-release channel.".into()));
            }
            for (title, rel, what) in rows {
                let title = title.as_str();
                let what = what.as_str();
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).strong().size(16.0));
                        match &rel {
                            Some(r) => {
                                ui.label(RichText::new(&r.label).monospace());
                                let current = self.installed.as_deref().map(|v| version_cmp(&r.version, v).is_eq()).unwrap_or(false)
                                    && self.label().as_deref() == Some(r.label.as_str());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add_enabled(can, egui::Button::new(if current { "Reinstall" } else { "Install" })).clicked() {
                                        self.start(Action::InstallRelease(r.clone()));
                                    }
                                    if current {
                                        ui.label(RichText::new("installed").color(Color32::LIGHT_GREEN));
                                    }
                                });
                            }
                            None => {
                                ui.label(RichText::new("none right now").weak());
                            }
                        }
                    });
                    ui.label(RichText::new(what).weak());
                    if let Some(r) = &rel {
                        egui::CollapsingHeader::new("What's new").id_salt(title).show(ui, |ui| {
                            ui.label(plain_notes(&r.notes, 4000));
                        });
                    }
                });
            }

            // ---- Every version, for going back to an older one
            ui.add_space(6.0);
            let all: Vec<Release> = self.releases.as_ref().and_then(|r| r.as_ref().ok()).map(|l| l.iter().filter(|r| !r.is_manager).cloned().collect()).unwrap_or_default();
            egui::CollapsingHeader::new(RichText::new(format!("All versions ({})", all.len())).strong().size(16.0)).id_salt("all_versions").show(ui, |ui| {
                ui.label(RichText::new("Install any version, older ones included. Everyone in a party should be on the same version. Your settings are kept, and Home will offer the newest build on your channel again.").weak());
                let have = self.label().filter(|l| !l.is_empty()).or_else(|| self.installed.clone());
                egui::Grid::new("all_versions_grid").num_columns(3).spacing([16.0, 6.0]).striped(true).show(ui, |ui| {
                    for r in &all {
                        ui.label(RichText::new(&r.label).monospace());
                        ui.label(RichText::new(channel_title(&r.channel())).weak());
                        let text = match &have {
                            None => "Install".to_string(),
                            Some(h) if version_cmp(&r.label, h).is_gt() => "Update".to_string(),
                            Some(h) if version_cmp(&r.label, h).is_lt() => "Downgrade".to_string(),
                            Some(_) => "Reinstall".to_string(),
                        };
                        if ui.add_enabled(can, egui::Button::new(text)).clicked() {
                            self.start(Action::InstallRelease(r.clone()));
                        }
                        ui.end_row();
                    }
                });
                if ui.link("Older releases on GitHub").clicked() {
                    let _ = std::process::Command::new("explorer.exe").arg(RELEASES_PAGE).spawn();
                }
            });
        });
    }

    fn mods(&mut self, ui: &mut egui::Ui) {
        // Cheap folder scans: refresh every few seconds while this tab is open.
        if self.last_mods.elapsed() > Duration::from_secs(3) {
            self.last_mods = Instant::now();
            self.game_mods = self.game.as_ref().map(|g| installed_mods(&g.join("R2Northstar"))).unwrap_or_default();
            self.profiles = find_profiles()
                .into_iter()
                .map(|p| {
                    let v = p.partyup_version();
                    let m = installed_mods(&p.northstar);
                    (p, v, m)
                })
                .collect();
        }
        let busy = self.busy();
        let newest = self.channels().and_then(|c| c.newest_on(&self.channel));
        let show_core = self.show_core;

        ui.horizontal(|ui| {
            ui.label("The Northstar mods installed in your Titanfall 2 folder and in each r2modman or Thunderstore Mod Manager profile.");
            ui.checkbox(&mut self.show_core, "Show Northstar's own mods");
        });
        egui::ScrollArea::vertical().show(ui, |ui| {
            // ---- the game folder
            ui.heading("Titanfall 2 folder");
            match &self.game {
                None => {
                    ui.label(RichText::new("Titanfall 2 wasn't found. Choose its folder on Home.").weak());
                }
                Some(g) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(g.join("R2Northstar").display().to_string()).weak());
                        if ui.small_button("Folder").clicked() {
                            open_folder(&g.join("R2Northstar"));
                        }
                    });
                    mod_table(ui, "game_mods", &self.game_mods, show_core);
                }
            }

            // ---- mod manager profiles
            if !self.profiles.is_empty() {
                ui.separator();
                ui.heading("r2modman and Thunderstore Mod Manager profiles");
                let can_launch = self.game.as_ref().map(|g| g.join("NorthstarLauncher.exe").is_file()).unwrap_or(false);
                let steam_copy = self.game.as_ref().and_then(|g| steam_launcher(g)).is_some();
                let mut action = None;
                let mut launch = None;
                let mut launch_steam = None;
                for (i, (p, v, mods)) in self.profiles.iter().enumerate() {
                    let shown = mods.iter().filter(|m| show_core || !m.core).count();
                    let title = format!("{}: {}  ({} mod{}{})", p.manager, p.name, shown, if shown == 1 { "" } else { "s" }, match v {
                        Some(v) => format!(", PartyUp {v}"),
                        None => String::new(),
                    });
                    egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("profile", i)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(r) = &newest {
                                let text = match v {
                                    None => format!("Install PartyUp {}", r.label),
                                    Some(h) if version_cmp(&r.label, h).is_gt() => format!("Update PartyUp to {}", r.label),
                                    Some(_) => "Repair PartyUp".to_string(),
                                };
                                if ui.add_enabled(!busy && self.game.is_some(), egui::Button::new(text)).clicked() {
                                    action = Some(Action::InstallToProfile(p.clone(), r.clone()));
                                }
                            }
                            if steam_copy && ui.add_enabled(!busy && can_launch, egui::Button::new("Launch (Steam)")).clicked() {
                                launch_steam = Some(p.clone());
                            }
                            if ui.add_enabled(!busy && can_launch, egui::Button::new(if steam_copy { "Launch (EA)" } else { "Launch" })).clicked() {
                                launch = Some(p.clone());
                            }
                            if ui.button("Folder").clicked() {
                                open_folder(&p.northstar);
                            }
                        });
                        mod_table(ui, ("profile_mods", i), mods, show_core);
                    });
                }
                if let Some(a) = action {
                    self.start(a);
                }
                if let (Some(p), Some(g)) = (launch_steam, self.game.clone()) {
                    match launch_profile_steam(&g, &p) {
                        Ok(()) => self.log(format!("Asked Steam to start Northstar with the {} profile \"{}\".", p.manager, p.name)),
                        Err(e) => self.log(e),
                    }
                }
                if let (Some(p), Some(g)) = (launch, self.game.clone()) {
                    match launch_profile(&g, &p) {
                        Ok(()) => self.log(format!("Starting Northstar with the {} profile \"{}\".", p.manager, p.name)),
                        Err(e) => self.log(e),
                    }
                }
            }
        });
    }

    fn network(&mut self, ui: &mut egui::Ui) {
        ui.label("Can this PC host and join PartyUp private matches? Since PartyUp 1.6 they run through the Steam relay, so there's no port forwarding, UPnP or firewall rule to set up. This checks that Steam is running and its relay network is reachable.");
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new("Check My Network").size(16.0))).clicked() {
                self.spawn_job("Checking your network", |tx| {
                    let _ = tx.send(Msg::Network(network_check()));
                });
            }
            if !self.net_lines.is_empty() && ui.button("Copy the result").clicked() {
                copy_to_clipboard(&self.net_lines.join("\n"));
                self.log("Network check copied to the clipboard.");
            }
        });
        if self.firewall == Some(true) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("An old PartyUp firewall rule (UDP 37015) from the 1.5 Labs builds is still there. It isn't needed any more.").color(Color32::YELLOW));
                if ui.button("Remove it").on_hover_text("Deletes the PartyUp inbound rule for UDP 37015. Windows asks for admin permission.").clicked() {
                    remove_firewall_rule();
                    self.log("Asked Windows to remove the old firewall rule (approve the admin prompt).");
                    self.last_firewall = Instant::now();
                }
            });
        }
        ui.separator();
        if self.net_lines.is_empty() {
            ui.label(RichText::new("No result yet.").weak());
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for l in &self.net_lines {
                    if l.starts_with("RESULT") {
                        ui.label(RichText::new(l).strong().size(15.0));
                    } else {
                        ui.label(RichText::new(l).monospace());
                    }
                }
            });
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        let has_game = self.game.is_some();
        let can = !self.busy() && has_game;
        ui.label(RichText::new("Northstar").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label(match &self.northstar {
                Some(v) => format!("Installed: Northstar {v}."),
                None if has_game => "Northstar isn't installed in this Titanfall 2 folder.".to_string(),
                None => "Choose your Titanfall 2 folder on Home first.".to_string(),
            });
            match &self.ns_latest {
                None => {
                    ui.label(RichText::new("Checking GitHub...").weak());
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("Couldn't check GitHub: {e}")).color(Color32::YELLOW));
                }
                Some(Ok(n)) => {
                    ui.label(format!("Newest: {}.", n.version));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if let Some((text, n)) = self.northstar_button() {
                if ui.add_enabled(can, egui::Button::new(RichText::new(text).strong())).on_hover_text("Downloads Northstar from GitHub and puts it in your Titanfall 2 folder, like FlightCore. Your other mods, PartyUp and ns_startup_args.txt are kept.").clicked() {
                    self.start(Action::InstallNorthstar(n));
                }
            }
            if ui.add_enabled(self.ns_rx.is_none(), egui::Button::new("Check again")).clicked() {
                self.ns_latest = None;
                self.check_northstar();
            }
            if ui.button("Release notes").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(NORTHSTAR_RELEASES_PAGE).spawn();
            }
        });
        if let Some(Ok(n)) = &self.ns_latest {
            egui::CollapsingHeader::new(format!("What's new in Northstar {}", n.version)).id_salt("ns_notes").show(ui, |ui| {
                ui.label(plain_notes(&n.notes, 3000));
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(has_game && self.installed.is_some(), egui::Button::new("Open the PartyUp folder")).clicked() {
                if let Some(p) = self.game.as_ref().and_then(|g| installed_packages(&g.join("R2Northstar").join("packages")).into_iter().next()) {
                    open_folder(&p);
                }
            }
            if ui.add_enabled(has_game, egui::Button::new("Open Northstar's logs")).clicked() {
                if let Some(g) = &self.game {
                    open_folder(&g.join("R2Northstar").join("logs"));
                }
            }
            if ui.add_enabled(!self.busy(), egui::Button::new("Change Titanfall 2 folder")).clicked() {
                self.pick_folder();
            }
            if ui.add_enabled(can, egui::Button::new("Install from a zip file...")).on_hover_text("For offline installs: a PartyUp-<version>.zip from GitHub or Thunderstore.").clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title("Pick a PartyUp package zip").add_filter("PartyUp package", &["zip"]).pick_file() {
                    self.start(Action::InstallZip(path));
                }
            }
        });
        ui.separator();
        match self.backup.clone() {
            Some(v) => {
                ui.horizontal(|ui| {
                    ui.label(format!("Previous version kept as a backup: {v}"));
                    if ui.add_enabled(can, egui::Button::new("Restore it")).clicked() {
                        self.start(Action::Restore);
                    }
                });
            }
            None => {
                ui.label(RichText::new("No previous version backed up yet (one is kept each time you install).").weak());
            }
        }
        if self.strays > 0 && ui.add_enabled(can, egui::Button::new(format!("Remove {} old copies from R2Northstar\\mods", self.strays))).clicked() {
            self.start(Action::RemoveStrays);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Manager updates").strong());
            let before = self.manager_track.clone();
            ui.radio_value(&mut self.manager_track, "stable".to_string(), "Stable");
            ui.radio_value(&mut self.manager_track, "testing".to_string(), "Testing (experimental manager builds)");
            if self.manager_track != before {
                save_manager_track(&self.manager_track);
            }
        });
        ui.label(RichText::new(format!("This is PartyUp Manager {MANAGER_VERSION}. It updates itself from manager releases on GitHub.")).weak());
        ui.separator();
        ui.label(RichText::new("Uninstall").strong());
        ui.checkbox(&mut self.remove_settings, "Also remove my recent players, favorites and settings (%APPDATA%\\PartyUp)");
        if ui.add_enabled(can && (self.installed.is_some() || self.strays > 0), egui::Button::new(RichText::new("Uninstall PartyUp").color(Color32::LIGHT_RED))).clicked() {
            self.modal = Some(Modal::ConfirmUninstall);
        }
    }

    fn labs(&mut self, ui: &mut egui::Ui) {
        if self.on_labs() {
            ui.label(RichText::new("You're on the Labs playtest. Thanks for testing!").strong());
        } else {
            ui.label("Labs builds are invited playtests. Pick one under Versions if you've been invited.");
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Bug report").strong());
        ui.label("Makes a zip on your Desktop with your two newest Northstar logs (they include your Steam name), your mod list, versions and a network check. Nothing is uploaded: send the zip to the PartyUp dev on Discord or in a GitHub issue.");
        if ui.add_enabled(!self.busy() && self.game.is_some(), egui::Button::new(RichText::new("Make a bug report").size(16.0))).clicked() {
            let game = self.game.clone().unwrap_or_default();
            let installed = self.installed.clone();
            self.spawn_job("Making the bug report", move |tx| {
                let _ = tx.send(Msg::Report(make_bug_report(&game, installed.as_deref())));
            });
        }
        if self.on_labs() {
            ui.add_space(10.0);
            ui.label(RichText::new("Leave Labs").strong());
            ui.label("Go back to the stable version (or alpha). Your settings are kept.");
            let ch = self.channels();
            ui.horizontal(|ui| {
                let can = !self.busy() && self.game.is_some();
                if let Some(s) = ch.as_ref().and_then(|c| c.stable.clone()) {
                    if ui.add_enabled(can, egui::Button::new(format!("Back to stable {}", s.label))).clicked() {
                        self.start(Action::InstallRelease(s));
                    }
                }
                if let Some(a) = ch.as_ref().and_then(|c| c.alpha.clone()) {
                    if ui.add_enabled(can, egui::Button::new(format!("Go to alpha {}", a.label))).clicked() {
                        self.start(Action::InstallRelease(a));
                    }
                }
                if ch.is_none() {
                    ui.label(RichText::new("Waiting for GitHub...").weak());
                }
            });
        }
        ui.add_space(10.0);
        if ui.link("Open the releases page on GitHub").clicked() {
            let _ = std::process::Command::new("explorer.exe").arg(RELEASES_PAGE).spawn();
        }
    }

    fn modals(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.modal.take() else { return };
        let mut keep = true;
        let mut next: Option<Action> = None;
        let title = match &modal {
            Modal::GameRunning(_) => "Titanfall 2 is running".to_string(),
            Modal::ConfirmUninstall => "Uninstall PartyUp?".to_string(),
            Modal::Message { title, .. } => title.clone(),
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                match &modal {
                    Modal::GameRunning(action) => {
                        ui.label(format!("Running now: {}. PartyUp's files are in use while the game is open.", self.running.join(", ")));
                        ui.horizontal(|ui| {
                            if ui.button("Close Titanfall 2 for me").on_hover_text("Unsaved progress in a match is lost.").clicked() {
                                procs::kill(&["titanfall2.exe", "northstarlauncher.exe", "partyupsteam.exe"]);
                                std::thread::sleep(Duration::from_millis(1500));
                                next = Some(action.clone());
                                keep = false;
                            }
                            if ui.button("I closed it, continue").clicked() {
                                next = Some(action.clone());
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Modal::ConfirmUninstall => {
                        let folder = self.game.as_ref().map(|g| g.display().to_string()).unwrap_or_default();
                        ui.label(format!("This removes PartyUp from:\n{folder}"));
                        if self.remove_settings {
                            ui.label(RichText::new("Your settings, favorites and recent players are removed too.").color(Color32::YELLOW));
                        }
                        ui.horizontal(|ui| {
                            if ui.button(RichText::new("Uninstall").color(Color32::LIGHT_RED)).clicked() {
                                next = Some(Action::Uninstall { remove_settings: self.remove_settings });
                                keep = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Modal::Message { text, error, .. } => {
                        ui.label(if *error { RichText::new(text).color(Color32::LIGHT_RED) } else { RichText::new(text) });
                        if ui.button("OK").clicked() {
                            keep = false;
                        }
                    }
                }
            });
        if keep {
            self.modal = Some(modal);
        }
        if let Some(a) = next {
            self.start(a);
        }
    }
}

fn channel_title(c: &str) -> String {
    let mut t = c.to_string();
    if let Some(f) = t.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    t
}

fn channel_blurb(c: &str) -> &'static str {
    match c {
        "stable" => "the recommended version",
        "beta" => "fixes and features being tested",
        "alpha" => "newest features, least tested",
        "labs" => "invited playtests, may break",
        _ => "pre-release channel",
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(6.0);
            self.header(ui);
            ui.add_space(4.0);
            self.tabs(ui);
            ui.add_space(2.0);
        });
        egui::TopBottomPanel::bottom("activity").resizable(false).show(ctx, |ui| {
            ui.add_space(4.0);
            self.activity(ui);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            let enabled = self.modal.is_none();
            ui.add_enabled_ui(enabled, |ui| match self.tab {
                Tab::Home => self.home(ui),
                Tab::Versions => self.versions(ui),
                Tab::Mods => self.mods(ui),
                Tab::Network => self.network(ui),
                Tab::Tools => self.tools(ui),
                Tab::Labs => self.labs(ui),
            });
        });
        self.modals(ctx);
    }
}

/// A list of installed mods: name, version, on or off.
fn mod_table(ui: &mut egui::Ui, id: impl std::hash::Hash, mods: &[InstalledMod], show_core: bool) {
    let list: Vec<&InstalledMod> = mods.iter().filter(|m| show_core || !m.core).collect();
    if list.is_empty() {
        ui.label(RichText::new(if mods.is_empty() { "No mods installed." } else { "Only Northstar's own mods are installed." }).weak());
        return;
    }
    egui::Grid::new(id).num_columns(3).spacing([18.0, 4.0]).striped(true).show(ui, |ui| {
        for m in list {
            ui.label(RichText::new(&m.name).strong());
            ui.label(RichText::new(if m.version.is_empty() { "-" } else { &m.version }).monospace());
            if m.enabled {
                ui.label(RichText::new("On").color(Color32::LIGHT_GREEN));
            } else {
                ui.label(RichText::new("Off").weak());
            }
            ui.end_row();
        }
    });
}
