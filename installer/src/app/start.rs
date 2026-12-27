//! What Play starts and how: the arrow next to it, Steam's question, and the launch options.

use super::*;
use crate::steam::{self, Change};

/// What Play starts. The arrow next to it picks.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Target {
    Northstar,
    Official,
}

impl Target {
    /// Every one, with what it is.
    fn all() -> [(Target, &'static str); 2] {
        [(Target::Northstar, t!("start.multiplayer_with_your_mods_and")), (Target::Official, t!("start.titanfall_2_without_northstar_and"))]
    }

    const SETTING: &'static str = "PlayWhat";

    pub fn saved() -> Target {
        match sys::setting(Target::SETTING).as_deref() {
            Some("official") => Target::Official,
            _ => Target::Northstar,
        }
    }

    pub fn save(self) {
        // Northstar is the default, so it isn't written down.
        let name = match self {
            Target::Northstar => "",
            Target::Official => "official",
        };
        sys::set_setting(Target::SETTING, name);
    }

    fn name(self) -> &'static str {
        match self {
            Target::Northstar => "Northstar",
            Target::Official => t!("start.official_game"),
        }
    }
}

/// How starting the game is set up on this PC.
#[derive(Default)]
pub struct Here {
    saved: steam::Saved,
    /// Steam can start this copy of the game.
    pub copy: bool,
    /// `-northstar` is in Steam's launch options. None if there's no telling.
    pub northstar: Option<bool>,
    /// The text box in Tools.
    options: String,
    /// When the game was started, until it's up.
    since: Option<Instant>,
    /// For `steam::lost_settings`, and whether you've been told.
    lost: Option<String>,
    told: bool,
}

/// The game is usually up well before this. Until then, Play doesn't start it a second time by mistake.
const COMING_UP: Duration = Duration::from_secs(45);

impl App {
    pub(super) fn look_at_steam(&mut self) {
        self.starts.copy = self.game.as_deref().is_some_and(steam::has);
        self.starts.northstar = self.starts.saved.northstar();
        if self.game_up() || self.starts.since.is_some_and(|t| t.elapsed() > COMING_UP) {
            self.starts.since = None;
        }
        if !self.starts.told && !self.busy() && self.modal.is_none() && steam::lost_settings(&mut self.starts.lost) {
            self.starts.told = true;
            self.log(t!("start.steam_couldnt_read_its_settings"));
            if !self.steam.1 {
                return self.start(Action::SteamBack);
            }
            self.modal = Some(Modal::Ask {
                title: t!("start.steam_lost_its_settings").into(),
                text: t!("start.steam_couldnt_read_its_settings_file_after_its_launch").into(),
                answers: vec![(Kind::Primary, t!("start.restart_steam").into(), Answer::Do(Action::SteamBack)), (Kind::Plain, t!("start.not_now").into(), Answer::No)],
            });
        }
    }

    pub(super) fn read_options(&mut self) {
        self.starts.options = own_options();
    }

    /// The game has been started. `asked`: Steam had a question first.
    pub(super) fn on_its_way(&mut self, asked: bool) {
        self.starts.since = (!self.game_up()).then(Instant::now);
        // Said once, and only where Tools can do something about it.
        if asked && self.starts.northstar == Some(false) && sys::setting("SteamAsks").is_none() {
            sys::set_setting("SteamAsks", "said");
            self.modal = Some(Modal::Ask {
                title: t!("start.steam_asks_every_time").into(),
                text: t!("start.steam_wants_a_yes_before").into(),
                answers: vec![(Kind::Primary, t!("start.open_tools").into(), Answer::Tools), (Kind::Plain, t!("start.not_now").into(), Answer::No)],
            });
        }
    }

    pub(super) fn ready(&self) -> bool {
        self.game.is_some() && self.steam.0 && self.ea.0 && self.proton.as_ref().is_none_or(|p| p.picked()) && self.northstar.is_some()
    }

