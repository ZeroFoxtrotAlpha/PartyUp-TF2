//! The PartyUp Manager window. This file holds its state, the background work, and the frame
//! around the pages: sidebar, status strip, notices and dialogs. Each page has its own file.
//!
//! Slow work never runs on the window's thread. Lookups (GitHub, Thunderstore, servers, Steam
//! friends) run side by side; anything that changes files is a job, one at a time, with progress
//! and usually a Cancel button. Everything reports back through one channel.

mod home;
mod mods;
mod more;
mod servers;
mod versions;

use crate::core::*;
use crate::deps::*;
use crate::health::{self, Broken, Health};
use crate::http::{size_text, CANCELLED};
use crate::link::{Link, State, Step, Where};
use crate::modman::{self, Entry, Place, Removed};
use crate::northstar::*;
use crate::servers::{self as live, Plan, Server};
use crate::sys;
use crate::theme::{self, *};
use crate::thunderstore::{self, Catalog, Pick};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Key, Layout, Margin, Rect, RichText, Sense, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    Home,
    Servers,
    Mods,
    Versions,
    Network,
    Tools,
    Labs,
}

/// How long the game can take from being started to showing up as running for good.
const STARTING: Duration = Duration::from_secs(120);

const TABS: [(Tab, &str, &str); 7] = [
    (Tab::Home, icon::HOUSE, "Home"),
    (Tab::Servers, icon::SERVER, "Servers"),
    (Tab::Mods, icon::PUZZLE, "Mods"),
    (Tab::Versions, icon::LAYERS, "Versions"),
    (Tab::Network, icon::ACTIVITY, "Network"),
    (Tab::Tools, icon::WRENCH, "Tools"),
    (Tab::Labs, icon::BUG, "Labs & Bug Reports"),
];

/// Things that change files in the game folder, or start the game. Titanfall 2 has to be closed.
#[derive(Clone)]
pub enum Action {
    InstallRelease(Release),
    /// A PartyUp package zip from disk (offline installs).
    InstallZip(PathBuf),
    /// Northstar itself, from GitHub.
    InstallNorthstar(NorthstarRelease),
    /// Home's one button: Northstar, PartyUp, and last the manager itself (which restarts it).
    InstallEverything { northstar: Option<NorthstarRelease>, partyup: Option<Release>, manager: Option<Release> },
    Restore,
    Uninstall { remove_settings: bool },
    RemoveStrays,
    /// Thunderstore packages: installs and updates.
    GetMods { title: String, picks: Vec<Pick> },
    SwitchMod(Entry, bool),
    RemoveMod(Entry),
    UndoRemove(Removed),
    /// Gets in sync with a server, then starts the game and joins it.
    Join { server: Server, password: String, catalog: Option<Arc<Catalog>> },
    /// The game is running with everything the server needs: PartyUp joins from where you are.
    JoinNow { server: Server, password: String, link: Link, sync: bool },
    Play,
}

impl Action {
    fn describe(&self) -> String {
        match self {
            Action::InstallZip(p) => format!("Installing PartyUp from {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Action::InstallRelease(r) => format!("Installing PartyUp {}", r.label),
            Action::InstallNorthstar(n) => format!("Installing Northstar {}", n.version),
            Action::InstallEverything { .. } => "Installing everything".into(),
            Action::Restore => "Restoring the previous version".into(),
            Action::Uninstall { .. } => "Uninstalling PartyUp".into(),
            Action::RemoveStrays => "Removing old PartyUp copies".into(),
            Action::GetMods { title, .. } => title.clone(),
            Action::SwitchMod(e, on) => format!("Switching {} {}", e.title, if *on { "on" } else { "off" }),
            Action::RemoveMod(e) => format!("Removing {}", e.title),
            Action::UndoRemove(r) => format!("Putting {} back", r.title),
            Action::Join { server, .. } | Action::JoinNow { server, .. } => format!("Joining {}", server.name),
            Action::Play => "Starting Titanfall 2".into(),
        }
    }
}

/// What a finished job says and does.
#[derive(Default)]
pub struct Outcome {
    title: String,
    text: String,
    /// Remembered as the installed PartyUp version ("" clears it).
    label: Option<String>,
    then: Then,
}

#[derive(Default)]
enum Then {
    #[default]
    Nothing,
    /// The manager updated itself: start this exe and close.
    Restart(PathBuf),
    /// The game is starting, with this request to join waiting for it.
    Launched(Option<String>),
    /// PartyUp has the request to join; its state says how it goes.
    Asked(String),
    /// A bug report to show in its folder.
    Reveal(PathBuf),
}

fn done(title: impl Into<String>, text: impl Into<String>) -> Result<Outcome, String> {
    Ok(Outcome { title: title.into(), text: text.into(), ..Default::default() })
}

enum Msg {
    Log(String),
    Step(String, Option<f32>),
    Done(Result<Outcome, String>),
    Releases(Result<Vec<Release>, String>),
    Northstar(Result<NorthstarRelease, String>),
    Servers(Result<Vec<Server>, String>),
    Catalog(Result<Arc<Catalog>, String>, bool),
    Friends(Option<Vec<String>>),
    Icon(String, Option<egui::ColorImage>),
    Firewall(bool),
    /// Nothing if the check itself broke.
    Network(Option<NetCheck>),
}

/// Sends results to the window and wakes it up.
#[derive(Clone)]
struct Bus {
    tx: Sender<Msg>,
    ctx: egui::Context,
}

impl Bus {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }
}

/// What a job uses to report progress and notice Cancel.
struct Worker {
    bus: Bus,
    cancel: Arc<AtomicBool>,
}

impl Worker {
    fn step(&self, text: &str) {
        self.bus.send(Msg::Log(text.to_string()));
        self.bus.send(Msg::Step(text.to_string(), None));
    }
    fn launch<R>(&self, go: impl FnOnce(&Progress) -> R) -> R {
        go(&Progress { step: &|s| self.step(s), cancelled: &|| self.cancelled() })
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    /// Progress for one download, passed to the http functions.
    fn download(&self, what: &str) -> impl FnMut(u64, Option<u64>) -> bool + '_ {
        self.step(&format!("Downloading {what}"));
        let what = what.to_string();
        let mut last = Instant::now() - Duration::from_secs(1);
        move |so_far, total| {
            if last.elapsed() > Duration::from_millis(80) {
                last = Instant::now();
                let text = match total {
                    Some(t) => format!("Downloading {what}: {} of {}", size_text(so_far), size_text(t)),
                    None => format!("Downloading {what}: {}", size_text(so_far)),
                };
                self.bus.send(Msg::Step(text, total.map(|t| so_far as f32 / t.max(1) as f32)));
            }
            !self.cancelled()
        }
    }
}

struct Job {
    name: String,
    step: String,
    fraction: Option<f32>,
    cancel: Option<Arc<AtomicBool>>,
}

enum Modal {
    GameRunning(Action),
    ConfirmUninstall,
    Message { title: String, text: String },
}

struct Toast {
    title: String,
    text: String,
    good: bool,
    until: Instant,
    undo: Option<Removed>,
}

enum Picture {
    Loading,
    Ready(egui::TextureHandle),
    Missing,
}

/// What's missing or out of date.
#[derive(Default)]
pub struct Needs {
    northstar: Option<NorthstarRelease>,
    partyup: Option<Release>,
    manager: Option<Release>,
}

