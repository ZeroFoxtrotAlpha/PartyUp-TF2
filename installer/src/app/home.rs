//! Home: whether you're ready to play and what to do if not, who's online, and the checklist of
//! everything PartyUp needs.

use super::*;

const ROW_HEIGHT: f32 = super::servers::ROW;

/// Something that has to come from somewhere else first. The manager opens the right page and waits, but it
/// never installs these.
#[derive(Clone, Copy, PartialEq)]
pub enum Next {
    Steam,
    Game,
    /// Steam is downloading it.
    GameComing,
    Ea,
}

const STEAM_PAGE: &str = "https://store.steampowered.com/about/";
const EA_PAGE: &str = "https://www.ea.com/ea-app";

impl App {
    /// The first of these that isn't there yet.
    pub(super) fn next_step(&self) -> Option<Next> {
        match &self.game {
            _ if !self.steam.0 => Some(Next::Steam),
            None => Some(Next::Game),
            Some(g) if self.northstar.is_none() && steam::still_coming(g) => Some(Next::GameComing),
            _ if !self.ea.0 => Some(Next::Ea),
            _ => None,
        }
    }

    pub(super) fn home(&mut self, ui: &mut egui::Ui) {
        let height = (ui.available_height() * 0.4).clamp(216.0, 340.0);
        let (sky, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let drop = self.dropped.map(|t| (t.elapsed().as_secs_f32() / 0.9).min(1.0));
        paint_scene(ui.painter(), sky, drop);
        if drop.map(|d| d < 1.0).unwrap_or(false) {
            ui.ctx().request_repaint();
        }
        let area = Rect::from_min_max(sky.left_top() + vec2(30.0, 34.0), sky.right_bottom() - vec2(30.0, 20.0));
        let mut hero = ui.new_child(egui::UiBuilder::new().max_rect(area));
        self.hero(&mut hero);

        egui::Frame::new().inner_margin(Margin { left: 26, right: 26, top: 2, bottom: 0 }).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.warnings(ui);
                self.first_time(ui);
                let (wide, gap) = (ui.available_width(), 22.0);
                let right = (wide * 0.4).clamp(290.0, 400.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.vertical(|ui| {
                        ui.set_width(wide - right - gap);
                        self.busy_servers(ui);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(right);
                        self.setup(ui);
                    });
                });
                ui.add_space(20.0);
            });
        });
    }

    /// The headline: one sentence on where things stand, and the one thing to do about it.
    fn hero(&mut self, ui: &mut egui::Ui) {
        let n = self.needs();
        let checking = self.checking_releases || self.checking_northstar;
        let missing = self.target == Target::Northstar && (self.northstar.is_none() || self.installed.is_none());
        let offline = matches!(self.releases, Some(Err(_))) || matches!(self.northstars, Some(Err(_)));
        let starting = self.starting();
        let next = self.next_step();
        if self.went_for.is_some() && self.went_for != next {
            self.went_for = None;
        }

        let (title, text) = if let (Some(j), false) = (&self.job, starting) {
            (headline(&j.name), if j.step.is_empty() { t!("home.one_moment").into() } else { j.step.clone() })
        } else if self.game_up() {
            self.in_game()
        } else if starting {
            (t!("home.stand_by_for_titanfall").into(), self.job.as_ref().map(|j| if j.step.is_empty() { t!("home.getting_everything_ready").into() } else { j.step.clone() }).unwrap_or_default())
        } else if let Some(next) = next {
            match next {
                Next::Steam => (t!("home.steam_isnt_installed").into(), t!("home.install_steam_and_sign_in").into()),
                Next::Game => (t!("home.titanfall_2_isnt_here_yet").into(), t!("home.install_it_in_steam_or").into()),
                Next::GameComing => (t!("home.titanfall_2_is_on_its").into(), t!("home.steam_is_still_downloading_it").into()),
                Next::Ea => (t!("home.the_ea_app_isnt_installed").into(), t!("home.titanfall_2_starts_through_it").into()),
            }
        } else if missing && n.any() {
            let what = match (&self.northstar, &self.installed) {
                (None, None) => t!("home.northstar_and_partyup_still_need"),
                (None, _) => t!("home.northstar_still_needs_to_be"),
                _ => t!("home.partyup_still_needs_to_be"),
            };
            (t!("home.one_click_to_go").into(), what.into())
        } else if missing && offline {
            (t!("home.cant_reach_github").into(), t!("home.nothing_can_be_downloaded_right").into())
        } else if missing && checking {
            (t!("home.checking_whats_new").into(), t!("home.one_moment").into())
        } else if missing {
            (t!("home.partyup_isnt_installed").into(), t!("home.theres_no_build_online_right", channel = self.channel))
        } else if let Some(b) = &self.broken {
            let ours = b.name == MOD_NAME;
            let way = if !ours { t!("home.switch_it_off_below_then") } else if self.back().is_some() { t!("home.go_back_to_the_version") } else { t!("home.pick_another_version_on_versions") };
            let title = if b.menus { t!("common.the_games_menus_didnt_load") } else { t!("common.your_last_match_didnt_load") };
            let name = if ours { MOD_NAME } else { &b.name };
            (title.into(), if b.menus { t!("home.stopped_them", name, way) } else { t!("home.stopped_it", name, way) })
        } else if !n.steam.is_empty() {
            (t!("home.one_step_to_go").into(), t!("home.titanfall_2_needs_a_few").into())
        } else if n.any() {
            let mut parts = Vec::new();
            if let Some(x) = &n.northstar {
                parts.push(t!("common.northstar", version = x.version));
            }
            if let Some(x) = &n.partyup {
                parts.push(t!("home.partyup", version = x.label));
            }
            if let Some(x) = &n.manager {
                parts.push(t!("common.partyup_manager", version = x.version));
            }
            parts.extend(n.proton.iter().map(|_| t!("home.the_part_for_linux").to_string()));
            let list = list(&parts);
            (if parts.len() > 1 { t!("home.updates_are_ready").into() } else { t!("home.an_update_is_ready").into() }, t!("home.can_be_installed_you_can", list))
        } else if self.target == Target::Official {
            (t!("home.ready_to_play").into(), t!("home.play_starts_the_official_game").into())
        } else if self.proton.as_ref().is_some_and(|p| !p.started) {
            (t!("home.ready_for_the_first_start").into(), t!("home.it_takes_a_few_minutes").into())
        } else {
            (t!("home.ready_to_play").into(), self.online_line())
        };

        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new(title).font(display(36.0)));
        ui.set_max_width((ui.available_width() * 0.66).max(360.0));
        ui.add(egui::Label::new(RichText::new(text).font(body(16.0)).color(mix(MIST, TEXT, 0.45))).wrap());
        ui.add_space(12.0);

        if let Some(j) = &self.job {
            if !starting {
                let (r, _) = ui.allocate_exact_size(vec2(360.0, 6.0), Sense::hover());
                progress(ui, r, j.fraction, AMBER);
            }
            return;
        }
        ui.horizontal(|ui| {
            let get = match next.filter(|_| !self.game_up()) {
                Some(Next::Steam) => Some((t!("home.get_steam"), t!("home.opens_steams_download_page"), STEAM_PAGE)),
                Some(Next::Game) => Some((t!("home.install_in_steam"), t!("home.opens_titanfall_2s_install_page"), TF2_STEAM_INSTALL)),
                Some(Next::Ea) => Some((t!("home.get_the_ea_app"), t!("home.opens_its_download_page"), EA_PAGE)),
                _ => None,
            };
            if let Some((name, tip, page)) = get {
                if btn(Kind::Primary, name).icon(icon::DOWNLOAD).size(46.0, 17.0).tip(tip).clicked(ui) {
                    self.went_for = next;
                    sys::open_url(page);
                }
                if self.game.is_none() && btn(Kind::Plain, t!("home.choose_its_folder")).icon(icon::FOLDER).size(46.0, 17.0).clicked(ui) {
                    self.pick_folder();
                }
                if self.went_for.is_some() {
                    ui.add(egui::Spinner::new().size(16.0).color(STEEL));
                    ui.label(weak(t!("home.waiting_for_it")));
                }
            } else if next.is_some() {
                ui.add(egui::Spinner::new().size(16.0).color(STEEL));
            } else if !self.game_up() && n.any() && self.steam.0 && self.ea.0 {
                // One amber button at a time: this one until Play works.
                let kind = if self.ready() { Kind::Action } else { Kind::Primary };
                let text = if missing { t!("home.install_everything") } else if !n.steam.is_empty() { t!("home.set_up") } else { t!("home.update_everything") };
                let tip = if n.manager.is_some() { t!("home.the_manager_updates_last_and") } else { "" };
                if btn(kind, text).icon(icon::DOWNLOAD).size(46.0, 17.0).tip(tip).clicked(ui) {
                    let restart = !n.steam.is_empty();
                    let go = Action::InstallEverything(Box::new(n));
                    if restart {
                        self.ask_restart(go, t!("home.steam_only_takes_its_new"));
                    } else {
                        self.start(go);
                    }
                }
            } else if offline && missing && btn(Kind::Plain, t!("common.try_again")).icon(icon::REFRESH).size(46.0, 17.0).clicked(ui) {
                self.check_everything();
            }
        });
    }

    /// Linux: what Set Up does, with a check mark for what's there already.
    fn first_time(&mut self, ui: &mut egui::Ui) {
        fn in_library() -> &'static str {
            t!("home.partyup_manager_in_your_library")
        }
        if self.steam_left.is_empty() || self.game.is_none() || self.game_up() {
            return;
        }
        let left = |c: steam::Change| self.steam_left.contains(&c);
        let rows = [
            (left(steam::Change::Proton(true)), t!("home.ge_proton_for_titanfall_2"), t!("home.northstar_doesnt_start_with_the")),
            (left(steam::Change::Northstar(true)), t!("home.northstar_with_steams_play_button"), t!("home.adds_northstar_to_the_games")),
            (left(steam::Change::Library(true)), in_library(), t!("home.so_you_can_open_it")),
        ];
        let rows = rows.into_iter().filter(|r| steam::library_works() || r.1 != in_library());
        panel(ui, |ui| {
            ui.label(heading(t!("home.set_up_for_linux")));
            for (open, name, how) in rows {
                ui.horizontal(|ui| {
                    ui.set_min_height(42.0);
                    let (i, c) = if open { (icon::CLOCK, STAR) } else { (icon::OK, GOOD) };
                    glyph(ui, i, 17.0, c);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(strong(name));
                        ui.add(egui::Label::new(weak(how)).wrap());
                    });
                });
            }
        });
        ui.add_space(12.0);
    }

    /// The headline while Titanfall 2 is running: what PartyUp says is going on in there.
    fn in_game(&self) -> (String, String) {
        let Some(now) = &self.state else {
            return (t!("home.youre_in_game").into(), self.online_line());
        };
        let with = now.company().map(|c| t!("home.with", c)).unwrap_or_default();
        match (now.step, now.at) {
            (Step::Asking, _) => (t!("home.leave_your_match").into(), t!("home.titanfall_2_is_asking_before", joining = now.joining)),
            (Step::Joining, _) => (t!("home.on_your_way").into(), t!("home.joining", joining = now.joining)),
            (_, Where::Match | Where::Private) if now.own && !now.hosting && !with.is_empty() => (
                t!("home.youre_in_a_private_match").into(),
                t!("home.your_party_isnt_in_it").into(),
            ),
            (_, Where::Match) if now.private_match() => (t!("home.youre_in_a_private_match").into(), if now.own { t!("home.playing_your_own_match", with) } else { t!("home.playing_your_party_leaders_match", with) }),
            (_, Where::Match) => (t!("home.youre_in_a_match").into(), t!("home.playing_on", server = now.server, with)),
            (_, Where::Private) if now.private_match() => (t!("home.youre_in_a_private_lobby").into(), if with.is_empty() { t!("home.its_just_you_so_far").into() } else { t!("home.getting_a_match_ready", with) }),
            (_, Where::Private) => (t!("home.youre_in_a_private_lobby").into(), t!("home.on", server = now.server, with)),
            (_, Where::Lobby) if !with.is_empty() => (t!("home.youre_in_the_lobby").into(), t!("home.in_a_party", with, now = self.party_line(now))),
            (_, Where::Lobby) => (t!("home.youre_in_the_lobby").into(), self.online_line()),
            _ => (t!("home.youre_in_game").into(), self.online_line()),
        }
    }

    /// How ready the party is while there's somebody to wait for, or else who's online.
    fn party_line(&self, now: &crate::link::State) -> String {
        match (now.leader, now.not_ready) {
            (true, 0) => t!("home.everyone_is_ready_so_you").into(),
            (true, 1) => t!("home.1_of_them_still_has").into(),
            (true, n) => t!("home.of_them_still_have_to", n),
            _ => self.online_line(),
        }
    }

    /// "16 pilots are on 7 servers right now. Thunder and Cole are in Titanfall 2."
    fn online_line(&self) -> String {
        let players = match (&self.servers, &self.servers_error) {
            (Some(list), _) => {
                let (n, on) = (list.iter().map(|s| s.players).sum::<u32>(), list.iter().filter(|s| s.players > 0).count());
                match n {
                    0 => t!("home.nobody_is_on_a_northstar", list = servers(list.len())),
                    1 => t!("home.1_pilot_is_on_northstar").to_string(),
                    _ => t!("home.pilots_are_on_right_now", n, on = servers(on)),
                }
            }
            (None, Some(_)) => t!("home.couldnt_load_the_northstar_server").into(),
            _ => t!("home.looking_for_servers").into(),
        };
        match self.friends.as_deref() {
            None | Some([]) => players,
            Some([_]) if self.streamer => t!("home.a_friend_is_in_titanfall", players),
            Some(f) if self.streamer => t!("home.friends_are_in_titanfall_2", players, many = f.len()),
            Some([a]) => t!("home.is_in_titanfall_2", players, a),
            Some([a, b]) => t!("home.and_are_in_titanfall_2", players, a, b),
            Some([a, b, _]) => t!("home.and_another_friend_are_in", players, a, b),
            Some([a, b, rest @ ..]) => t!("home.and_more_friends_are_in", players, a, b, rest = rest.len()),
        }
    }

    /// The version to go back to. That only helps if it's another build than the one that's in.
    fn back(&self) -> Option<String> {
        self.backup.clone().filter(|b| Some(b) != self.build.as_ref())
    }

    /// Problems worth fixing before playing.
    fn warnings(&mut self, ui: &mut egui::Ui) {
        let mut fix = None;
        let mut show = |ui: &mut egui::Ui, text: &str, button: &str, enabled: bool, action: u8| {
            egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    glyph(ui, icon::WARN, 16.0, STAR);
                    ui.label(text);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(Kind::Plain, button).enabled(enabled).clicked(ui) {
                            fix = Some(action);
                        }
                    });
                });
            });
        };
        let free = !self.busy();
        let back = self.back();
        if let Some(b) = &self.broken {
            let ours = b.name == MOD_NAME;
            let what = if ours { t!("common.partyup", build = self.build.as_deref().unwrap_or_default()) } else { b.name.clone() };
            let what = what.trim();
            let text = if b.menus { t!("home.kept_the_games_menus_from", what) } else { t!("home.kept_your_last_match_from", what) };
            match (ours, &back) {
                (true, Some(v)) => show(ui, &text, &t!("home.go_back_to", v), free, 3),
                (true, None) => show(ui, &text, t!("home.show_versions"), true, 4),
                _ => show(ui, &text, t!("home.switch_it_off"), free, 5),
            }
        }
        if self.disabled {
            show(ui, t!("home.partyup_is_switched_off_in"), t!("home.turn_it_on"), free, 0);
        }
        if self.strays > 0 {
            show(ui, &if self.strays == 1 { t!("home.an_old_copy_of_partyup").into() } else { t!("home.old_copies_of_partyup_in", strays = self.strays) }, t!("common.remove"), free, 1);
        }
        if !self.doubled.is_empty() {
            show(ui, &if let [name] = self.doubled.as_slice() { t!("home.is_installed_twice_so_northstar", name) } else { t!("home.mods_are_installed_twice_so", doubled = self.doubled.len()) }, t!("home.show_mods"), true, 2);
        }
        match fix {
            Some(0) => {
                if let Some(e) = self.entries.iter().find(|e| e.is_partyup()).cloned() {
                    self.start(Action::SwitchMod(e, true));
                }
            }
            Some(1) => self.start(Action::RemoveStrays),
            Some(2) => {
                self.tab = Tab::Mods;
                self.mods_ui.show_installed();
            }
            Some(3) => self.start(Action::Restore),
            Some(4) => self.tab = Tab::Versions,
            Some(5) => {
                if let Some(e) = self.broken.as_ref().and_then(|b| health::culprit(b, &self.entries)) {
                    self.start(Action::SwitchMod(e, false));
                }
            }
            _ => {}
        }
    }

    fn busy_servers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(theme::tap(28.0));
            ui.label(heading(t!("home.playing_now")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn(Kind::Quiet, t!("home.browse_servers")).size(28.0, 13.5).clicked(ui) {
                    self.tab = Tab::Servers;
                }
            });
        });
        let Some(list) = self.servers.clone() else {
            return panel(ui, |ui| match &self.servers_error {
                Some(e) => {
                    ui.label(weak(e));
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(16.0).color(STEEL));
                        ui.label(weak(t!("home.asking_northstar_whos_online")));
                    });
                }
            });
        };
        let busy: Vec<Server> = list.into_iter().filter(|s| s.players > 0).take((((ui.available_height() - 56.0) / ROW_HEIGHT) as usize).clamp(4, 8)).collect();
        if busy.is_empty() {
            return panel(ui, |ui| {
                ui.label(weak(t!("home.no_northstar_server_has_players")));
            });
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        for s in &busy {
            self.server_row(ui, s, false);
        }
    }

    /// Everything the game needs and what goes with it: each with how it is, and the one thing to do about it.
    fn setup(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(theme::tap(28.0));
            ui.label(heading(t!("home.your_setup")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.checking_releases || self.checking_northstar {
                    ui.label(weak(t!("home.checking")));
                    ui.add(egui::Spinner::new().size(14.0).color(STEEL));
                } else if btn(Kind::Quiet, t!("home.check_for_updates")).icon(icon::REFRESH).size(28.0, 13.5).enabled(!self.busy()).tip(t!("home.checks_everything_here_again_whats")).clicked(ui) {
                    self.check_everything();
                }
            });
        });
        let n = self.needs();
        #[derive(Clone)]
        enum Do {
            Steam,
            Ea,
            Folder,
            Start(Action),
            Northstar(NorthstarRelease),
            PcCheck,
        }
        let mut act = None;
        const FINE: (&str, Color32) = (icon::OK, GOOD);
        const MISSING: (&str, Color32) = (icon::FAIL, BAD);
        let there = |have: bool| if have { FINE } else { MISSING };
        egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(16, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let can = !self.busy();
            let mut line = |ui: &mut egui::Ui, (i, c): (&str, Color32), name: &str, how: String, button: Option<(&str, Do)>| {
                let wide = |ui: &egui::Ui, text: &str, font| ui.painter().layout_no_wrap(text.to_string(), font, TEXT).size().x;
                let gap = ui.spacing().item_spacing.x;
                let room = ui.available_width() - wide(ui, i, theme::icons(16.0)) - gap - button.as_ref().map(|(text, _)| wide(ui, text, semibold(13.0)) + 28.0 + gap).unwrap_or(0.0);
                // Doesn't fit next to the name? Then it goes under it, on as many lines as it takes.
                let font = egui::TextStyle::Body.resolve(ui.style());
                let lines = (wide(ui, name, semibold(14.5)) + gap + wide(ui, &how, font.clone()) > room).then(|| ui.painter().layout(how.clone(), font, MIST, room).size().y);
                let under = lines.is_some();
                let tall = lines.map(|y| y + 34.0).unwrap_or(37.0);
                let row = ui.horizontal(|ui| {
                    ui.set_height(if button.is_some() { theme::tap(tall) } else { tall });
                    glyph(ui, i, 16.0, c);
                    if under {
                        ui.allocate_ui_with_layout(vec2(room, tall - 14.0), Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(strong(name));
                            ui.add(egui::Label::new(weak(&how)).wrap());
                        });
                    } else {
                        ui.label(strong(name));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((text, d)) = button {
                            // Several can say Update, and they only do it for their own line.
                            let what = format!("{text}: {name}");
                            if btn(Kind::Plain, text).size(26.0, 13.0).enabled(can).called(&what).clicked(ui) {
                                act = Some(d);
                            }
                        }
                        if !under {
                            ui.add(egui::Label::new(weak(how)).truncate());
                        }
                    });
                });
                row.response
            };
            let client = |(have, up): (bool, bool)| if !have { t!("home.not_installed") } else if up { t!("home.running") } else { t!("home.closed") }.to_string();
            line(ui, there(self.steam.0), "Steam", client(self.steam), (self.steam.0 && !self.steam.1).then_some((t!("home.start"), Do::Steam)));
            if !sys::PROTON {
                line(ui, there(self.ea.0), "EA App", client(self.ea), (self.ea.0 && !self.ea.1).then_some((t!("home.start"), Do::Ea)));
            }
            let coming = matches!(self.next_step(), Some(Next::GameComing));
            let game = if self.game_up() { t!("home.running") } else if coming { t!("home.downloading") } else if self.game.is_some() { t!("common.installed") } else { t!("common.not_found") };
            line(ui, if coming { (icon::CLOCK, MIST) } else { there(self.game.is_some()) }, t!("common.titanfall_2"), game.into(), self.game.is_none().then_some((t!("common.choose"), Do::Folder)));
            // `online` is what the check said: None while it's still running.
            let part = |have: &Option<String>, new: Option<String>, online: Option<bool>| match (have, new, online) {
                (None, _, _) => (MISSING, t!("home.not_installed").to_string()),
                (Some(h), Some(v), _) => ((icon::ARROW_UP, STAR), t!("home.is_out", have = h, v)),
                (Some(h), None, None) => ((icon::CLOCK, MIST), h.clone()),
                (Some(h), None, Some(true)) => (FINE, h.clone()),
                (Some(h), None, Some(false)) => (FINE, t!("home.couldnt_check", have = h)),
            };
            let releases = self.releases.as_ref().map(|r| r.is_ok());
            let update = t!("common.update");
            let (state, how) = part(&self.northstar, n.northstar.as_ref().map(|x| x.version.clone()), self.northstars.as_ref().map(|r| r.is_ok()));
            line(ui, state, "Northstar", how, n.northstar.clone().filter(|_| self.northstar.is_some()).map(|x| (update, Do::Northstar(x))));
            // A check mark is only for a released build of the channel you picked, or a stable one.
            let standing = self.standing().filter(|_| n.partyup.is_none() && releases.is_some());
            let odd = self.build.as_ref().and_then(|b| match standing? {
                Standing::Fine => None,
                Standing::OtherChannel => Some((t!("home.build", b, b2 = channel_of(b)), t!("home.this_partyup_build_isnt_from", channel = channel_title(&self.channel)))),
                Standing::Unreleased => Some((t!("home.unreleased", b), t!("home.this_partyup_build_isnt_released").to_string())),
            });
            let (state, how) = match &odd {
                Some((how, _)) => ((icon::WARN, TEST), how.clone()),
                None => part(&self.build, n.partyup.as_ref().map(|x| x.label.clone()), releases),
            };
            line(ui, state, "PartyUp", how, n.partyup.clone().filter(|_| self.build.is_some()).map(|x| (update, Do::Start(Action::InstallRelease(x)))));
            let (state, how) = part(&Some(MANAGER_VERSION.to_string()), n.manager.as_ref().map(|x| x.version.clone()), releases);
            let only = n.manager.clone().map(|m| Needs { manager: Some(m), ..Default::default() });
            line(ui, state, t!("common.manager"), how, only.map(|n| (update, Do::Start(Action::InstallEverything(Box::new(n))))));
            let (state, how) = self.split_screen_line();
            line(ui, state, t!("home.split_screen"), how, Some((t!("check.pc_check"), Do::PcCheck)));
            if let Some((_, why)) = &odd {
                let newest = self.channels().and_then(|c| c.newest_on(&self.channel)).map(|r| t!("home.to_switch_install_on_versions", r = r.label)).unwrap_or_default();
                ui.add_space(4.0);
                ui.add(egui::Label::new(small(format!("{why}{newest}"))).wrap());
                ui.add_space(8.0);
            }
        });
        ui.add_space(4.0);
        if btn(Kind::Plain, t!("fix.fix_problems")).icon(icon::WRENCH).width(ui.available_width()).enabled(!self.busy() && self.game.is_some()).tip(t!("fix.looks_at_everything_here_and")).clicked(ui) {
            self.fix_problems();
        }
        match act {
            Some(Do::Steam) => self.spawn_job(t!("common.starting_steam"), true, |w| {
                w.launch(ensure_steam)?;
                done(t!("home.steam_is_running"), "")
            }),
            Some(Do::Ea) => self.spawn_job(t!("home.starting_the_ea_app"), true, |w| {
                w.launch(ensure_ea)?;
                done(t!("home.the_ea_app_is_running"), "")
            }),
            Some(Do::Folder) => self.pick_folder(),
            Some(Do::Start(action)) => self.start(action),
            Some(Do::Northstar(new)) => self.get_northstar(new),
            Some(Do::PcCheck) => self.tab = Tab::Check,
            None => {}
        }
    }
}