    /// The game is on its way: Play, or Join.
    pub(super) fn starting(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.plays)
    }

    pub(super) fn play(&mut self) {
        let action = match self.target {
            Target::Northstar => Action::Play,
            Target::Official => Action::PlayOfficial,
        };
        self.start(action);
    }

    /// Play was pressed while the game is open, or was started a moment ago. True if that's so.
    pub(super) fn open_already(&mut self, action: &Action) -> bool {
        if !matches!(action, Action::Play | Action::PlayOfficial) {
            return false;
        }
        let ask = |title: &str, text: &str, answers: Vec<(Kind, String, Answer)>| Some(Modal::Ask { title: title.into(), text: text.into(), answers });
        if self.game_up() {
            self.modal = ask(
                t!("start.titanfall_2_is_already_open"),
                t!("start.starting_it_again_closes_it"),
                vec![(Kind::Primary, t!("start.back_to_game").into(), Answer::Game), (Kind::Plain, t!("start.close_and_start_again").into(), Answer::Again(action.clone())), (Kind::Plain, t!("common.cancel").into(), Answer::No)],
            );
            return true;
        }
        if self.starts.since.take().is_some() {
            self.modal = ask(
                t!("start.titanfall_2_is_still_starting"),
                t!("start.it_was_started_a_moment"),
                vec![(Kind::Primary, t!("start.wait_for_it").into(), Answer::No), (Kind::Plain, t!("start.start_it_again").into(), Answer::Do(action.clone()))],
            );
            return true;
        }
        false
    }

    pub(super) fn play_button(&mut self, ui: &mut egui::Ui) {
        if self.game_up() {
            if btn(Kind::Primary, t!("start.back_to_game")).icon(icon::GAMEPAD).size(54.0, 18.0).width(ui.available_width()).tip(t!("start.brings_titanfall_2_to_the")).clicked(ui) {
                sys::show_game();
            }
            return;
        }
        let tip = match (self.ready(), self.target) {
            (false, _) => t!("common.install_whats_missing_on_home"),
            (_, Target::Northstar) if sys::PROTON => t!("start.steam_starts_titanfall_2_with"),
            (_, Target::Official) if sys::PROTON => t!("start.steam_starts_titanfall_2_without"),
            (_, Target::Northstar) => t!("start.starts_steam_and_the_ea"),
            (_, Target::Official) => t!("start.starts_steam_and_the_ea_2"),
        };
        let (play, arrow) = play_btn(ui, if self.starting() { t!("start.starting") } else { t!("start.play") }, self.target.name(), self.ready() && !self.busy(), true, tip);
        if play.clicked() {
            self.play();
        }
        let Some(arrow) = arrow else { return };
        let mut now = None;
        egui::Popup::menu(&arrow).align(egui::RectAlign::TOP_END).width(290.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (target, about) in Target::all() {
                if menu_item(ui, target == self.target, target.name(), about) {
                    now = Some(target);
                    ui.close();
                }
            }
        });
        if let Some(target) = now {
            self.target = target;
            target.save();
        }
    }

    /// Tools: Steam's question, and launch options.
    pub(super) fn start_tools(&mut self, ui: &mut egui::Ui) {
        let mut flip = None;
        panel(ui, |ui| {
            ui.label(heading(t!("start.starting_the_game")));
            if let (true, Some(on)) = (self.starts.copy, self.starts.northstar) {
                ui.horizontal(|ui| {
                    if switch(ui, on, !self.busy(), t!("start.let_steam_start_northstar")).clicked() {
                        flip = Some(!on);
                    }
                    ui.label(strong(t!("start.let_steam_start_northstar")));
                });
                ui.label(weak(t!("start.saves_northstar_in_steams_launch")));
                ui.add_space(6.0);
            }
            ui.label(strong(t!("start.launch_options")));
            if field(ui, &mut self.starts.options, t!("start.launch_options"), t!("start.for_example_novid"), ui.available_width().min(520.0)).changed() {
                sys::set_setting("LaunchOptions", self.starts.options.trim());
            }
            let odd = self.starts.options.matches('"').count() % 2 == 1;
            let quiet = self.starts.copy && self.starts.northstar == Some(true) && !self.starts.options.trim().is_empty();
            if odd {
                ui.label(RichText::new(t!("start.theres_a_quotation_mark_missing")).font(body(14.0)).color(STAR));
            } else if quiet && sys::PROTON {
                ui.label(weak(t!("start.used_each_time_you_press")));
            } else if quiet {
                ui.label(weak(t!("start.used_each_time_you_press_play_with_these_the")));
            } else {
                ui.label(weak(t!("start.used_each_time_you_press_play_or_join_a")));
            }
        });
        if let Some(on) = flip {
            self.ask_steam(on);
        }
    }

    /// The switch was flipped. Steam has to be closed for it, so that's asked first.
    fn ask_steam(&mut self, on: bool) {
        if !self.steam.1 {
            return self.start(Action::LetSteam(on));
        }
        self.ask_restart(Action::LetSteam(on), if on { t!("start.your_other_launch_options_stay") } else { t!("start.your_other_launch_options_stay_steam_only_lets_go") });
    }

    /// Steam has to be closed for this. If it's open, that's asked first.
    pub(super) fn ask_restart(&mut self, action: Action, what: &str) {
        if !self.steam.1 {
            return self.start(action);
        }
        // In Game Mode Steam is all there is on the screen.
        let how = if sys::sandboxed() {
            t!("start.flatpak_keeps_the_manager_apart")
        } else {
            t!("start.the_manager_closes_it_and")
        };
        let what = format!("{what} {how}.");
        let what = if sys::gaming_mode() { t!("start.the_screen_goes_dark_for", what) } else { what };
        let busy = steam::busy();
        let text = match busy {
            Some(b) => t!("start.and_restarting_steam_stops_that", b, what),
            None => what,
        };
        let restart = if busy.is_some() { (Kind::Danger, t!("start.restart_steam_anyway").into(), Answer::Do(action)) } else { (Kind::Primary, t!("start.restart_steam").into(), Answer::Do(action)) };
        self.modal = Some(Modal::Ask { title: t!("start.steam_has_to_restart").into(), text, answers: vec![restart, (Kind::Plain, if busy.is_some() { t!("start.not_now") } else { t!("common.cancel") }.into(), Answer::No)] });
    }
}