impl Needs {
    fn any(&self) -> bool {
        self.northstar.is_some() || self.partyup.is_some() || self.manager.is_some()
    }
}

pub struct App {
    bus: Bus,
    rx: Receiver<Msg>,

    // ---- this PC
    game: Option<PathBuf>,
    /// Whose mods to play with and manage: the game folder or a mod manager profile.
    place: Option<Place>,
    places: Vec<Place>,
    /// The version in PartyUp's manifest ("1.7.0"), and the full build label ("1.7.0-labs.1").
    installed: Option<String>,
    build: Option<String>,
    northstar: Option<String>,
    entries: Vec<Entry>,
    doubled: Vec<String>,
    health: Health,
    /// The mod that kept the game from loading last time.
    broken: Option<Broken>,
    /// Packages with a newer version on Thunderstore, and what each server takes to join. Worked
    /// out again whenever the mods, the catalog or the server list change.
    updates: Vec<(Entry, Pick)>,
    plans: HashMap<String, Plan>,
    running: Vec<String>,
    /// PartyUp in the game, if it's new enough to talk to, and what it says is going on there.
    link: Option<Link>,
    state: Option<State>,
    last_state: Instant,
    /// The request to join whose end gets a notice.
    asked: Option<String>,
    /// When the game was last up or being started.
    last_game: Instant,
    disabled: bool,
    backup: Option<String>,
    strays: usize,
    firewall: Option<bool>,
    steam: (bool, bool),
    ea: (bool, bool),
    last_refresh: Instant,
    last_scan: Instant,
    last_look: Instant,
    /// How the mods folder looked at the last scan.
    seen: (Option<PathBuf>, Vec<Option<std::time::SystemTime>>),

    // ---- online
    releases: Option<Result<Vec<Release>, String>>,
    checking_releases: bool,
    ns_latest: Option<Result<NorthstarRelease, String>>,
    checking_northstar: bool,
    servers: Option<Vec<Server>>,
    servers_error: Option<String>,
    checking_servers: bool,
    last_servers: Option<Instant>,
    catalog: Option<Arc<Catalog>>,
    catalog_error: Option<String>,
    checking_catalog: bool,
    friends: Option<Vec<String>>,
    checking_friends: bool,
    last_friends: Option<Instant>,

    // ---- the window
    tab: Tab,
    job: Option<Job>,
    log: Vec<String>,
    show_log: bool,
    modal: Option<Modal>,
    toasts: Vec<Toast>,
    pictures: HashMap<String, Picture>,
    want_picture: Sender<String>,
    /// When Play was pressed, for the drop on Home's picture.
    dropped: Option<Instant>,
    last_size: egui::Vec2,

