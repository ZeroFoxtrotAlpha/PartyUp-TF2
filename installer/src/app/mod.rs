//! The PartyUp Manager window. This file holds its state, the background work, and the frame
//! around the pages: sidebar, status strip, notices and dialogs. Each page has its own file.
//!
//! Slow work never runs on the window's thread. Lookups (GitHub, Thunderstore, servers, Steam
//! friends) run side by side; anything that changes files is a job, one at a time, with progress
//! and usually a Cancel button. Everything reports back through one channel.

mod add;
mod check;
mod fix;
mod home;
mod leave;
mod mods;
mod more;
mod pad;
mod servers;
mod start;
mod steer;
mod versions;

use crate::core::*;
use crate::deps::*;
use crate::health::{self, Broken, Health};
use crate::http::{size_text, cancelled};
use crate::link::{Link, State, Step, Where};
use crate::modman::{self, Entry, Place, Removed};
use crate::northstar::*;
use crate::profiles::{self, Profiles};
use crate::proton::{self, Ge, Proton};
use crate::servers::{self as live, Plan, Server};
use crate::sources::Newest;
use crate::{steam, sys};
use crate::theme::{self, *};
use crate::thunderstore::{self, Catalog, Pick};
pub use start::finish_watching;
use start::Target;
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
    /// Behind a button on Tools.
    Leave,
    /// Behind a button on Home.
    Check,
}

/// Where Escape goes from a page that isn't in the list on the left.
fn behind_page(tab: Tab) -> Option<Tab> {
    match tab {
        Tab::Leave => Some(Tab::Tools),
        Tab::Check => Some(Tab::Home),
        _ => None,
    }
}

/// How long the game can take from being started to showing up as running for good.
const STARTING: Duration = Duration::from_secs(120);

/// The layer with the short messages at the bottom.
const TOASTS: &str = "toasts";

const STREAMER: &str = "StreamerMode";

const TABS: [Tab; 7] = [Tab::Home, Tab::Servers, Tab::Mods, Tab::Versions, Tab::Network, Tab::Tools, Tab::Labs];

impl Tab {
    fn look(self) -> (&'static str, &'static str) {
        match self {
            Tab::Home => (icon::HOUSE, t!("app.home")),
            Tab::Servers => (icon::SERVER, t!("common.servers")),
            Tab::Mods => (icon::PUZZLE, t!("common.mods")),
            Tab::Versions => (icon::LAYERS, t!("common.versions")),
            Tab::Network => (icon::ACTIVITY, t!("common.network")),
            Tab::Tools => (icon::WRENCH, t!("common.tools")),
            Tab::Labs => (icon::BUG, t!("common.labs_bug_reports")),
            Tab::Leave => (icon::TRASH, t!("leave.uninstall")),
            Tab::Check => (icon::ACTIVITY, t!("check.pc_check")),
        }
    }
}

/// Things that change files in the game folder, or start the game. Titanfall 2 has to be closed.
#[derive(Clone)]
pub enum Action {
    InstallRelease(Release),
    /// A PartyUp package zip from disk (offline installs).
    InstallZip(PathBuf),
    /// Northstar itself, from GitHub. `over`: the newest one, if this is another. It isn't offered then,
    /// until there's a newer one still.
    InstallNorthstar { new: NorthstarRelease, over: String },
    /// Home's one button: Northstar, PartyUp, and last the manager itself (which restarts it).
    InstallEverything(Box<Needs>),
    Restore,
    /// Takes PartyUp out, or everything. See leave.rs.
    Leave(crate::leave::How),
    RemoveStrays,
    /// Home's Fix Problems. See fix.rs.
    Fix(Box<fix::Fix>),
    /// Thunderstore packages: installs and updates.
    /// `update`: these are newer versions of mods you have.
    GetMods { title: String, picks: Vec<Pick>, update: bool },
    /// A mod from a file or a link, and the packages it needs.
    AddMod(add::Offer, Vec<Pick>),
    /// A profile of another mod manager.
    MoveIn(Place),
    Profile(add::Change),
    SwitchMod(Entry, bool),
    RemoveMod(Entry),
    UndoRemove(Removed),
    /// Gets in sync with a server, then starts the game and joins it.
    Join { server: Server, password: String, catalog: Option<Arc<Catalog>> },
    /// The game is running with everything the server needs: PartyUp joins from where you are.
    JoinNow { server: Server, password: String, link: Link, sync: bool },
    Play,
    /// Titanfall 2 without Northstar.
    PlayOfficial,
    /// Puts `-northstar` in Steam's launch options, or takes it out. Restarts Steam.
    LetSteam(bool),
    /// The manager in Steam's library and the app menu, or out of them.
    Library(bool),
    RestartSteam,
    /// Steam's settings from before that.
    SteamBack,
}