/// "Installing everything" as "Installing Everything". A language that doesn't do that has "*" there.
fn headline(s: &str) -> String {
    let small: Vec<&str> = t!("home.small_words_in_a_headline").split(' ').collect();
    if small == ["*"] {
        return s.to_string();
    }
    s.split(' ').map(|w| if small.contains(&w) { w.to_string() } else { channel_title(w) }).collect::<Vec<_>>().join(" ")
}

/// Home's picture: ridgelines at dusk under the north star. When you press Play, a titan drops.
fn paint_scene(p: &egui::Painter, r: Rect, drop: Option<f32>) {
    let p = p.with_clip_rect(r);
    let sky_top = Color32::from_rgb(0x12, 0x1D, 0x38);
    let sky_low = Color32::from_rgb(0x36, 0x50, 0x86);
    let quad = |m: &mut egui::Mesh, a: Rect, top: Color32, low: Color32| {
        let i = m.vertices.len() as u32;
        m.colored_vertex(a.left_top(), top);
        m.colored_vertex(a.right_top(), top);
        m.colored_vertex(a.right_bottom(), low);
        m.colored_vertex(a.left_bottom(), low);
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    };
    let mut sky = egui::Mesh::default();
    quad(&mut sky, r, sky_top, sky_low);
    p.add(egui::Shape::mesh(sky));

    let glow = |c: egui::Pos2, rx: f32, ry: f32, color: Color32| {
        let mut m = egui::Mesh::default();
        m.colored_vertex(c, color);
        for i in 0..=48 {
            let a = std::f32::consts::TAU * i as f32 / 48.0;
            m.colored_vertex(c + vec2(a.cos() * rx, a.sin() * ry), Color32::TRANSPARENT);
        }
        for i in 1..=48 {
            m.add_triangle(0, i, i + 1);
        }
        p.add(egui::Shape::mesh(m));
    };
    let star_at = pos2(r.left() + r.width() * 0.8, r.top() + r.height() * 0.3);
    let ground = r.bottom() - r.height() * 0.3;
    // The last light behind the ridges.
    glow(pos2(star_at.x, ground + 26.0), r.width() * 0.42, r.height() * 0.46, AMBER.gamma_multiply(0.42));

    // Always the same stars, in no pattern.
    let rnd = |n: u32| {
        let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
        x ^= x >> 15;
        x = x.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 13;
        (x % 10_000) as f32 / 10_000.0
    };
    for i in 0..90 {
        let (x, y) = (rnd(i * 3 + 1), 0.62 * rnd(i * 3 + 2));
        // None behind the headline.
        if x < 0.56 && (0.1..0.52).contains(&y) {
            continue;
        }
        let at = pos2(r.left() + r.width() * x, r.top() + r.height() * y);
        p.circle_filled(at, 0.6 + rnd(i * 3 + 3) * 0.8, TEXT.gamma_multiply(0.15 + 0.4 * rnd(i * 7 + 5)));
    }

    glow(star_at, 62.0, 62.0, STAR.gamma_multiply(0.34));
    p.add(star(star_at, 27.0, 3.6, 4, STAR));
    p.add(star(star_at, 10.0, 3.0, 4, TEXT));

    // Three ridgelines, nearer ones darker, the last one running into the page below.
    let layers = [(0.60, 0.20, 74.0, 11u32, Color32::from_rgb(0x2B, 0x40, 0x6E)), (0.74, 0.19, 52.0, 47, Color32::from_rgb(0x1C, 0x2C, 0x50)), (0.90, 0.15, 38.0, 83, HULL)];
    for (n_layer, (base, tall, step, seed, color)) in layers.into_iter().enumerate() {
        let mut m = egui::Mesh::default();
        let n = (r.width() / step).ceil() as u32 + 1;
        let low = if color == HULL { HULL } else { mix(color, HULL, 0.55) };
        for i in 0..=n {
            // Peaks and saddles alternate, so it reads as mountains and not as static.
            let peak = if i % 2 == 0 { 0.55 + 0.45 * rnd(seed + i) } else { 0.32 * rnd(seed + i * 5) };
            let x = r.left() + i as f32 * step - step * 0.5 * rnd(seed);
            m.colored_vertex(pos2(x, r.top() + r.height() * (base - tall * peak)), color);
            m.colored_vertex(pos2(x, r.bottom() + 1.0), low);
        }
        for i in 0..n {
            let a = i * 2;
            m.add_triangle(a, a + 1, a + 2);
            m.add_triangle(a + 1, a + 3, a + 2);
        }
        p.add(egui::Shape::mesh(m));
        // The drop: from the star into the valley behind the second ridge.
        if let (Some(t), 0) = (drop, n_layer) {
            let fall = (t / 0.55).min(1.0).powi(2);
            let land = pos2(star_at.x - r.width() * 0.13, r.top() + r.height() * 0.68);
            let head = star_at + (land - star_at) * fall;
            if t < 0.98 {
                let tail = star_at + (land - star_at) * (fall - 0.45).max(0.0);
                for (w, a) in [(9.0, 0.16), (4.5, 0.4), (1.8, 1.0)] {
                    p.line_segment([tail, head], Stroke::new(w, STAR.gamma_multiply(a * (1.0 - ((t - 0.6) / 0.4).max(0.0)))));
                }
            }
            if t > 0.5 {
                let k = (t - 0.5) / 0.5;
                glow(land, 40.0 + 150.0 * k, 26.0 + 60.0 * k, STAR.gamma_multiply(0.8 * (1.0 - k)));
            }
        }
    }
}