    // ---- choices
    channel: String,
    manager_track: String,
    minimize: bool,
    /// First run: install everything once GitHub answers.
    auto_install: bool,
    remove_settings: bool,
    net: Option<NetCheck>,
    net_asked: bool,
    checking_net: bool,
    servers_ui: servers::View,
    mods_ui: mods::View,
    versions_ui: versions::View,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, game: Option<PathBuf>, auto_install: bool) -> App {
        theme::install(&cc.egui_ctx);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) {
                sys::tint_title_bar(w.hwnd.get(), [HULL.r(), HULL.g(), HULL.b()]);
            }
        }
        let (tx, rx) = channel();
        let bus = Bus { tx, ctx: cc.egui_ctx.clone() };
        let long_ago = Instant::now().checked_sub(Duration::from_secs(600)).unwrap_or_else(Instant::now);
        let mut app = App {
            want_picture: picture_loader(bus.clone()),
            bus,
            rx,
            game: None,
            place: None,
            places: Vec::new(),
            installed: None,
            build: None,
            northstar: None,
            entries: Vec::new(),
            doubled: Vec::new(),
            health: Health::default(),
            broken: None,
            updates: Vec::new(),
            plans: HashMap::new(),
            running: Vec::new(),
            link: None,
            state: None,
            last_state: long_ago,
            asked: None,
            last_game: long_ago,
            disabled: false,
            backup: None,
            strays: 0,
            firewall: None,
            steam: (false, false),
            ea: (false, false),
            last_refresh: long_ago,
            last_scan: long_ago,
            last_look: long_ago,
            seen: Default::default(),
            releases: None,
            checking_releases: false,
            ns_latest: None,
            checking_northstar: false,
            servers: None,
            servers_error: None,
            checking_servers: false,
            last_servers: None,
            catalog: None,
            catalog_error: None,
            checking_catalog: false,
            friends: None,
            checking_friends: false,
            last_friends: None,
            tab: Tab::Home,
            job: None,
            log: Vec::new(),
            show_log: false,
            modal: None,
            toasts: Vec::new(),
            pictures: HashMap::new(),
            dropped: None,
            last_size: egui::Vec2::ZERO,
            channel: default_channel(),
            manager_track: manager_track(),
            minimize: sys::setting("WhenPlaying").as_deref() == Some("minimize"),
            auto_install,
            remove_settings: false,
            net: None,
            net_asked: false,
            checking_net: false,
            servers_ui: Default::default(),
            mods_ui: Default::default(),
            versions_ui: Default::default(),
        };
        app.set_game(game);
        app.check_online();
        app.check_northstar();
        app.check_servers();
        app.check_catalog(false);
        let bus = app.bus.clone();
        std::thread::spawn(move || bus.send(Msg::Firewall(firewall_rule_exists())));
        if app.game.is_none() {
            app.log("Titanfall 2 wasn't found. Install it in Steam, or choose its folder on Home or under Tools > Folders.");
        } else if auto_install {
            let msg = format!("First run: Northstar and the newest PartyUp {} build install once GitHub answers.", app.channel);
            app.log(msg);
        }
        app
    }

    // ------------------------------------------------------------ this PC

    fn set_game(&mut self, game: Option<PathBuf>) {
        self.game = game;
        self.find_places();
        let saved = sys::setting("PlayWith").map(PathBuf::from);
        self.place = self.places.iter().find(|p| Some(&p.r2) == saved.as_ref()).or(self.places.first()).cloned();
        if let Some(p) = &self.place {
            modman::clean_up(&p.r2);
        }
        self.refresh();
        self.scan();
    }

    fn find_places(&mut self) {
        self.places = self.game.iter().map(|g| Place::game(g)).chain(if self.game.is_some() { modman::profiles() } else { Vec::new() }).collect();
        if let Some(p) = &self.place {
            if !self.places.contains(p) {
                self.place = self.places.first().cloned();
            }
        }
    }

    fn choose_place(&mut self, place: Place) {
        // The game folder is the default, so it isn't written down.
        sys::set_setting("PlayWith", &if place.manager.is_some() { place.r2.display().to_string() } else { String::new() });
        modman::clean_up(&place.r2);
        self.place = Some(place);
        self.refresh();
        self.scan();
    }

    /// The R2Northstar folder whose mods are played with.
    fn r2(&self) -> Option<PathBuf> {
        self.place.as_ref().map(|p| p.r2.clone())
    }

    /// Re-reads the install state from disk (cheap).
    fn refresh(&mut self) {
        self.last_refresh = Instant::now();
        let was_up = self.game_up();
        self.running = running_game_processes();
        self.northstar = self.game.as_deref().and_then(northstar_version);
        let root = self.place.as_ref().map(|p| p.root());
        self.installed = root.as_deref().and_then(installed_version);
        self.build = root.as_deref().and_then(installed_label);
        self.disabled = self.place.as_ref().map(|p| is_disabled(&p.r2)).unwrap_or(false) && self.installed.is_some();
        self.backup = root.as_deref().and_then(backup_label);
        self.strays = root.as_deref().map(|r| stray_copies(r).len()).unwrap_or(0);
        self.steam = (steam_installed(), steam_running());
        self.ea = (ea_installed(), ea_running());
        self.game_closed();
        if was_up && !self.game_up() {
            self.look_at_log();
        }
    }

    /// Tidies up once the game is closed: what PartyUp said last, and the join script an older
    /// PartyUp needs. That one waits a while, since the EA app can close the game and start it again.
    fn game_closed(&mut self) {
        if self.game_up() {
            self.last_game = Instant::now();
            return;
        }
        self.state = None;
        if let Some(l) = &self.link {
            l.forget_state();
        }
        if self.busy() || self.last_game.elapsed() < STARTING {
            return;
        }
        self.asked = None;
        if let Some(r2) = self.r2().filter(|r| live::join_script_left(r)) {
            live::clear_join(&r2);
        }
    }

    /// Reads what PartyUp says, and gives a notice when a request to join ends.
    fn listen(&mut self) {
        self.last_state = Instant::now();
        let Some(new) = self.link.as_ref().and_then(|l| l.state()) else { return };
        if self.state.as_ref() == Some(&new) {
            return;
        }
        if self.asked.as_ref() == Some(&new.ask) && !matches!(new.step, Step::Joining | Step::Asking) {
            self.asked = None;
            match new.step {
                Step::Joined => self.log(format!("Joined {}.", new.joining)),
                // PartyUp 1.7.0-labs.3 can miss that it got in, when the server has a long name.
                Step::Failed if new.in_match() && new.server == new.joining => self.log(format!("Joined {}.", new.joining)),
                Step::Failed => {
                    self.log(format!("Couldn't join {}: {}", new.joining, new.why));
                    self.toast("Couldn't Join", format!("{}\n{}", new.joining, new.why), false, None);
                }
                _ => self.log(format!("Didn't join {}.", new.joining)),
            }
        }
        self.state = Some(new);
    }

    /// Reads the installed mods.
    fn scan(&mut self) {
        (self.last_scan, self.last_look) = (Instant::now(), Instant::now());
        self.seen = (self.r2(), self.r2().map(|r| modman::fingerprint(&r)).unwrap_or_default());
        self.entries = self.r2().map(|r| modman::installed(&r)).unwrap_or_default();
        // PartyUp's folder only says "1.7.0": show the full build label here too.
        if let Some(label) = &self.build {
            self.entries.iter_mut().filter(|e| e.is_partyup() && e.package.is_some()).for_each(|e| e.version = label.clone());
        }
        self.doubled = modman::doubled(&self.entries);
        self.look_at_log();
        self.link = self.r2().and_then(|r| Link::find(&r, &self.entries));
        self.work_out();
    }

    /// Did a mod keep the game from loading? A PartyUp build that did isn't offered as an update again.
    fn look_at_log(&mut self) {
        let now = self.r2().and_then(|r| self.health.check(&r)).filter(|b| health::culprit(b, &self.entries).is_some());
        if now == self.broken {
            return;
        }
        self.broken = now;
        let Some(broken) = &self.broken else { return };
        let ours = broken.name == MOD_NAME;
        let what = match (ours, &self.build) {
            (true, Some(build)) => {
                save_bad_build(build);
                format!("PartyUp {build}")
            }
            _ => broken.name.clone(),
        };
        let title = if broken.menus { "The Game's Menus Didn't Load" } else { "Your Last Match Didn't Load" };
        self.log(format!("{title}: {what}."));
        if self.tab != Tab::Home {
            self.toast(title, format!("It was {what}. See Home for what you can do."), false, None);
        }
    }

    fn game_up(&self) -> bool {
        self.running.iter().any(|n| n != "the PartyUp helper")
    }

    /// How the installed PartyUp relates to GitHub's releases and the channel you picked.
    fn standing(&self) -> Option<Standing> {
        let list = self.releases.as_ref().and_then(|r| r.as_ref().ok()).map(|l| l.as_slice());
        self.build.as_deref().map(|b| Channels::standing(b, &self.channel, list))
    }

    fn on_labs(&self) -> bool {
        self.build.as_deref().map(|l| channel_of(&l) == "labs").unwrap_or(false)
    }

    fn pick_folder(&mut self) {
        let Some(picked) = sys::pick_folder("Select your Titanfall 2 folder (the one with Titanfall2.exe)", self.game.as_deref()) else { return };
        let is_r2 = picked.file_name().map(|n| n.eq_ignore_ascii_case("R2Northstar")).unwrap_or(false);
        let game = if is_r2 { picked.parent().map(Path::to_path_buf).unwrap_or(picked) } else { picked };
        if is_titanfall_dir(&game) {
            save_game_dir(&game);
            self.log(format!("Titanfall 2 folder: {}", game.display()));
            self.set_game(Some(game));
        } else {
            self.error("Titanfall 2 Isn't in That Folder", format!("{}\n\nPick the Titanfall 2 folder: the one that contains Titanfall2.exe.", game.display()));
        }
    }

    // ------------------------------------------------------------ online

    fn channels(&self) -> Option<Channels> {
        self.releases.as_ref().and_then(|r| r.as_ref().ok()).map(|r| Channels::from(r.as_slice()))
    }

    fn check_online(&mut self) {
        if !self.checking_releases {
            self.checking_releases = true;
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Releases(fetch_releases_timeout(20))));
        }
    }

    fn check_northstar(&mut self) {
        if !self.checking_northstar {
            self.checking_northstar = true;
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Northstar(northstar_latest())));
        }
    }

    /// Runs next to everything else, so you can still play or install in the meantime.
    fn check_network(&mut self) {
        self.net_asked = true;
        if !self.checking_net {
            self.checking_net = true;
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Network(std::panic::catch_unwind(network_check).ok())));
        }
    }

    fn check_servers(&mut self) {
        if !self.checking_servers {
            self.checking_servers = true;
            self.last_servers = Some(Instant::now());
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Servers(live::fetch_servers())));
        }
    }

    /// Shows the catalog from disk straight away, then downloads a new one if that's old.
    fn check_catalog(&mut self, force: bool) {
        if self.checking_catalog {
            return;
        }
        self.checking_catalog = true;
        let (bus, have) = (self.bus.clone(), self.catalog.is_some());
        std::thread::spawn(move || {
            let saved = if have { None } else { Catalog::from_disk().map(Arc::new) };
            let fresh = saved.as_ref().map(|c| c.is_fresh()).unwrap_or(false) && !force;
            if let Some(c) = saved {
                bus.send(Msg::Catalog(Ok(c), !fresh));
            }
            if !fresh {
                bus.send(Msg::Catalog(Catalog::download().map(Arc::new), false));
            }
        });
    }

    fn check_friends(&mut self) {
        if !self.checking_friends {
            self.checking_friends = true;
            self.last_friends = Some(Instant::now());
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Friends(crate::friends::playing())));
        }
    }

    /// A mod's icon, loading it the first time it's asked for.
    fn picture(&mut self, url: &str) -> Option<egui::TextureHandle> {
        match self.pictures.get(url) {
            Some(Picture::Ready(t)) => Some(t.clone()),
            Some(_) => None,
            None => {
                let ok = url.starts_with("https://") && self.want_picture.send(url.to_string()).is_ok();
                self.pictures.insert(url.to_string(), if ok { Picture::Loading } else { Picture::Missing });
                None
            }
        }
    }

    /// What Home's button works from.
    fn needs(&self) -> Needs {
        let target = self.channels().and_then(|c| c.newest_on(&self.channel)).filter(|r| self.build.is_none() || !held_back(&r.label, bad_build().as_deref()));
        let partyup = target.filter(|r| self.build.as_deref().map(|h| version_cmp(&r.label, h).is_gt()).unwrap_or(true));
        let latest = self.ns_latest.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let northstar = latest.filter(|n| self.northstar.as_deref().map(|h| version_cmp(&n.version, h).is_gt()).unwrap_or(true));
        let manager = self.releases.as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| Channels::manager_update(l, &self.manager_track));
        Needs { northstar, partyup, manager }
    }

    /// Packages with a newer version on Thunderstore. PartyUp updates come from Home, by channel.
    fn find_updates(&self) -> Vec<(Entry, Pick)> {
        let Some(c) = &self.catalog else { return Vec::new() };
        let mut out: Vec<(Entry, Pick)> = Vec::new();
        for e in self.entries.iter().filter(|e| !e.is_partyup()) {
            let Some(id) = &e.package else { continue };
            // With several versions installed on purpose (for servers), only the newest counts.
            let newest = !self.entries.iter().filter_map(|o| o.package.as_ref()).any(|o| o.same_package(id) && version_cmp(&o.version, &id.version).is_gt());
            if let (true, Some((p, v))) = (newest, c.update_for(id)) {
                if let Some(new) = p.id(v) {
                    out.push((e.clone(), Pick { id: new, url: v.url.clone(), size: v.size, sha256: None, needs_mod: None }));
                }
            }
        }
        out
    }

    fn work_out(&mut self) {
        self.updates = self.find_updates();
        self.plans = self.servers.iter().flatten().map(|s| (s.id.clone(), Plan::new(s, &self.entries, self.catalog.as_deref()))).collect();
    }

    // ------------------------------------------------------------ messages

    fn log(&mut self, line: impl Into<String>) {
        if self.log.len() > 300 {
            self.log.remove(0);
        }
        self.log.push(line.into());
    }

    fn error(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.modal = Some(Modal::Message { title: title.into(), text: text.into() });
    }

    fn toast(&mut self, title: impl Into<String>, text: impl Into<String>, good: bool, undo: Option<Removed>) {
        let secs = if undo.is_some() || !good { 10 } else { 6 };
        self.toasts.push(Toast { title: title.into(), text: text.into(), good, until: Instant::now() + Duration::from_secs(secs), undo });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    // ------------------------------------------------------------ jobs

    fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn spawn_job(&mut self, name: &str, can_cancel: bool, work: impl FnOnce(&Worker) -> Result<Outcome, String> + Send + 'static) {
        self.log(format!("{name}..."));
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = Worker { bus: self.bus.clone(), cancel: cancel.clone() };
        self.job = Some(Job { name: name.to_string(), step: String::new(), fraction: None, cancel: can_cancel.then_some(cancel) });
        std::thread::spawn(move || {
            // A bug in a job must not leave the window waiting forever.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&worker))).unwrap_or_else(|_| Err("The manager hit a bug while doing that. Please make a bug report.".into()));
            worker.bus.send(Msg::Done(result));
        });
    }

    /// Starts an action, first asking to close Titanfall 2 if it's running.
    fn start(&mut self, action: Action) {
        self.go(action, false);
    }

    /// `close`: you said yes to closing Titanfall 2 for this.
    fn go(&mut self, action: Action, close: bool) {
        let (Some(game), Some(place)) = (self.game.clone(), self.place.clone()) else {
            self.error("Titanfall 2 Not Found", "Choose your Titanfall 2 folder on the Home tab first.");
            return;
        };
        if self.busy() {
            return;
        }
        // Updating only the manager doesn't touch the game's files, and neither does asking PartyUp.
        let manager_only = matches!(&action, Action::InstallEverything { northstar: None, partyup: None, .. } | Action::JoinNow { .. });
        self.running = running_game_processes();
        let close = close && self.game_up();
        if !manager_only {
            if close {
                sys::kill(&["titanfall2.exe", "northstarlauncher.exe"]);
            } else if self.game_up() {
                self.modal = Some(Modal::GameRunning(action));
                return;
            }
            // Its files are replaced or it's about to be started again by the game.
            sys::kill(&["partyupsteam.exe"]);
        }
        if let Action::SwitchMod(..) | Action::RemoveMod(_) | Action::UndoRemove(_) = &action {
            if close {
                if let Err(e) = wait_until_closed() {
                    return self.error("That Didn't Work", e);
                }
            }
            return self.instant(action, &place.r2);
        }
        if matches!(action, Action::Play | Action::Join { .. }) {
            (self.dropped, self.last_game) = (Some(Instant::now()), Instant::now());
        }
        let can_cancel = matches!(
            action,
            Action::InstallRelease(_) | Action::InstallNorthstar(_) | Action::InstallEverything { .. } | Action::GetMods { .. } | Action::Join { .. } | Action::JoinNow { .. } | Action::Play
        );
        let name = action.describe();
        self.spawn_job(&name, can_cancel, move |w| {
            if close {
                w.step("Closing Titanfall 2");
                wait_until_closed()?;
            }
            run(w, action, &game, &place)
        });
    }

    /// Mod switches and removals: done on the spot.
    fn instant(&mut self, action: Action, r2: &Path) {
        match action {
            Action::SwitchMod(entry, on) => match modman::switch(r2, &entry, on) {
                Ok(()) => {
                    live::forget_undo(r2, &entry);
                    if entry.is_partyup() && !on {
                        crate::northstar::discord_back_on(r2);
                    }
                    self.log(format!("{} is {}.", entry.title, if on { "on" } else { "off" }));
                }
                Err(e) => self.error("Couldn't Switch That Mod", e),
            },
            Action::RemoveMod(entry) => match modman::remove(r2, &entry) {
                Ok(removed) => {
                    if entry.is_partyup() {
                        crate::northstar::discord_back_on(r2);
                    }
                    self.log(format!("Removed {} {}.", entry.title, entry.version));
                    self.toast(format!("{} Removed", entry.title), "", true, Some(removed));
                }
                Err(e) => self.error("Couldn't Remove That Mod", e),
            },
            Action::UndoRemove(removed) => match modman::undo_remove(&removed) {
                Ok(()) => {
                    self.log(format!("{} is back.", removed.title));
                    self.toast(format!("{} Is Back", removed.title), "", true, None);
                }
                Err(e) => self.error("Couldn't Put That Mod Back", e),
            },
            _ => {}
        }
        self.refresh();
        self.scan();
    }

    fn first_run_install(&mut self) {
        if !self.auto_install || self.releases.is_none() || self.ns_latest.is_none() || self.busy() || self.game.is_none() {
            return;
        }
        self.auto_install = false;
        let n = self.needs();
        if n.northstar.is_some() || n.partyup.is_some() {
            self.start(Action::InstallEverything { northstar: n.northstar, partyup: n.partyup, manager: None });
        } else if self.installed.is_none() {
            let msg = format!("No {} build is online right now. Pick another channel on Versions, or use Tools > Install from a Zip File.", self.channel);
            self.log(msg);
        }
    }

    // ------------------------------------------------------------ every frame

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(s) => self.log(s),
                Msg::Step(text, fraction) => {
                    if let Some(j) = &mut self.job {
                        (j.step, j.fraction) = (text, fraction);
                    }
                }
                Msg::Done(result) => self.finished(ctx, result),
                Msg::Releases(r) => {
                    self.checking_releases = false;
                    self.log(match &r {
                        Ok(l) => format!("Checked GitHub: {} PartyUp release{} found.", l.len(), if l.len() == 1 { "" } else { "s" }),
                        Err(e) => format!("Couldn't check for PartyUp updates: {e}"),
                    });
                    // Keep an older list if this check failed.
                    if r.is_ok() || !matches!(self.releases, Some(Ok(_))) {
                        self.releases = Some(r);
                    }
                    self.first_run_install();
                }
                Msg::Northstar(r) => {
                    self.checking_northstar = false;
                    self.log(match &r {
                        Ok(n) => format!("Checked GitHub: Northstar {} is the newest.", n.version),
                        Err(e) => format!("Couldn't check for Northstar updates: {e}"),
                    });
                    if r.is_ok() || !matches!(self.ns_latest, Some(Ok(_))) {
                        self.ns_latest = Some(r);
                    }
                    self.first_run_install();
                }
                Msg::Servers(r) => {
                    self.checking_servers = false;
                    match r {
                        Ok(list) => {
                            (self.servers, self.servers_error) = (Some(list), None);
                            self.work_out();
                        }
                        Err(e) => {
                            if self.servers_error.is_none() {
                                self.log(format!("Couldn't load the server list: {e}"));
                            }
                            self.servers_error = Some(e);
                        }
                    }
                }
                Msg::Catalog(r, more) => {
                    self.checking_catalog = more;
                    match r {
                        Ok(c) => {
                            if !more {
                                self.log(format!("Thunderstore: {} Northstar mods.", c.packages.len()));
                            }
                            (self.catalog, self.catalog_error) = (Some(c), None);
                            self.mods_ui.stale();
                            self.work_out();
                        }
                        Err(e) => {
                            self.log(format!("Couldn't load Thunderstore's mods: {e}"));
                            self.catalog_error = Some(e);
                        }
                    }
                }
                Msg::Friends(f) => (self.checking_friends, self.friends) = (false, f),
                Msg::Icon(url, image) => {
                    let p = match image {
                        Some(i) => Picture::Ready(ctx.load_texture(&url, i, egui::TextureOptions::LINEAR)),
                        None => Picture::Missing,
                    };
                    self.pictures.insert(url, p);
                }
                Msg::Firewall(b) => self.firewall = Some(b),
                Msg::Network(n) => {
                    self.checking_net = false;
                    match n {
                        Some(n) => {
                            self.log("Network check finished.");
                            self.net = Some(n);
                        }
                        None => self.toast("The Check Didn't Finish", "Try again. If it keeps happening, make a bug report.", false, None),
                    }
                }
            }
        }
    }

    fn finished(&mut self, ctx: &egui::Context, result: Result<Outcome, String>) {
        let name = self.job.take().map(|j| j.name).unwrap_or_default();
        self.refresh();
        self.scan();
        let out = match result {
            Ok(out) => out,
            Err(e) if e == CANCELLED => {
                self.dropped = None;
                self.log(format!("Cancelled: {name}."));
                self.toast("Cancelled", format!("{name} was stopped."), true, None);
                return;
            }
            Err(e) => {
                self.dropped = None;
                self.log(format!("Failed: {}", e.replace('\n', " ")));
                self.error("That Didn't Work", e);
                return;
            }
        };
        if let Some(l) = &out.label {
            save_label(l);
        }
        if let Some(g) = &self.game {
            save_game_dir(g);
        }
        match out.then {
            Then::Nothing => {
                self.log(format!("Done: {}.", out.title));
                self.toast(out.title, out.text, true, None);
            }
            Then::Asked(ask) => {
                self.asked = Some(ask);
                self.listen();
            }
            Then::Launched(ask) => {
                (self.asked, self.last_game) = (ask, Instant::now());
                self.log(out.title.clone());
                self.toast(out.title, out.text, true, None);
                if self.minimize {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Then::Reveal(path) => {
                self.log(format!("Saved {}", path.display()));
                sys::reveal_file(&path);
                self.toast(out.title, out.text, true, None);
            }
            Then::Restart(exe) => {
                self.log("The new PartyUp Manager is in place. Restarting...");
                // The new manager deletes this one once it has closed.
                let mut cmd = std::process::Command::new(&exe);
                cmd.arg("/manager");
                if let Ok(me) = std::env::current_exe() {
                    cmd.arg("/replace").arg(me);
                }
                match cmd.spawn() {
                    Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.error("Couldn't Start the New Manager", format!("It's saved here, so you can start it yourself:\n{}\n\n{e}", exe.display())),
                }
            }
        }
    }

    /// Looks at the folder, the game and the internet again when it's time to.
    fn keep_fresh(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        // While you play, the manager stays out of the way: no downloads, and only a look now and
        // then whether the game is still open. It catches up as soon as you come back to it.
        let quiet = self.game_up() && !focused && !self.busy() && self.asked.is_none();
        if !self.busy() {
            if self.last_refresh.elapsed() > Duration::from_secs(if quiet { 5 } else { 2 }) {
                self.refresh();
            }
            if !quiet && self.last_look.elapsed() > Duration::from_secs(5) {
                self.last_look = Instant::now();
                self.find_places();
                let now = (self.r2(), self.r2().map(|r| modman::fingerprint(&r)).unwrap_or_default());
                if now != self.seen || self.last_scan.elapsed() > Duration::from_secs(60) {
                    self.scan();
                } else {
                    self.look_at_log();
                }
            }
        }
        // The list matters most while it's on screen.
        let watching = matches!(self.tab, Tab::Home | Tab::Servers) && focused;
        let every = Duration::from_secs(if watching { 30 } else { 180 });
        if !quiet && self.last_servers.map(|t| t.elapsed() > every).unwrap_or(true) {
            self.check_servers();
        }
        if watching && self.steam.1 && self.last_friends.map(|t| t.elapsed() > Duration::from_secs(60)).unwrap_or(true) {
            self.check_friends();
        }
        if !self.steam.1 {
            self.friends = None;
        }
        if self.game_up() {
            self.dropped = None;
            if self.last_state.elapsed() > Duration::from_millis(900) {
                self.listen();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(if quiet { 5000 } else { 1000 }));
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            return;
        }
        let numbers = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7];
        for (k, (tab, _, _)) in numbers.into_iter().zip(TABS) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k)) {
                self.tab = tab;
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F5)) {
            self.check_everything();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.servers_ui.close();
            self.mods_ui.close();
        }
    }

    /// Home's Check for Updates, and F5: everything again, on this PC and online.
    fn check_everything(&mut self) {
        // A game that was moved, or installed since. Not during a job, which is working in there.
        if !self.busy() && !self.game.as_deref().map(is_titanfall_dir).unwrap_or(false) {
            let found = saved_game_dir().filter(|g| is_titanfall_dir(g)).or_else(|| find_titanfall().filter(|g| is_titanfall_dir(g)));
            if found != self.game {
                self.set_game(found);
            }
        }
        self.check_online();
        self.check_northstar();
        self.check_servers();
        self.check_catalog(true);
        if self.steam.1 {
            self.check_friends();
        }
        self.find_places();
        self.refresh();
        self.scan();
    }

    // ------------------------------------------------------------ the frame around the pages

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            paint_mark(ui.painter(), r);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("PartyUp").font(display(20.0)));
                ui.label(small("Manager"));
            });
        });
        ui.add_space(20.0);

        let populated = self.servers.as_ref().map(|s| s.iter().filter(|s| s.players > 0).count()).unwrap_or(0);
        let updates = self.updates.len();
        let needs = self.needs().any();
        for (tab, glyph, name) in TABS {
            let on = self.tab == tab;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
            let hot = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
            let p = ui.painter();
            p.rect_filled(rect, 0.0, if on { PANEL } else { mix(RAIL, PANEL, hot * 0.6) });
            if on {
                p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, AMBER);
            }
            let c = if on { TEXT } else { mix(MIST, TEXT, hot) };
            p.text(pos2(rect.left() + 32.0, rect.center().y), Align2::CENTER_CENTER, glyph, icons(17.0), if on { AMBER } else { c });
            p.text(pos2(rect.left() + 54.0, rect.center().y), Align2::LEFT_CENTER, name, semibold(14.5), c);
            // Counts: servers with players, and what has an update.
            let badge = match tab {
                Tab::Home if needs => Some(("!".to_string(), true)),
                Tab::Servers if populated > 0 => Some((populated.to_string(), false)),
                Tab::Mods if updates > 0 => Some((updates.to_string(), true)),
                _ => None,
            };
            if let Some((text, loud)) = badge {
                let g = p.layout_no_wrap(text, semibold(12.0), if loud { INK } else { MIST });
                let r = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2((g.size().x + 12.0).max(20.0), 19.0));
                p.rect_filled(r, 9.5, if loud { AMBER } else { PLATE });
                p.galley(r.center() - g.size() / 2.0, g, TEXT);
            }
            if resp.has_focus() {
                p.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(1.5, TEXT), egui::StrokeKind::Inside);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = tab;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(14.0);
            egui::Frame::new().inner_margin(Margin::symmetric(14, 0)).show(ui, |ui| {
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.play_button(ui);
                    if self.places.len() > 1 {
                        self.place_picker(ui, "rail_place", ui.available_width());
                        ui.label(small("Playing With"));
                    }
                });
            });
        });
    }

    fn ready(&self) -> bool {
        self.game.is_some() && self.northstar.is_some() && self.steam.0 && self.ea.0
    }

    fn play_button(&mut self, ui: &mut egui::Ui) {
        let up = self.game_up();
        let starting = matches!(&self.job, Some(j) if j.name == Action::Play.describe() || j.name.starts_with("Joining"));
        if up {
            if btn(Kind::Primary, "Back to Game").icon(icon::GAMEPAD).size(54.0, 18.0).width(ui.available_width()).tip("Brings Titanfall 2 to the front.").clicked(ui) {
                sys::show_game();
            }
            return;
        }
        let tip = if !self.ready() {
            "Install what's missing on Home first."
        } else {
            "Starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar."
        };
        let b = btn(Kind::Primary, if starting { "Starting" } else { "Play" }).icon(icon::PLAY).size(54.0, 21.0).width(ui.available_width()).enabled(self.ready() && !self.busy()).tip(tip);
        if b.clicked(ui) {
            self.start(Action::Play);
        }
    }

    fn place_picker(&mut self, ui: &mut egui::Ui, id: &str, width: f32) {
        let Some(mut now) = self.place.clone() else { return };
        let options: Vec<(Place, String)> = self.places.iter().map(|p| (p.clone(), p.label())).collect();
        if select(ui, id, width, &mut now, &options) {
            self.choose_place(now);
        }
    }

    /// The strip at the bottom: what's happening now, and the activity log.
    fn strip(&mut self, ui: &mut egui::Ui) {
        let top = Rect::from_min_size(ui.max_rect().left_top(), vec2(ui.max_rect().width(), 3.0));
        if let Some(j) = &self.job {
            progress(ui, top, j.fraction, AMBER);
        }
        ui.horizontal(|ui| {
            ui.set_height(38.0);
            ui.add_space(18.0);
            let mut stop = false;
            match &self.job {
                Some(j) => {
                    ui.add(egui::Spinner::new().size(15.0).color(AMBER));
                    line(ui, ui.available_width() - 260.0, if j.step.is_empty() { &j.name } else { &j.step }, semibold(14.0), TEXT);
                    if let Some(c) = &j.cancel {
                        if c.load(Ordering::Relaxed) {
                            ui.label(weak("Stopping..."));
                        } else {
                            stop = btn(Kind::Quiet, "Cancel").size(28.0, 13.5).clicked(ui);
                        }
                    }
                }
                None => {
                    let last = self.log.last().cloned().unwrap_or_else(|| "Ready".into());
                    line(ui, ui.available_width() - 150.0, &last, body(13.0), MIST);
                }
            }
            if stop {
                if let Some(c) = self.job.as_ref().and_then(|j| j.cancel.as_ref()) {
                    c.store(true, Ordering::Relaxed);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                if btn(Kind::Quiet, if self.show_log { "Hide Activity" } else { "Activity" }).icon(icon::HISTORY).size(28.0, 13.5).clicked(ui) {
                    self.show_log = !self.show_log;
                }
            });
        });
        if self.show_log {
            egui::Frame::new().inner_margin(Margin { left: 18, right: 8, top: 0, bottom: 10 }).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(150.0).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for line in &self.log {
                        ui.add(egui::Label::new(small(line)).selectable(true).wrap());
                    }
                });
            });
        }
    }

    fn show_toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let (mut close, mut undo) = (None, None);
        let lift = if self.show_log { -220.0 } else { -56.0 };
        egui::Area::new(egui::Id::unique("toasts")).order(egui::Order::Foreground).anchor(Align2::LEFT_BOTTOM, vec2(232.0, lift)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (i, t) in self.toasts.iter().enumerate() {
                let color = if t.good { GOOD } else { BAD };
                let r = egui::Frame::new().fill(PLATE).stroke(Stroke::new(1.0, LINE)).shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) }).inner_margin(Margin { left: 18, right: 8, top: 10, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(330.0);
                    ui.horizontal(|ui| {
                        ui.label(glyph(if t.good { icon::OK } else { icon::FAIL }, 17.0, color));
                        line(ui, ui.available_width() - 40.0, &t.title, semibold(14.5), TEXT);
                        if icon_btn(icon::X, "Close").size(26.0, 11.0).width(26.0).clicked(ui) {
                            close = Some(i);
                        }
                    });
                    if !t.text.is_empty() {
                        ui.label(weak(&t.text));
                    }
                    if t.undo.is_some() && btn(Kind::Action, "Undo").icon(icon::UNDO).size(30.0, 13.5).clicked(ui) {
                        undo = Some(i);
                    }
                });
                let r = r.response.rect;
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0.0, color);
            }
        });
        if let Some(i) = undo {
            if let Some(r) = self.toasts.remove(i).undo {
                self.start(Action::UndoRemove(r));
            }
        } else if let Some(i) = close {
            self.toasts.remove(i);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.modal.take() else { return };
        let mut keep = true;
        let (mut next, mut close) = (None, false);
        let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).inner_margin(Margin::same(24)).shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(140) });
        let shown = egui::Modal::new(egui::Id::unique("dialog")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            let title = |ui: &mut egui::Ui, t: &str| {
                ui.label(RichText::new(t).font(display(20.0)));
            };
            match &modal {
                Modal::GameRunning(action) => {
                    title(ui, "Titanfall 2 Is Running");
                    ui.label(match action {
                        Action::Join { server, .. } if self.plans.get(&server.id).is_some_and(|p| p.changes()) => format!("{} needs other mods than the ones that are on now, and those only load when the game starts. It opens again and joins by itself.", server.name),
                        Action::Join { .. } => "Only PartyUp 1.7 and newer can join from here while the game is open. Titanfall 2 opens again and joins by itself.".into(),
                        _ => "Northstar keeps its mods and settings in use while the game is open, so it has to be closed for this.".to_string(),
                    });
                    let party = self.state.as_ref().is_some_and(|s| s.party > 1);
                    ui.label(if party { "Anything unsaved in a match is lost, and you leave your party." } else { "Anything unsaved in a match is lost." });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(Kind::Primary, "Close Titanfall 2 and Continue").clicked(ui) {
                            (next, close) = (Some(action.clone()), true);
                            keep = false;
                        }
                        if btn(Kind::Plain, "Cancel").clicked(ui) {
                            keep = false;
                        }
                    });
                }
                Modal::ConfirmUninstall => {
                    title(ui, "Uninstall PartyUp?");
                    ui.label(format!("This removes PartyUp from:\n{}", self.place.as_ref().map(|p| p.root().display().to_string()).unwrap_or_default()));
                    if self.remove_settings {
                        ui.label(RichText::new("Your settings, favorites and recent players are removed too.").color(STAR));
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(Kind::Danger, "Uninstall PartyUp").clicked(ui) {
                            next = Some(Action::Uninstall { remove_settings: self.remove_settings });
                            keep = false;
                        }
                        if btn(Kind::Plain, "Cancel").clicked(ui) {
                            keep = false;
                        }
                    });
                }
                Modal::Message { title: t, text } => {
                    title(ui, t);
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| ui.add(egui::Label::new(text).selectable(true).wrap()));
                    ui.add_space(4.0);
                    if btn(Kind::Plain, "OK").width(90.0).clicked(ui) {
                        keep = false;
                    }
                }
            }
        });
        if keep && !shown.should_close() {
            self.modal = Some(modal);
        }
        if let Some(a) = next {
            self.go(a, close);
        }
    }
}