impl Action {
    fn describe(&self) -> String {
        match self {
            Action::InstallZip(p) => t!("app.installing_partyup_from", file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Action::InstallRelease(r) => t!("app.installing_partyup", r = r.label),
            Action::InstallNorthstar { new, .. } => t!("app.installing_northstar", version = new.version),
            Action::InstallEverything(n) if n.only_setup() => t!("app.setting_up_titanfall_2_for").into(),
            Action::InstallEverything(_) => t!("app.installing_everything").into(),
            Action::Library(on) => if *on { t!("app.adding_the_manager_to_steams") } else { t!("app.taking_the_manager_out_of") }.into(),
            Action::RestartSteam => t!("app.restarting_steam").into(),
            Action::Restore => t!("app.restoring_the_previous_version").into(),
            Action::Leave(_) => t!("leave.uninstalling").into(),
            Action::RemoveStrays => t!("app.removing_old_partyup_copies").into(),
            Action::Fix(_) => t!("fix.looking_for_problems").into(),
            Action::GetMods { title, .. } => title.clone(),
            Action::AddMod(o, _) => t!("common.installing", title = o.found.title),
            Action::MoveIn(p) => t!("app.copying", p = p.label()),
            Action::Profile(_) => t!("app.changing_the_profile").into(),
            Action::SwitchMod(e, true) => t!("app.switching_on", title = e.title),
            Action::SwitchMod(e, false) => t!("app.switching_off", title = e.title),
            Action::RemoveMod(e) => t!("app.removing", title = e.title),
            Action::UndoRemove(r) => t!("app.putting_back", title = r.title),
            Action::Join { server, .. } | Action::JoinNow { server, .. } => t!("app.joining", server = server.name),
            Action::Play => t!("common.starting_titanfall_2").into(),
            Action::PlayOfficial => t!("app.starting_titanfall_2_without_northstar").into(),
            Action::LetSteam(_) => t!("app.changing_steams_launch_options").into(),
            Action::SteamBack => t!("app.putting_steams_settings_back").into(),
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
    /// Steam had a question before it started the game.
    asked: bool,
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
    /// Goes on with this.
    Do(Action),
    /// Everything went in, and the new GE-Proton counts once Steam has restarted.
    SteamLater,
    /// Stays on the screen until you close it.
    Say,
    /// A mod was looked at and can be installed.
    Offered(add::Offer),
    /// Plays with the game's own folder from now on.
    GameFolder,
    /// PartyUp is out, and the manager with it if you wanted that.
    Gone(crate::leave::How),
}

fn done(title: impl Into<String>, text: impl Into<String>) -> Result<Outcome, String> {
    Ok(Outcome { title: title.into(), text: text.into(), ..Default::default() })
}

enum Msg {
    Log(String),
    Step(String, Option<f32>),
    Done(Result<Outcome, String>),
    Releases(Result<Vec<Release>, String>),
    Northstar(Result<Vec<NorthstarRelease>, String>),
    /// The newest releases of mods that came from a link, by the project's page.
    Sources(Vec<(String, Arc<Newest>)>),
    Servers(Result<Vec<Server>, String>),
    Catalog(Result<Arc<Catalog>, String>, bool),
    Friends(Option<Vec<String>>),
    Icon(String, Option<egui::ColorImage>),
    Firewall(bool),
    /// Nothing if the check itself broke.
    Network(Option<NetCheck>),
    Proton(Result<Ge, String>),
    Pc(Box<crate::check::Check>),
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
    fn say(&self, text: impl Into<String>) {
        self.bus.send(Msg::Log(text.into()));
    }
    /// Progress for one download, passed to the http functions.
    fn download(&self, what: &str) -> impl FnMut(u64, Option<u64>) -> bool + '_ {
        self.step(&t!("app.downloading", what));
        let what = what.to_string();
        let mut last = Instant::now() - Duration::from_secs(1);
        move |so_far, total| {
            if last.elapsed() > Duration::from_millis(80) {
                last = Instant::now();
                let text = match total {
                    Some(t) => t!("app.downloading_of", what, so_far = size_text(so_far), total = size_text(t)),
                    None => t!("app.downloading_2", what, so_far = size_text(so_far)),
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
    /// The game starts at the end of it.
    plays: bool,
}

enum Modal {
    GameRunning(Action),
    /// A question with a few answers.
    Ask { title: String, text: String, answers: Vec<(Kind, String, Answer)> },
    /// `details`: what a program said about it, behind a button.
    Message { title: String, text: String, details: String, open: bool },
    Type(add::Question),
    /// Profiles of other mod managers, and how many mods they have.
    MoveIn(Vec<(usize, Place)>),
}

#[derive(Clone)]
enum Answer {
    Do(Action),
    /// The same, after closing the game.
    Again(Action),
    /// Shows Tools.
    Tools,
    /// Shows the game.
    Game,
    /// Takes Thunderstore's install button.
    Button,
    No,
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
#[derive(Default, Clone)]
pub struct Needs {
    northstar: Option<NorthstarRelease>,
    partyup: Option<Release>,
    manager: Option<Release>,
    proton: Option<Ge>,
    /// Linux, before the first start: what Steam has to be told.
    steam: Vec<steam::Change>,
}

impl Needs {
    fn any(&self) -> bool {
        self.northstar.is_some() || self.partyup.is_some() || self.manager.is_some() || self.proton.is_some() || !self.steam.is_empty()
    }

    /// Nothing that touches the game's files.
    fn beside_the_game(&self) -> bool {
        self.northstar.is_none() && self.partyup.is_none()
    }

    fn only_setup(&self) -> bool {
        !self.steam.is_empty() && self.beside_the_game() && self.manager.is_none()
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
    profiles: Profiles,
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
    /// An install that stopped between two versions, because files are in use: what's in the way, and
    /// when it was tried last.
    halfway: Option<(String, Instant)>,
    disabled: bool,
    backup: Option<String>,
    strays: usize,
    firewall: Option<bool>,
    steam: (bool, bool),
    ea: (bool, bool),
    starts: start::Here,
    last_refresh: Instant,
    last_scan: Instant,
    last_look: Instant,
    /// How the mods folder looked at the last scan.
    seen: (Option<PathBuf>, Vec<Option<std::time::SystemTime>>),

    // ---- online
    releases: Option<Result<Vec<Release>, String>>,
    checking_releases: bool,
    northstars: Option<Result<Vec<NorthstarRelease>, String>>,
    /// The newest Northstar at the time you picked another one.
    passed_over: String,
    checking_northstar: bool,
    servers: Option<Vec<Server>>,
    servers_error: Option<String>,
    checking_servers: bool,
    last_servers: Option<Instant>,
    catalog: Option<Arc<Catalog>>,
    catalog_error: Option<String>,
    checking_catalog: bool,
    sources: HashMap<String, Arc<Newest>>,
    /// From Thunderstore's website.
    wanted: Option<add::Wanted>,
    pad: pad::Pad,
    /// The newest GE-Proton there is.
    ge: Option<Ge>,
    /// What Steam still has to be told, before the first start.
    steam_left: Vec<steam::Change>,
    /// What's left to do in Steam on Linux.
    proton: Option<Proton>,
    /// The manager is in Steam's library.
    in_library: bool,
    /// Whether the manager has Thunderstore's button, and who gets the links for other games. Looked up
    /// when Tools is opened.
    button: Option<(bool, Option<String>)>,
    friends: Option<Vec<String>>,
    /// Streamer Mode: no names of friends.
    streamer: bool,
    /// The settings the game has, too, and when it last looked at them.
    shared: crate::shared::Shared,
    last_shared: Option<Instant>,
    checking_friends: bool,
    last_friends: Option<Instant>,
    /// When everything was last checked for updates.
    last_check: Instant,

    // ---- the window
    tab: Tab,
    job: Option<Job>,
    log: Vec<String>,
    show_log: bool,
    modal: Option<Modal>,
    /// What had the keyboard before the question that's open. It gets it back.
    before_modal: Option<Option<egui::Id>>,
    toasts: Vec<Toast>,
    pictures: HashMap<String, Picture>,
    want_picture: Sender<String>,
    /// When Play was pressed, for the drop on Home's picture.
    dropped: Option<Instant>,
    last_size: egui::Vec2,

    // ---- choices
    target: Target,
    channel: String,
    manager_track: String,
    minimize: bool,
    /// First run: install everything once GitHub answers.
    auto_install: bool,
    /// Home's step that you went to get something for.
    went_for: Option<home::Next>,
    /// The manager itself was taken out. Only this window is left of it.
    gone: Option<crate::leave::How>,
    net: Option<NetCheck>,
    net_asked: bool,
    checking_net: bool,
    servers_ui: servers::View,
    mods_ui: mods::View,
    versions_ui: versions::View,
    leave_ui: leave::View,
    /// What this PC can do. None until it was looked at.
    pc: Option<Box<crate::check::Check>>,
    checking_pc: bool,
    check_ui: check::View,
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
            profiles: Profiles::default(),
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
            halfway: None,
            disabled: false,
            backup: None,
            strays: 0,
            firewall: None,
            steam: (false, false),
            ea: (false, false),
            starts: Default::default(),
            last_refresh: long_ago,
            last_scan: long_ago,
            last_look: long_ago,
            seen: Default::default(),
            releases: None,
            checking_releases: false,
            northstars: None,
            passed_over: String::new(),
            checking_northstar: false,
            servers: None,
            servers_error: None,
            checking_servers: false,
            last_servers: None,
            catalog: None,
            catalog_error: None,
            checking_catalog: false,
            sources: HashMap::new(),
            wanted: None,
            pad: pad::Pad::new(&cc.egui_ctx),
            ge: None,
            in_library: false,
            button: None,
            steam_left: Vec::new(),
            proton: None,
            friends: None,
            streamer: sys::setting(STREAMER).as_deref() == Some("on"),
            shared: Default::default(),
            last_shared: None,
            checking_friends: false,
            last_friends: None,
            last_check: Instant::now(),
            tab: Tab::Home,
            job: None,
            log: Vec::new(),
            show_log: false,
            modal: None,
            before_modal: None,
            toasts: Vec::new(),
            pictures: HashMap::new(),
            dropped: None,
            last_size: egui::Vec2::ZERO,
            target: Target::saved(),
            channel: default_channel(),
            manager_track: manager_track(),
            minimize: sys::setting("WhenPlaying").as_deref() == Some("minimize"),
            auto_install,
            went_for: None,
            gone: None,
            net: None,
            net_asked: false,
            checking_net: false,
            servers_ui: Default::default(),
            mods_ui: Default::default(),
            versions_ui: Default::default(),
            leave_ui: Default::default(),
            pc: None,
            checking_pc: false,
            check_ui: Default::default(),
        };
        app.read_options();
        app.game = game.clone();
        // Before anything looks at what's installed.
        app.finish_halfway();
        app.set_game(game);
        app.check_updates();
        app.check_servers();
        app.check_catalog(false);
        app.check_pc();
        let bus = app.bus.clone();
        std::thread::spawn(move || bus.send(Msg::Firewall(firewall_rule_exists())));
        if app.game.is_none() {
            app.log(t!("app.titanfall_2_wasnt_found_install"));
        } else if auto_install {
            let msg = t!("app.first_run_northstar_and_the", channel = app.channel);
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
        // The game's own folder had its turn. For a profile, the next install says what's in the way.
        if let Some(p) = self.place.as_ref().filter(|p| p.manager.is_some()) {
            let _ = modman::clean_up(&p.r2);
        }
        self.refresh();
        self.scan();
    }

    /// Goes on with an install that stopped between two versions.
    fn finish_halfway(&mut self) {
        let Some(game) = &self.game else { return };
        let was = self.halfway.is_some();
        match finish_installs(game) {
            Ok(()) => {
                self.halfway = None;
                if was {
                    self.log(t!("app.the_install_that_stopped_halfway"));
                    self.toast(t!("app.the_install_is_finished"), t!("app.everything_is_in_its_place"), true, None);
                }
            }
            Err(e) => {
                if !was {
                    self.log(t!("app.an_install_is_halfway", n = e.replace('\n', " ")));
                    self.toast(t!("app.an_install_isnt_finished"), t!("app.some_files_are_still_in"), false, None);
                }
                self.halfway = Some((e, Instant::now()));
            }
        }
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
        let _ = modman::clean_up(&place.r2);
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
        self.passed_over = passed_over();
        let r2 = self.r2();
        self.installed = r2.as_deref().and_then(installed_version);
        self.build = r2.as_deref().and_then(installed_label);
        self.disabled = self.place.as_ref().map(|p| is_disabled(&p.r2)).unwrap_or(false) && self.installed.is_some();
        self.backup = r2.as_deref().and_then(backup_label);
        self.strays = r2.as_deref().map(|r| stray_copies(r).len()).unwrap_or(0);
        self.steam = (steam_installed(), steam_running());
        self.ea = (ea_installed(), ea_running());
        self.look_at_steam();
        self.game_closed();
        if was_up && !self.game_up() {
            self.look_at_log();
            // A match in split screen says more than any guess.
            self.check_pc();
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
        if self.busy() {
            return;
        }
        self.catch_up();
        if self.last_game.elapsed() < STARTING {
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
                Step::Joined => self.log(t!("app.joined", joining = new.joining)),
                // PartyUp 1.7.0-labs.3 can miss that it got in, when the server has a long name.
                Step::Failed if new.in_match() && new.server == new.joining => self.log(t!("app.joined", joining = new.joining)),
                Step::Failed => {
                    self.log(t!("app.couldnt_join", joining = new.joining, why = new.why));
                    self.toast(t!("app.couldnt_join_2"), format!("{}\n{}", new.joining, new.why), false, None);
                }
                _ => self.log(t!("app.didnt_join", joining = new.joining)),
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
        self.profiles = self.r2().filter(|_| self.has_profiles()).map(|r| Profiles::load(&r)).unwrap_or_default();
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
                t!("common.partyup", build)
            }
            _ => broken.name.clone(),
        };
        let title = if broken.menus { t!("common.the_games_menus_didnt_load") } else { t!("common.your_last_match_didnt_load") };
        self.log(format!("{title}: {what}."));
        if self.tab != Tab::Home {
            self.toast(title, t!("app.it_was_see_home_for", what), false, None);
        }
    }

    fn game_up(&self) -> bool {
        self.running.iter().any(|n| n != helper())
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
        let Some(picked) = sys::pick_folder(t!("app.select_your_titanfall_2_folder"), self.game.as_deref()) else { return };
        let is_r2 = picked.file_name().map(|n| n.eq_ignore_ascii_case("R2Northstar")).unwrap_or(false);
        let game = if is_r2 { picked.parent().map(Path::to_path_buf).unwrap_or(picked) } else { picked };
        if is_titanfall_dir(&game) {
            save_game_dir(&game);
            self.log(t!("app.titanfall_2_folder", game = game.display()));
            self.set_game(Some(game));
        } else {
            self.error(t!("app.titanfall_2_isnt_in_that"), t!("app.pick_the_titanfall_2_folder", game = game.display()));
        }
    }

    // ------------------------------------------------------------ online

    fn channels(&self) -> Option<Channels> {
        self.releases.as_ref().and_then(|r| r.as_ref().ok()).map(|r| Channels::from(r.as_slice()))
    }

    /// Everything Home's button can update.
    fn check_updates(&mut self) {
        self.last_check = Instant::now();
        self.check_online();
        self.check_northstar();
        self.check_proton();
        self.check_sources();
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
            std::thread::spawn(move || bus.send(Msg::Northstar(northstar_releases())));
        }
    }

    fn check_proton(&mut self) {
        if sys::PROTON {
            let bus = self.bus.clone();
            std::thread::spawn(move || bus.send(Msg::Proton(proton::newest())));
        }
    }

    /// Linux: which Proton the game has, and what Steam still needs.
    fn look_at_proton(&mut self) {
        self.proton = proton::look();
        self.in_library = self.steam.0 && !steam::Change::Library(true).needed();
        let ready = self.proton.as_ref().is_none_or(|p| p.picked() && sys::setting(proton::SET_UP).is_some());
        self.steam_left = if ready { Vec::new() } else { proton::steam_needs() };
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
        let partyup = self.channels().and_then(|c| c.update(&self.channel, self.build.as_deref()));
        let northstar = self.northstars.as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| northstar_update(l, self.northstar.as_deref(), &self.passed_over)).cloned();
        let manager = self.releases.as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| Channels::manager_update(l, &self.manager_track));
        // The manager only looks after the GE-Proton that it put in itself.
        let proton = self.ge.clone().filter(|g| self.proton.as_ref().is_some_and(|p| if p.uses_ours() { p.ours.as_deref().is_some_and(|v| g.newer_than(v)) } else { !p.picked() }));
        Needs { northstar, partyup, manager, proton, steam: self.steam_left.clone() }
    }

    /// The newest Northstar that isn't a test version.
    fn newest_northstar(&self) -> Option<&NorthstarRelease> {
        newest_northstar(self.northstars.as_ref()?.as_ref().ok()?)
    }

    /// Packages with a newer version. PartyUp updates come from Home, by channel.
    fn find_updates(&self) -> Vec<(Entry, Pick)> {
        let mut out: Vec<(Entry, Pick)> = Vec::new();
        for e in self.entries.iter().filter(|e| !e.is_partyup()) {
            let Some(id) = &e.package else { continue };
            if e.source.is_some() {
                out.extend(self.newer_source(e).map(|p| (e.clone(), p)));
                continue;
            }
            let Some(c) = &self.catalog else { continue };
            // With several versions installed on purpose (for servers), only the newest counts.
            let newest = !self.entries.iter().filter_map(|o| o.package.as_ref()).any(|o| o.same_package(id) && version_cmp(&o.version, &id.version).is_gt());
            if let (true, Some((p, v))) = (newest, c.update_for(id)) {
                out.extend(p.id(v).map(|new| (e.clone(), Pick::new(new, v))));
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
        self.log.push(in_full(&line.into()));
    }

    fn error(&mut self, title: impl Into<String>, text: impl Into<String>) {
        let (text, details) = apart(&text.into());
        self.modal = Some(Modal::Message { title: title.into(), text, details, open: false });
    }

    fn toast(&mut self, title: impl Into<String>, text: impl Into<String>, good: bool, undo: Option<Removed>) {
        let secs = if undo.is_some() || !good { 10 } else { 6 };
        self.toasts.push(Toast { title: title.into(), text: apart(&text.into()).0, good, until: Instant::now() + Duration::from_secs(secs), undo });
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
        self.job = Some(Job { name: name.to_string(), step: String::new(), fraction: None, cancel: can_cancel.then_some(cancel), plays: false });
        std::thread::spawn(move || {
            // A bug in a job must not leave the window waiting forever.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&worker))).unwrap_or_else(|_| Err(t!("app.the_manager_hit_a_bug").into()));
            worker.bus.send(Msg::Done(result));
        });
    }

    /// Starts an action, first asking to close Titanfall 2 if it's running.
    fn start(&mut self, action: Action) {
        self.go(action, false);
    }

    /// `close`: you said yes to closing Titanfall 2 for this.
    fn go(&mut self, action: Action, close: bool) {
        // This one works without the game, too.
        if let Action::Leave(how) = action {
            return self.leave(how, close);
        }
        let (Some(game), Some(place)) = (self.game.clone(), self.place.clone()) else {
            self.error(t!("app.titanfall_2_not_found"), t!("app.choose_your_titanfall_2_folder"));
            return;
        };
        if self.busy() {
            return;
        }
        if self.halfway.is_some() && matches!(action, Action::Play | Action::PlayOfficial | Action::Join { .. }) {
            self.finish_halfway();
            if let Some((e, _)) = &self.halfway {
                return self.error(t!("app.an_install_isnt_finished"), e.clone());
            }
        }
        // Updating only the manager doesn't touch the game's files, and neither does asking PartyUp.
        let manager_only = match &action {
            // Steam restarting would end the game.
            Action::InstallEverything(n) => n.beside_the_game() && n.steam.is_empty(),
            Action::JoinNow { .. } | Action::LetSteam(_) | Action::SteamBack | Action::Library(_) | Action::RestartSteam => true,
            _ => false,
        };
        self.running = running_game_processes();
        let close = close && self.game_up();
        if !close && self.open_already(&action) {
            return;
        }
        if !manager_only {
            if close {
                sys::kill(&GAME_PROGRAMS);
            } else if self.game_up() {
                self.modal = Some(Modal::GameRunning(action));
                return;
            }
            // Its files are replaced or it's about to be started again by the game.
            sys::kill(&[HELPER]);
        }
        if let Action::SwitchMod(..) | Action::RemoveMod(_) | Action::UndoRemove(_) | Action::Profile(_) = &action {
            if close {
                if let Err(e) = wait_until_closed() {
                    return self.error(t!("common.that_didnt_work"), e);
                }
            }
            return self.instant(action, &place.r2);
        }
        if matches!(action, Action::Play | Action::PlayOfficial | Action::Join { .. }) {
            (self.dropped, self.last_game) = (Some(Instant::now()), Instant::now());
        }
        let can_cancel = matches!(
            action,
            Action::InstallRelease(_) | Action::InstallNorthstar { .. } | Action::InstallEverything(_) | Action::GetMods { .. } | Action::AddMod(..) | Action::MoveIn(_) | Action::Join { .. } | Action::JoinNow { .. } | Action::Play | Action::PlayOfficial
        );
        let plays = matches!(action, Action::Play | Action::PlayOfficial | Action::Join { .. } | Action::JoinNow { .. });
        let name = action.describe();
        self.spawn_job(&name, can_cancel, move |w| {
            if close {
                w.step(t!("app.closing_titanfall_2"));
                wait_until_closed()?;
            }
            run(w, action, &game, &place)
        });
        if let Some(j) = &mut self.job {
            j.plays = plays;
        }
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
                    self.log(if on { t!("app.is_switched_on", title = entry.title) } else { t!("app.is_switched_off", title = entry.title) });
                }
                Err(e) => self.error(t!("app.couldnt_switch_that_mod"), e),
            },
            Action::RemoveMod(entry) => match modman::remove(r2, &entry) {
                Ok(removed) => {
                    if entry.is_partyup() {
                        crate::northstar::discord_back_on(r2);
                    }
                    self.log(t!("app.removed", title = entry.title, version = entry.version));
                    self.toast(t!("app.removed_2", title = entry.title), "", true, Some(removed));
                }
                Err(e) => self.error(t!("app.couldnt_remove_that_mod"), e),
            },
            Action::UndoRemove(removed) => match modman::undo_remove(&removed) {
                Ok(()) => {
                    self.log(t!("app.is_back", title = removed.title));
                    self.toast(t!("app.is_back_2", title = removed.title), "", true, None);
                }
                Err(e) => self.error(t!("app.couldnt_put_that_mod_back"), e),
            },
            Action::Profile(change) => self.change_profile(r2, change),
            _ => {}
        }
        self.refresh();
        self.scan();
    }

    /// Everything that comes from somewhere else is there: the manager does the rest by itself.
    fn first_run_install(&mut self) {
        if !self.auto_install || self.releases.is_none() || self.northstars.is_none() || self.busy() || self.game.is_none() || self.next_step().is_some() {
            return;
        }
        self.auto_install = false;
        let n = self.needs();
        if n.northstar.is_some() || n.partyup.is_some() {
            self.start(Action::InstallEverything(Box::new(Needs { northstar: n.northstar, partyup: n.partyup, ..Default::default() })));
        } else if self.installed.is_none() {
            let msg = t!("app.no_build_is_online_right", channel = self.channel);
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
                        Ok(_) => t!("app.checked_github_partyup_releases_found").into(),
                        Err(e) => t!("app.couldnt_check_for_partyup_updates", e),
                    });
                    // Keep an older list if this check failed.
                    if r.is_ok() || !matches!(self.releases, Some(Ok(_))) {
                        self.releases = Some(r.map_err(|e| apart(&e).0));
                    }
                    self.first_run_install();
                }
                Msg::Northstar(r) => {
                    self.checking_northstar = false;
                    self.log(match &r {
                        Ok(l) => t!("app.checked_github_northstar_is_the", version = l.iter().find(|n| !n.test).map(|n| n.version.as_str()).unwrap_or("?")),
                        Err(e) => t!("app.couldnt_check_for_northstar_updates", e),
                    });
                    if r.is_ok() || !matches!(self.northstars, Some(Ok(_))) {
                        self.northstars = Some(r.map_err(|e| apart(&e).0));
                    }
                    self.first_run_install();
                }
                Msg::Proton(r) => match r {
                    Ok(ge) => self.ge = Some(ge),
                    Err(e) => self.log(t!("app.couldnt_check_for_ge_proton", e)),
                },
                Msg::Servers(r) => {
                    self.checking_servers = false;
                    match r {
                        Ok(list) => {
                            (self.servers, self.servers_error) = (Some(list), None);
                            self.work_out();
                        }
                        Err(e) => {
                            if self.servers_error.is_none() {
                                self.log(t!("app.couldnt_load_the_server_list", e));
                            }
                            self.servers_error = Some(apart(&e).0);
                        }
                    }
                }
                Msg::Catalog(r, more) => {
                    self.checking_catalog = more;
                    match r {
                        Ok(c) => {
                            if !more {
                                self.log(t!("app.thunderstore_northstar_mods", packages = c.packages.len()));
                            }
                            (self.catalog, self.catalog_error) = (Some(c), None);
                            self.mods_ui.stale();
                            self.work_out();
                        }
                        Err(e) => {
                            self.log(t!("app.couldnt_load_thunderstores_mods", e));
                            self.catalog_error = Some(apart(&e).0);
                        }
                    }
                }
                Msg::Sources(found) => {
                    self.sources.extend(found);
                    self.work_out();
                }
                Msg::Friends(f) => (self.checking_friends, self.friends) = (false, f),
                Msg::Pc(c) => (self.checking_pc, self.pc) = (false, Some(c)),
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
                            self.log(t!("app.network_check_finished"));
                            self.net = Some(n);
                        }
                        None => self.toast(t!("app.the_check_didnt_finish"), t!("app.try_again_if_it_keeps"), false, None),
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
            Err(e) if e == cancelled() => {
                self.dropped = None;
                self.log(t!("app.cancelled", name));
                self.toast(t!("app.cancelled_2"), t!("app.was_stopped", name), true, None);
                return;
            }
            Err(e) => {
                self.dropped = None;
                self.log(t!("app.failed", n = e.replace('\n', " ")));
                if crate::swap::halfway(&e) {
                    self.halfway = Some((e.clone(), Instant::now()));
                }
                self.error(t!("common.that_didnt_work"), e);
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
            Then::Gone(how) if how.manager => self.gone = Some(how),
            Then::Gone(_) => {
                self.tab = Tab::Home;
                self.log(t!("app.done", title = out.title));
                self.toast(out.title, out.text, true, None);
            }
            Then::Nothing => {
                self.log(t!("app.done", title = out.title));
                self.toast(out.title, out.text, true, None);
            }
            Then::Say => {
                self.log(format!("{}: {}", out.title, out.text.replace('\n', " ")));
                self.error(out.title, out.text);
            }
            Then::Do(action) => self.start(action),
            Then::Offered(offer) => self.offered(offer),
            Then::GameFolder => {
                if let Some(g) = &self.game {
                    self.choose_place(Place::game(g));
                }
                self.log(t!("app.done", title = out.title));
                self.toast(out.title, out.text, true, None);
            }
            Then::SteamLater => {
                self.log(t!("app.done", title = out.title));
                self.ask_restart(Action::RestartSteam, t!("app.steam_only_sees_the_new"));
            }
            Then::Asked(ask) => {
                self.asked = Some(ask);
                self.listen();
            }
            Then::Launched(ask) => {
                (self.asked, self.last_game) = (ask, Instant::now());
                self.on_its_way(out.asked);
                self.log(out.title.clone());
                self.toast(out.title, out.text, true, None);
                if sys::gaming_mode() {
                    // There, the window in front is the one that's seen.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else if self.minimize {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Then::Reveal(path) => {
                self.log(t!("app.saved", path = path.display()));
                sys::reveal_file(&path);
                self.toast(out.title, out.text, true, None);
            }
            Then::Restart(exe) => {
                self.log(t!("app.the_new_partyup_manager_is"));
                // The new manager deletes this one once it has closed.
                let mut cmd = std::process::Command::new(&exe);
                cmd.arg("/manager");
                if let Ok(me) = sys::own_file() {
                    cmd.arg("/replace").arg(me);
                }
                match sys::hidden(&mut cmd).spawn() {
                    Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.error(t!("app.couldnt_start_the_new_manager"), t!("app.its_saved_here_so_you", exe = exe.display(), e)),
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
                if self.game.is_none() {
                    if let Some(found) = find_titanfall().filter(|g| is_titanfall_dir(g)) {
                        self.set_game(Some(found));
                    }
                }
                self.first_run_install();
                if sys::PROTON {
                    self.look_at_proton();
                }
                self.find_places();
                let now = (self.r2(), self.r2().map(|r| modman::fingerprint(&r)).unwrap_or_default());
                if now != self.seen || self.last_scan.elapsed() > Duration::from_secs(60) {
                    self.scan();
                } else {
                    self.look_at_log();
                }
            }
        }
        if !self.game_up() && !self.busy() && self.halfway.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(5)) {
            self.finish_halfway();
            self.refresh();
            self.scan();
        }
        // The window can stay open for days. Never during a game, and sooner after there was no internet.
        let none = matches!(self.releases, Some(Err(_))) || matches!(self.northstars, Some(Err(_)));
        if !self.game_up() && !self.busy() && self.last_check.elapsed() > sys::hours(if none { 0.25 } else { 3.0 }) {
            self.check_updates();
        }
        if self.last_shared.is_none_or(|t| t.elapsed() > Duration::from_secs(if quiet { 5 } else { 2 })) {
            self.follow_game(ctx);
        }
        self.collect_link();
        self.answer_link();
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

    /// The settings PartyUp has in the game, too: what's changed on one side is on the other as well.
    fn follow_game(&mut self, ctx: &egui::Context) {
        self.last_shared = Some(Instant::now());
        let game = self.game.clone();
        if let Some(large) = self.shared.settle(game.as_deref(), pad::LARGE, &["auto", "on", "off"], self.pad.large.name()) {
            self.set_large(ctx, pad::Large::named(&large));
        }
        if let Some(on) = self.shared.settle(game.as_deref(), STREAMER, &["off", "on"], if self.streamer { "on" } else { "off" }) {
            self.set_streamer(on == "on");
        }
    }

    fn set_streamer(&mut self, on: bool) {
        self.streamer = on;
        self.last_shared = None;
        sys::set_setting(STREAMER, if on { "on" } else { "" });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            return;
        }
        let numbers = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7];
        for (k, tab) in numbers.into_iter().zip(TABS) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k)) {
                self.tab = tab;
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F5)) {
            self.check_everything();
        }
        // An open menu takes it first.
        if !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.servers_ui.close();
            self.mods_ui.close();
            if let Some(before) = behind_page(self.tab).filter(|_| !self.busy()) {
                self.tab = before;
            }
        }
    }

    /// Home's Check for Updates, and F5: everything again, on this PC and online.
    fn check_everything(&mut self) {
        // A game that was moved, or installed since. Not during a job, which is working in there.
        if !self.busy() && !self.game.as_deref().map(is_titanfall_dir).unwrap_or(false) {
            let found = game_dir();
            if found != self.game {
                self.set_game(found);
            }
        }
        self.check_updates();
        self.check_servers();
        self.check_catalog(true);
        self.check_pc();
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
                ui.label(small(t!("common.manager")));
            });
        });
        ui.add_space(20.0);

        let populated = self.servers.as_ref().map(|s| s.iter().filter(|s| s.players > 0).count()).unwrap_or(0);
        let updates = self.updates.len();
        let needs = self.needs().any();
        for tab in TABS {
            let (glyph, name) = tab.look();
            let on = self.tab == tab || behind_page(self.tab) == Some(tab);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::tap(40.0)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
            if on {
                self.pad.here = Some(resp.id);
            }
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
                    self.profile_picker(ui);
                    if self.places.len() > 1 {
                        self.place_picker(ui, t!("app.playing_with"), ui.available_width());
                        ui.label(small(t!("app.playing_with")));
                    }
                });
            });
        });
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
            ui.set_height(theme::tap(38.0));
            ui.add_space(18.0);
            let mut stop = false;
            match &self.job {
                Some(j) => {
                    ui.add(egui::Spinner::new().size(15.0).color(AMBER));
                    line(ui, ui.available_width() - 260.0 - self.pad.hints_width(), if j.step.is_empty() { &j.name } else { &j.step }, semibold(14.0), TEXT);
                    if let Some(c) = &j.cancel {
                        if c.load(Ordering::Relaxed) {
                            ui.label(weak(t!("app.stopping")));
                        } else {
                            stop = btn(Kind::Quiet, t!("common.cancel")).size(28.0, 13.5).clicked(ui);
                        }
                    }
                }
                None => {
                    let last = self.log.last().cloned().unwrap_or_else(|| t!("app.ready").into());
                    line(ui, ui.available_width() - 150.0 - self.pad.hints_width(), &last, body(13.0), MIST);
                }
            }
            if stop {
                if let Some(c) = self.job.as_ref().and_then(|j| j.cancel.as_ref()) {
                    c.store(true, Ordering::Relaxed);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                if btn(Kind::Quiet, if self.show_log { t!("app.hide_activity") } else { t!("app.activity") }).icon(icon::HISTORY).size(28.0, 13.5).clicked(ui) {
                    self.show_log = !self.show_log;
                }
                self.pad_hints(ui);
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
        egui::Area::new(egui::Id::unique(TOASTS)).order(egui::Order::Foreground).anchor(Align2::LEFT_BOTTOM, vec2(232.0, lift)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (i, t) in self.toasts.iter().enumerate() {
                let color = if t.good { GOOD } else { BAD };
                let r = egui::Frame::new().fill(PLATE).stroke(Stroke::new(1.0, LINE)).shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) }).inner_margin(Margin { left: 18, right: 8, top: 10, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(330.0);
                    ui.horizontal(|ui| {
                        glyph(ui, if t.good { icon::OK } else { icon::FAIL }, 17.0, color);
                        line(ui, ui.available_width() - 40.0, &t.title, semibold(14.5), TEXT);
                        if icon_btn(icon::X, t!("common.close")).size(26.0, 11.0).width(26.0).clicked(ui) {
                            close = Some(i);
                        }
                    });
                    if !t.text.is_empty() {
                        ui.label(weak(&t.text));
                    }
                    if t.undo.is_some() && btn(Kind::Action, t!("app.undo")).icon(icon::UNDO).size(30.0, 13.5).enabled(self.job.is_none()).clicked(ui) {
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

    /// A question takes the keyboard, and gives it back to whatever had it.
    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            self.before_modal.get_or_insert_with(|| ctx.memory(|m| m.focused()));
        } else if let Some(Some(id)) = self.before_modal.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let mut keep = true;
        let (mut next, mut close) = (None, false);
        let (mut answer, mut typed) = (None, false);
        let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).inner_margin(Margin::same(24)).shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(140) });
        let shown = egui::Modal::new(egui::Id::unique("dialog")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            let title = |ui: &mut egui::Ui, t: &str| {
                ui.label(RichText::new(t).font(display(20.0)));
            };
            match &mut modal {
                Modal::Type(q) => {
                    if let Some(go) = self.question(ui, q) {
                        (typed, keep) = (go, false);
                    }
                }
                Modal::MoveIn(list) => {
                    if let Some(picked) = self.move_in_dialog(ui, list) {
                        (next, keep) = (picked.map(Action::MoveIn), false);
                    }
                }
                Modal::GameRunning(action) => {
                    title(ui, t!("app.titanfall_2_is_running"));
                    ui.label(match action {
                        Action::Join { server, .. } if self.plans.get(&server.id).is_some_and(|p| p.changes()) => t!("app.needs_other_mods_than_the", server = server.name),
                        Action::Join { .. } => t!("app.only_partyup_1_7_and").into(),
                        _ => t!("app.northstar_keeps_its_mods_and").to_string(),
                    });
                    let party = self.state.as_ref().is_some_and(|s| s.party > 1);
                    ui.label(if party { t!("app.anything_unsaved_in_a_match") } else { t!("app.anything_unsaved_in_a_match_is_lost") });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(Kind::Primary, t!("app.close_titanfall_2_and_continue")).clicked(ui) {
                            (next, close) = (Some(action.clone()), true);
                            keep = false;
                        }
                        if btn(Kind::Plain, t!("common.cancel")).clicked(ui) {
                            keep = false;
                        }
                    });
                }
                Modal::Ask { title: t, text, answers } => {
                    title(ui, t);
                    ui.add(egui::Label::new(&*text).wrap());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (kind, name, what) in answers.iter() {
                            if btn(*kind, name).clicked(ui) {
                                (answer, keep) = (Some(what.clone()), false);
                            }
                        }
                    });
                }
                Modal::Message { title: t, text, details, open } => {
                    title(ui, t);
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        ui.add(egui::Label::new(&*text).selectable(true).wrap());
                        if *open {
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(small(&*details)).selectable(true).wrap());
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if btn(Kind::Plain, t!("app.ok")).width(90.0).clicked(ui) {
                            keep = false;
                        }
                        if !details.is_empty() && !*open && btn(Kind::Quiet, t!("check.details")).clicked(ui) {
                            *open = true;
                        }
                    });
                }
            }
        });
        if keep && !shown.should_close() {
            self.modal = Some(modal);
        } else if let (true, Modal::Type(q)) = (typed, modal) {
            self.answered(q);
        }
        match answer {
            Some(Answer::Do(a)) => next = Some(a),
            Some(Answer::Again(a)) => (next, close) = (Some(a), true),
            Some(Answer::Tools) => self.tab = Tab::Tools,
            Some(Answer::Game) => sys::show_game(),
            Some(Answer::Button) => self.take_button(),
            Some(Answer::No) | None => {}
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
    Err(if sys::PROTON { t!("app.titanfall_2_didnt_close_close") } else { t!("app.titanfall_2_didnt_close_close_it_yourself_then_try") }.into())
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.hands(ctx, raw);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive(ctx);
        if self.gone.is_some() {
            return;
        }
        self.keep_fresh(ctx);
        self.keys(ctx);
        if let Some(text) = sys::not_here() {
            self.error(t!("app.not_in_game_mode"), text);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keyboard(&ctx);
        behind(ui, self.modal.is_some());
        if self.gone.is_some() {
            return self.goodbye(ui);
        }
        egui::Panel::left("sidebar").exact_size(214.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(RAIL)).show(ui, |ui| self.sidebar(ui));
        egui::Panel::bottom("strip").resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(RAIL)).show(ui, |ui| self.strip(ui));
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(HULL)).show(ui, |ui| {
            self.pad.page = ui.max_rect();
            let page = egui::Frame::new().inner_margin(Margin { left: 26, right: 26, top: 16, bottom: 0 });
            if self.tab != Tab::Tools {
                self.button = None;
            }
            match self.tab {
                // Home draws its picture edge to edge.
                Tab::Home => self.home(ui),
                Tab::Servers => page.show(ui, |ui| self.servers_page(ui)).inner,
                Tab::Mods => page.show(ui, |ui| self.mods_page(ui)).inner,
                Tab::Versions => page.show(ui, |ui| self.versions_page(ui)).inner,
                Tab::Network => page.show(ui, |ui| self.network_page(ui)).inner,
                Tab::Tools => page.show(ui, |ui| self.tools_page(ui)).inner,
                Tab::Labs => page.show(ui, |ui| self.labs_page(ui)).inner,
                Tab::Leave => page.show(ui, |ui| self.leave_page(ui)).inner,
                Tab::Check => page.show(ui, |ui| self.check_page(ui)).inner,
            }
        });
        self.show_toasts(&ctx);
        self.keyboard(&ctx);
        self.dialogs(&ctx);
        self.drops(&ctx);

        // Remember the window's size for next time.
        let zoom = ctx.zoom_factor();
        let (size, maximized) = ctx.input(|i| (i.content_rect().size() * zoom, i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)));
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