/// How many starts are being watched for a second game from Steam.
static WATCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Starts Northstar: true if Steam asked first.
pub fn northstar(w: &Worker, game: &Path, place: &Place) -> Result<bool, String> {
    let (asked, late) = w.launch(|on| play(game, place.profile(), on))?;
    if let Some(late) = late {
        let bus = w.bus.clone();
        WATCHED.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            if late.only_one() {
                bus.send(Msg::Log(t!("start.steam_started_titanfall_2_a").into()));
            }
            WATCHED.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(asked)
}

/// Closing the window doesn't end that.
pub fn finish_watching() {
    while WATCHED.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn official(w: &Worker, game: &Path) -> Result<Outcome, String> {
    w.launch(|on| play_official(game, on))?;
    let still = steam::has(game) && steam::Saved::default().northstar() == Some(true);
    let text = if still { t!("start.steam_is_still_set_to") } else { t!("start.without_northstar_mods_and_partyup") };
    Ok(Outcome { title: t!("start.the_official_game_is_starting").into(), text: text.into(), then: Then::Launched(None), ..Default::default() })
}

pub fn let_steam(w: &Worker, on: bool) -> Result<Outcome, String> {
    // Set Up doesn't switch it on again after you've switched it off.
    sys::set_setting(steam::NO_NORTHSTAR, if on { "" } else { "yes" });
    w.launch(|p| steam::change(&[Change::Northstar(on)], p))?;
    if on {
        done(t!("start.steam_starts_northstar"), t!("start.play_is_one_click_again"))
    } else {
        done(t!("start.steam_starts_the_official_game"), t!("start.northstar_is_out_of_its"))
    }
}

/// The settings Steam needs before the first start on Linux, and the manager in the app menu.
pub fn set_up(w: &Worker, left: &[Change]) -> Result<(), String> {
    // A store does that itself.
    #[cfg(not(windows))]
    if let Some(Err(e)) = store().is_none().then(sys::own_file).map(|me| me.and_then(|me| crate::setup::add_to_menu(&me))) {
        w.say(t!("start.couldnt_add_the_manager_to", e));
    }
    w.launch(|p| steam::change(left, p))?;
    sys::set_setting(crate::proton::SET_UP, "yes");
    Ok(())
}

pub fn library(w: &Worker, on: bool) -> Result<Outcome, String> {
    w.launch(|p| steam::change(&[Change::Library(on)], p))?;
    if on {
        done(t!("start.in_your_library"), t!("start.partyup_manager_is_in_steam"))
    } else {
        done(t!("start.out_of_your_library"), t!("start.partyup_manager_isnt_in_steam"))
    }
}

pub fn steam_back(w: &Worker) -> Result<Outcome, String> {
    w.launch(|p| steam::change(&[Change::Back], p))?;
    done(t!("start.steam_has_its_settings_back"), t!("start.theyre_the_way_they_were"))
}