/// After closing Titanfall 2: its files are free once its programs are gone.
fn wait_until_closed() -> Result<(), String> {
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(200));
        if running_game_processes().is_empty() {
            // Windows lets go of the files a moment later.
            std::thread::sleep(Duration::from_millis(500));
            return Ok(());
        }
    }
    Err("Titanfall 2 didn't close. Close it yourself, then try again. If you started it as administrator, start the manager the same way.".into())
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive(ctx);
        self.keep_fresh(ctx);
        self.keys(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::left("sidebar").exact_size(214.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(RAIL)).show(ui, |ui| self.sidebar(ui));
        egui::Panel::bottom("strip").resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(RAIL)).show(ui, |ui| self.strip(ui));
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(HULL)).show(ui, |ui| {
            let page = egui::Frame::new().inner_margin(Margin { left: 26, right: 26, top: 16, bottom: 0 });
            match self.tab {
                // Home draws its picture edge to edge.
                Tab::Home => self.home(ui),
                Tab::Servers => page.show(ui, |ui| self.servers_page(ui)).inner,
                Tab::Mods => page.show(ui, |ui| self.mods_page(ui)).inner,
                Tab::Versions => page.show(ui, |ui| self.versions_page(ui)).inner,
                Tab::Network => page.show(ui, |ui| self.network_page(ui)).inner,
                Tab::Tools => page.show(ui, |ui| self.tools_page(ui)).inner,
                Tab::Labs => page.show(ui, |ui| self.labs_page(ui)).inner,
            }
        });
        self.show_toasts(&ctx);
        self.dialogs(&ctx);

        // Remember the window's size for next time.
        let (size, maximized) = ctx.input(|i| (i.content_rect().size(), i.viewport().maximized.unwrap_or(false)));
        if !maximized && (size - self.last_size).length() > 1.0 {
            if self.last_size != egui::Vec2::ZERO {
                sys::set_setting("WindowSize", &format!("{:.0}x{:.0}", size.x, size.y));
            }
            self.last_size = size;
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        HULL.to_normalized_gamma_f32()
    }
}