pub use pad::SMALLEST;

/// The window size from last time, if it still makes sense.
pub fn saved_size() -> Option<[f32; 2]> {
    let s = sys::setting("WindowSize")?;
    let (w, h) = s.split_once('x')?;
    let (w, h): (f32, f32) = (w.parse().ok()?, h.parse().ok()?);
    ((pad::SMALLEST[0]..=4000.0).contains(&w) && (pad::SMALLEST[1]..=2400.0).contains(&h)).then_some([w, h])
}

// ---------------------------------------------------------------- the work itself

/// Runs an action on a job's thread. `place` is where PartyUp and the mods live.
fn run(w: &Worker, action: Action, game: &Path, place: &Place) -> Result<Outcome, String> {
    let r2 = &place.r2;
    let labelled = |title: String, label: &str| Ok(Outcome { title, text: t!("app.press_play_your_party_is").into(), label: Some(label.to_string()), ..Default::default() });
    match action {
        Action::InstallZip(path) => {
            let (data, label) = read_package_zip(&path)?;
            install_zip(r2, &data)?;
            labelled(t!("app.partyup_installed", label), &label)
        }
        Action::InstallRelease(rel) => {
            let data = download(&rel, &mut w.download(&t!("common.partyup_2", rel = rel.label)))?;
            w.step(t!("app.installing_partyup_2"));
            install_zip(r2, &data)?;
            labelled(t!("app.partyup_installed_2", rel = rel.label), &rel.label)
        }
        Action::InstallNorthstar { new, over } => {
            let data = download_northstar(&new, &mut w.download(&t!("common.northstar", version = new.version)))?;
            w.step(t!("app.installing_northstar_2"));
            install_northstar(game, &data)?;
            pass_over(&over);
            done(t!("app.northstar_installed", version = new.version), t!("app.your_other_mods_partyup_and"))
        }
        Action::InstallEverything(needs) => {
            let Needs { northstar, partyup, manager, proton: ge, steam: left } = *needs;
            let mut finished: Vec<String> = Vec::new();
            let with_done = |e: String, finished: &[String]| if finished.is_empty() || e == cancelled() { e } else { t!("app.installed_before_that", e, finished = finished.join(", ")) };
            if let Some(n) = northstar {
                let data = download_northstar(&n, &mut w.download(&t!("common.northstar", version = n.version)))?;
                w.step(t!("app.installing_northstar_2"));
                install_northstar(game, &data)?;
                pass_over("");
                finished.push(t!("common.northstar", version = n.version));
            }
            let mut label = None;
            let mut later = false;
            if let Some(r) = partyup {
                let data = download(&r, &mut w.download(&t!("common.partyup_3", r = r.label))).map_err(|e| with_done(e, &finished))?;
                w.step(t!("app.installing_partyup_2"));
                install_zip(r2, &data).map_err(|e| with_done(e, &finished))?;
                save_label(&r.label);
                finished.push(t!("common.partyup_3", r = r.label));
                label = Some(r.label);
            }
            // Picking it for the game without having it would leave the game with nothing.
            let ge = match ge {
                None if left.contains(&steam::Change::Proton(true)) => Some(proton::newest().map_err(|e| with_done(e, &finished))?),
                ge => ge,
            };
            if let Some(ge) = ge {
                let restart = w.launch(|p| proton::get(&ge, p, &mut w.download(&ge.version))).map_err(|e| with_done(e, &finished))?;
                later = restart && left.is_empty() && steam_running();
                finished.push(ge.version);
            }
            let mut updated = None;
            if let Some(m) = manager {
                // The manager goes last: it restarts into the new version.
                save_game_dir(game);
                updated = Some(self_update(&m, &mut w.download(&t!("common.partyup_manager", version = m.version))).map_err(|e| with_done(e, &finished))?);
            }
            let set_up = !left.is_empty();
            if set_up {
                start::set_up(w, &left).map_err(|e| with_done(e, &finished))?;
            }
            if let Some(exe) = updated {
                return Ok(Outcome { label, then: Then::Restart(exe), ..Default::default() });
            }
            if later {
                return Ok(Outcome { title: t!("app.everything_is_installed").into(), label, then: Then::SteamLater, ..Default::default() });
            }
            if set_up {
                let text = t!("app.steams_own_play_button_starts");
                return Ok(Outcome { title: t!("app.titanfall_2_is_set_up").into(), text: text.into(), label, ..Default::default() });
            }
            Ok(Outcome { title: t!("app.everything_is_installed").into(), text: if finished.is_empty() { t!("app.it_was_all_up_to").into() } else { t!("app.press_play_when_youre_ready", finished = list(&finished)) }, label, then: Then::Nothing, ..Default::default() })
        }
        Action::Restore => {
            let v = restore_backup(r2)?;
            labelled(t!("app.partyup_is_back", v), &v)
        }
        Action::RemoveStrays => {
            let strays = stray_copies(r2);
            let removed = strays.iter().filter(|p| std::fs::remove_dir_all(p).is_ok()).count();
            done(t!("app.old_copies_removed"), t!("app.of", removed, strays = strays.len()))
        }
        Action::Fix(f) => fix::run(w, *f, game, place),
        Action::GetMods { picks, update, .. } => {
            let names = get_mods(w, &place.r2, &picks, true)?;
            match (names.as_slice(), update) {
                ([one], true) => done(t!("app.updated", one), ""),
                ([one], false) => done(t!("app.installed", one), ""),
                (all, true) => done(t!("app.mods_updated", all = all.len()), format!("{}.", all.join(", "))),
                (all, false) => done(t!("app.mods_installed", all = all.len()), format!("{}.", all.join(", "))),
            }
        }
        Action::AddMod(offer, also) => add::install(w, r2, &offer, &also),
        Action::MoveIn(from) => add::move_in(w, &from, game),
        Action::Join { server, password, catalog } => {
            let r2 = &place.r2;
            next_profile(w, place)?;
            // Start from your own choices, not from what the last server needed.
            live::restore_after_join(r2, &modman::installed(r2))?;
            let before = live::states_of(&modman::installed(r2));
            let (ask, asked) = match join(w, &server, &password, catalog.as_deref(), &before, game, place) {
                Ok(done) => done,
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
            Ok(Outcome { title: t!("common.titanfall_2_is_starting").into(), text: t!("app.it_joins_by_itself_once", server = server.name), asked, then: Then::Launched(ask), ..Default::default() })
        }
        Action::JoinNow { server, password, link, sync } => {
            w.step(t!("app.asking_titanfall_2_to_join"));
            let ask = link.ask(&server, &password, sync)?;
            sys::show_game();
            let since = Instant::now();
            loop {
                if link.state().is_some_and(|s| s.ask == ask) {
                    return Ok(Outcome { then: Then::Asked(ask), ..Default::default() });
                }
                let late = since.elapsed() > Duration::from_secs(15);
                if (late || w.cancelled()) && link.take_back() {
                    return Err(if late { t!("app.titanfall_2_didnt_answer_it").into() } else { cancelled().into() });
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
                w.step(t!("app.putting_your_mods_back_the"));
            }
            next_profile(w, place)?;
            let asked = start::northstar(w, game, place)?;
            Ok(Outcome { asked, title: t!("common.titanfall_2_is_starting").into(), text: if installed_version(r2).is_some() { t!("app.your_party_is_under_party").into() } else { String::new() }, then: Then::Launched(None), ..Default::default() })
        }
        Action::PlayOfficial => start::official(w, game),
        Action::Library(on) => start::library(w, on),
        Action::RestartSteam => {
            w.launch(|p| steam::change(&[steam::Change::Restart], p))?;
            done(t!("app.steam_is_back"), t!("app.the_new_ge_proton_is"))
        }
        Action::LetSteam(on) => start::let_steam(w, on),
        Action::SteamBack => start::steam_back(w),
        Action::Leave(_) | Action::SwitchMod(..) | Action::RemoveMod(_) | Action::UndoRemove(_) | Action::Profile(_) => Err(t!("app.that_isnt_a_background_job").into()),
    }
}

/// "A", "A and B", "A, B and C".
pub fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [all @ .., last] => t!("common.and", all = all.join(", "), last),
    }
}