/// The window size from last time, if it still makes sense.
pub fn saved_size() -> Option<[f32; 2]> {
    let s = sys::setting("WindowSize")?;
    let (w, h) = s.split_once('x')?;
    let (w, h): (f32, f32) = (w.parse().ok()?, h.parse().ok()?);
    ((960.0..=4000.0).contains(&w) && (620.0..=2400.0).contains(&h)).then_some([w, h])
}

// ---------------------------------------------------------------- the work itself

/// Runs an action on a job's thread. `place` is where PartyUp and the mods live.
fn run(w: &Worker, action: Action, game: &Path, place: &Place) -> Result<Outcome, String> {
    let root = place.root();
    let labelled = |title: String, label: &str| Ok(Outcome { title, text: "Press Play. Your party is under Party in the lobby.".into(), label: Some(label.to_string()), ..Default::default() });
    match action {
        Action::InstallZip(path) => {
            let (data, label) = read_package_zip(&path)?;
            install_zip(&root, &data)?;
            labelled(format!("PartyUp {label} Installed"), &label)
        }
        Action::InstallRelease(rel) => {
            let data = download(&rel.zip_url, &mut w.download(&format!("PartyUp {}", rel.label)))?;
            w.step("Installing PartyUp");
            install_zip(&root, &data)?;
            labelled(format!("PartyUp {} Installed", rel.label), &rel.label)
        }
        Action::InstallNorthstar(n) => {
            let data = download_northstar(&n.zip_url, &mut w.download(&format!("Northstar {}", n.version)))?;
            w.step("Installing Northstar");
            install_northstar(game, &data)?;
            done(format!("Northstar {} Installed", n.version), "Your other mods, PartyUp and launch options were kept.")
        }
        Action::InstallEverything { northstar, partyup, manager } => {
            let mut finished: Vec<String> = Vec::new();
            let with_done = |e: String, finished: &[String]| if finished.is_empty() || e == CANCELLED { e } else { format!("{e}\n\nInstalled before that: {}.", finished.join(", ")) };
            if let Some(n) = northstar {
                let data = download_northstar(&n.zip_url, &mut w.download(&format!("Northstar {}", n.version)))?;
                w.step("Installing Northstar");
                install_northstar(game, &data)?;
                finished.push(format!("Northstar {}", n.version));
            }
            let mut label = None;
            if let Some(r) = partyup {
                let data = download(&r.zip_url, &mut w.download(&format!("PartyUp {}", r.label))).map_err(|e| with_done(e, &finished))?;
                w.step("Installing PartyUp");
                install_zip(&root, &data).map_err(|e| with_done(e, &finished))?;
                save_label(&r.label);
                finished.push(format!("PartyUp {}", r.label));
                label = Some(r.label);
            }
            if let Some(m) = manager {
                // The manager goes last: it restarts into the new version.
                save_game_dir(game);
                let exe = self_update(&m.manager_url, &m.manager_version, &mut w.download(&format!("PartyUp Manager {}", m.manager_version))).map_err(|e| with_done(e, &finished))?;
                return Ok(Outcome { label, then: Then::Restart(exe), ..Default::default() });
            }
            Ok(Outcome { title: "Everything Is Installed".into(), text: if finished.is_empty() { "It was all up to date already.".into() } else { format!("{}. Press Play when you're ready.", finished.join(" and ")) }, label, then: Then::Nothing })
        }
        Action::Restore => {
            let v = restore_backup(&root)?;
            labelled(format!("PartyUp {v} Is Back"), &v)
        }
        Action::Uninstall { remove_settings } => {
            uninstall(&root)?;
            if remove_settings {
                if let Some(dir) = sys::roaming_data() {
                    let _ = std::fs::remove_dir_all(dir.join("PartyUp"));
                }
            }
            Ok(Outcome { title: "PartyUp Uninstalled".into(), label: Some(String::new()), ..Default::default() })
        }
        Action::RemoveStrays => {
            let strays = stray_copies(&root);
            let removed = strays.iter().filter(|p| std::fs::remove_dir_all(p).is_ok()).count();
            done("Old Copies Removed", format!("{removed} of {}.", strays.len()))
        }
        Action::GetMods { title, picks } => {
            let names = get_mods(w, &place.r2, &picks, true)?;
            let verb = if title.starts_with("Updating") { "Updated" } else { "Installed" };
            match names.as_slice() {
                [one] => done(format!("{one} {verb}"), ""),
                all => done(format!("{} Mods {verb}", all.len()), format!("{}.", all.join(", "))),
            }
        }
        Action::Join { server, password, catalog } => {
            let r2 = &place.r2;
            // Start from your own choices, not from what the last server needed.
            live::restore_after_join(r2, &modman::installed(r2))?;
            let before = live::states_of(&modman::installed(r2));
            let ask = match join(w, &server, &password, catalog.as_deref(), &before, game, place) {
                Ok(ask) => ask,
                Err(e) => {
                    live::clear_join(r2);
                    live::put_back(r2, &modman::installed(r2), &before)?;
                    return Err(e);
                }
            };
            // If the game never gets to its menu, a later start by hand shouldn't join, and the
            // server's password shouldn't stay on disk.
            let (r2, link, late) = (r2.clone(), Link::find(r2, &modman::installed(r2)), ask.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(600));
                match (link, late) {
                    (Some(l), Some(ask)) => l.expire(&ask),
                    _ => live::expire_join(&r2),
                }
            });
            Ok(Outcome { title: "Titanfall 2 Is Starting".into(), text: format!("It joins {} by itself once Northstar has signed in.", server.name), then: Then::Launched(ask), ..Default::default() })
        }
        Action::JoinNow { server, password, link, sync } => {
            w.step("Asking Titanfall 2 to join");
            let ask = link.ask(&server, &password, sync)?;
            sys::show_game();
            let since = Instant::now();
            loop {
                if link.state().is_some_and(|s| s.ask == ask) {
                    return Ok(Outcome { then: Then::Asked(ask), ..Default::default() });
                }
                let late = since.elapsed() > Duration::from_secs(15);
                if (late || w.cancelled()) && link.take_back() {
                    return Err(if late { "Titanfall 2 didn't answer. It may still be loading, so try again in a moment. If it was started without Northstar or PartyUp, close it first.".into() } else { CANCELLED.into() });
                }
                // Taken, but nothing heard since.
                if since.elapsed() > Duration::from_secs(20) {
                    return Ok(Outcome { then: Then::Asked(ask), ..Default::default() });
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        Action::Play => {
            live::clear_join(&place.r2);
            if live::restore_after_join(&place.r2, &modman::installed(&place.r2))? {
                w.step("Putting your mods back the way they were before the last server");
            }
            w.launch(|on| play(game, place.profile(), on))?;
            Ok(Outcome { title: "Titanfall 2 Is Starting".into(), text: if installed_version(&root).is_some() { "Your party is under Party in the lobby.".into() } else { String::new() }, then: Then::Launched(None), ..Default::default() })
        }
        Action::SwitchMod(..) | Action::RemoveMod(_) | Action::UndoRemove(_) => Err("That isn't a background job.".into()),
    }
}

/// Everything up to the game starting. If any of it fails, the caller puts the mods back. Returns
/// the request's number when PartyUp does the joining.
fn join(w: &Worker, server: &Server, password: &str, catalog: Option<&Catalog>, before: &live::States, game: &Path, place: &Place) -> Result<Option<String>, String> {
    let r2 = &place.r2;
    let picks = Plan::new(server, &modman::installed(r2), catalog).picks();
    get_mods(w, r2, &picks, false)?;
    let now = modman::installed(r2);
    let plan = Plan::new(server, &now, catalog);
    if let Some((name, version, _)) = plan.mods.iter().find(|(_, _, h)| !matches!(h, Some(live::Have::Ready | live::Have::SwitchOn))) {
        return Err(format!("{} needs {name} {version}, which isn't on Thunderstore. Ask the server's owner where to get it.", server.name));
    }
    live::match_server(r2, server, &now, before)?;
    live::clear_join(r2);
    let ask = match Link::find(r2, &modman::installed(r2)) {
        Some(link) => {
            link.forget_state();
            Some(link.ask(server, password, false)?)
        }
        None => {
            live::prepare_join(r2, server, password)?;
            None
        }
    };
    w.launch(|on| play(game, place.profile(), on))?;
    Ok(ask)
}

/// Downloads and installs packages, in order. Returns their names.
fn get_mods(w: &Worker, r2: &Path, picks: &[Pick], replace: bool) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for (i, pick) in picks.iter().enumerate() {
        let name = pick.id.name.replace('_', " ");
        let what = if picks.len() > 1 { format!("{name} ({} of {})", i + 1, picks.len()) } else { name.clone() };
        let step = thunderstore::fetch(pick, &mut w.download(&what)).and_then(|data| {
            w.step(&format!("Installing {name}"));
            modman::install_package(r2, &pick.id, &data, replace)
        });
        match step {
            Ok(_) => names.push(name),
            Err(e) if e == CANCELLED || names.is_empty() => return Err(e),
            Err(e) => return Err(format!("{e}\n\nInstalled before that: {}.", names.join(", "))),
        }
    }
    Ok(names)
}

/// Loads icons in the background, a few at a time, and keeps them on disk.
fn picture_loader(bus: Bus) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..4 {
        let (rx, bus) = (rx.clone(), bus.clone());
        std::thread::spawn(move || loop {
            let next = rx.lock().map(|r| r.recv());
            let Ok(Ok(url)) = next else { return };
            let image = load_picture(&url);
            bus.send(Msg::Icon(url, image));
        });
    }
    tx
}

fn load_picture(url: &str) -> Option<egui::ColorImage> {
    let name: String = url.rsplit('/').next()?.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    let dir = sys::cache_dir().join("icons");
    let file = dir.join(name);
    let data = std::fs::read(&file).ok().or_else(|| {
        let d = crate::http::http_get_timeout(url, "image/*", 15).ok()?;
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&file, &d);
        Some(d)
    })?;
    let img = image::load_from_memory(&data).ok()?.thumbnail_exact(112, 112).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([112, 112], img.as_raw()))
}

/// "3 mods", "1 mod".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn channel_title(c: &str) -> String {
    // Only plain letters change, so version numbers and names in other alphabets stay as they are.
    let mut t = c.to_string();
    if let Some(f) = t.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    t
}