/// The profile that was picked while the game was open.
fn next_profile(w: &Worker, place: &Place) -> Result<(), String> {
    if place.manager.is_none() {
        if let Some(name) = profiles::catch_up(&place.r2)? {
            w.say(t!("common.profile", name));
        }
    }
    Ok(())
}

/// Everything up to the game starting. If any of it fails, the caller puts the mods back. Returns
/// the request's number when PartyUp does the joining.
fn join(w: &Worker, server: &Server, password: &str, catalog: Option<&Catalog>, before: &live::States, game: &Path, place: &Place) -> Result<(Option<String>, bool), String> {
    let r2 = &place.r2;
    let picks = Plan::new(server, &modman::installed(r2), catalog).picks();
    get_mods(w, r2, &picks, false)?;
    let now = modman::installed(r2);
    let plan = Plan::new(server, &now, catalog);
    if let Some((name, version, _)) = plan.mods.iter().find(|(_, _, h)| !matches!(h, Some(live::Have::Ready | live::Have::SwitchOn))) {
        return Err(t!("app.needs_which_isnt_on_thunderstore", server = server.name, name, version));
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
    let asked = start::northstar(w, game, place)?;
    Ok((ask, asked))
}

/// Downloads and installs packages, in order. Returns their names.
fn get_mods(w: &Worker, r2: &Path, picks: &[Pick], replace: bool) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for (i, pick) in picks.iter().enumerate() {
        let name = pick.id.name.replace('_', " ");
        let what = if picks.len() > 1 { t!("app.of_2", name, i = i + 1, picks = picks.len()) } else { name.clone() };
        let step = match &pick.from {
            Some(new) => add::update(w, r2, pick, new, &what),
            None => thunderstore::fetch(pick, &mut w.download(&what)).and_then(|data| {
                w.step(&t!("app.installing", name));
                modman::install_package(r2, &pick.id, &data, replace, None).map(|_| ())
            }),
        };
        match step {
            Ok(_) => names.push(name),
            Err(e) if e == cancelled() || names.is_empty() => return Err(e),
            Err(e) => return Err(t!("app.installed_before_that_2", e, names = names.join(", "))),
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
        if !sys::left() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&file, &d);
        }
        Some(d)
    })?;
    // Half a file from a manager that was closed would stay broken forever.
    let img = image::load_from_memory(&data).inspect_err(|_| {
        let _ = std::fs::remove_file(&file);
    });
    let img = img.ok()?.thumbnail_exact(112, 112).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([112, 112], img.as_raw()))
}

// How many, on its own or in the middle of a sentence.
fn mods(n: usize) -> String {
    if n == 1 { t!("app.1_mod").into() } else { t!("app.mods", n) }
}

fn servers(n: usize) -> String {
    if n == 1 { t!("app.1_server").into() } else { t!("app.servers", n) }
}

fn pilots(n: usize) -> String {
    if n == 1 { t!("app.1_pilot").into() } else { t!("app.pilots", n) }
}

fn channel_title(c: &str) -> String {
    // Only plain letters change, so version numbers and names in other alphabets stay as they are.
    let mut t = c.to_string();
    if let Some(f) = t.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    t
}
