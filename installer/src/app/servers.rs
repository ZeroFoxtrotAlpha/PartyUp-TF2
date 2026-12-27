//! Servers: who's playing what on Northstar right now, and one click to get the mods a server
//! needs and join it.

use super::*;
use crate::servers::Have;

pub struct View {
    text: String,
    /// Hide servers nobody is on.
    hide_empty: bool,
    /// Hide servers without room for you, or for your whole party.
    hide_full: bool,
    mode: String,
    region: String,
    picked: Option<String>,
    password: String,
}

impl Default for View {
    fn default() -> Self {
        View { text: String::new(), hide_empty: true, hide_full: true, mode: String::new(), region: String::new(), picked: None, password: String::new() }
    }
}

impl View {
    pub fn close(&mut self) {
        self.picked = None;
        self.password.clear();
    }
    fn pick(&mut self, id: &str) {
        if self.picked.as_deref() != Some(id) {
            self.picked = Some(id.to_string());
            self.password.clear();
        }
    }
}

impl App {
    pub(super) fn servers_page(&mut self, ui: &mut egui::Ui) {
        let mut refresh = false;
        let about = match &self.servers {
            Some(l) => t!("servers.on_online_in_all", pilots = pilots(l.iter().map(|s| s.players as usize).sum()), count = servers(l.iter().filter(|s| s.players > 0).count()), all = l.len()),
            None => String::new(),
        };
        page_title(ui, t!("common.servers"), &about, |ui| {
            if self.checking_servers {
                ui.add_sized(vec2(32.0, 32.0), egui::Spinner::new().size(16.0).color(STEEL));
            } else {
                refresh = icon_btn(icon::REFRESH, t!("common.refresh")).clicked(ui);
            }
        });
        if refresh {
            self.check_servers();
        }
        let Some(all) = self.servers.clone() else {
            return match self.servers_error.clone() {
                Some(e) => {
                    empty(ui, icon::SERVER, t!("servers.the_server_list_didnt_load"), &e);
                    ui.vertical_centered(|ui| {
                        if btn(Kind::Plain, t!("common.try_again")).icon(icon::REFRESH).enabled(!self.checking_servers).clicked(ui) {
                            self.check_servers();
                        }
                    });
                }
                None => empty(ui, icon::SERVER, t!("servers.loading_servers"), t!("servers.asking_northstar_whos_online")),
            };
        };

        let picked = self.servers_ui.picked.as_ref().and_then(|id| all.iter().find(|s| &s.id == id)).cloned();
        if let Some(s) = picked {
            egui::Panel::right("server_details").exact_size(322.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(PANEL).outer_margin(Margin { left: 18, right: 0, top: 0, bottom: 18 }).inner_margin(Margin::same(18))).show(ui, |ui| self.server_details(ui, &s));
        }

        let party = self.state.as_ref().map(|now| now.party).unwrap_or(1).max(1);
        // The one you're on, or are looking at, is never hidden.
        let on = self.state.as_ref().and_then(|now| all.iter().find(|s| now.on(s))).map(|s| s.id.clone()).unwrap_or_default();
        let shown = |v: &View, s: &Server| (!v.hide_empty || s.players > 0) && (!v.hide_full || s.max.saturating_sub(s.players) >= party || s.id == on || v.picked.as_ref() == Some(&s.id));
        ui.horizontal(|ui| {
            let v = &mut self.servers_ui;
            let width = (ui.available_width() - 216.0).clamp(120.0, 210.0);
            search(ui, &mut v.text, t!("servers.search_servers"), width);
            toggle(ui, &mut v.hide_empty, t!("servers.hide_empty"));
            toggle(ui, &mut v.hide_full, &if party > 1 { t!("servers.room_for", party) } else { t!("servers.hide_full").into() });
            let pool: Vec<&Server> = all.iter().filter(|s| shown(v, s)).collect();
            let names = |of: fn(&Server) -> &str, now: &str| {
                let mut n: Vec<String> = pool.iter().map(|s| of(s).to_string()).filter(|n| !n.is_empty()).chain((!now.is_empty()).then(|| now.to_string())).collect();
                n.sort();
                n.dedup();
                n
            };
            let list = |all: &str, names: Vec<String>| std::iter::once((String::new(), all.to_string())).chain(names.into_iter().map(|n| (n.clone(), n))).collect::<Vec<_>>();
            let (modes, regions) = (names(|s| &s.mode, &v.mode), names(|s| &s.region, &v.region));
            // In a narrow list the mode matters more.
            let left = ui.available_width();
            if left > 140.0 {
                select(ui, t!("servers.game_mode"), (left - 12.0).min(158.0), &mut v.mode, &list(t!("servers.any_mode"), modes));
            }
            if ui.available_width() > 130.0 {
                select(ui, t!("servers.region"), 122.0, &mut v.region, &list(t!("servers.any_region"), regions));
            }
        });
        ui.add_space(4.0);

        let any_players = all.iter().any(|s| s.players > 0);
        let v = &self.servers_ui;
        let want = v.text.to_lowercase();
        let list: Vec<Server> = all
            .into_iter()
            .filter(|s| shown(v, s))
            .filter(|s| v.mode.is_empty() || s.mode == v.mode)
            .filter(|s| v.region.is_empty() || s.region == v.region)
            .filter(|s| want.split_whitespace().all(|w| [&s.name, &s.mode, &s.map, &s.region].iter().any(|t| t.to_lowercase().contains(w))))
            .collect();
        if list.is_empty() {
            let full = v.hide_full && any_players;
            let filtered = full || !v.text.is_empty() || !v.mode.is_empty() || !v.region.is_empty();
            if filtered {
                empty(ui, icon::SEARCH, t!("servers.no_server_matches"), t!("servers.try_fewer_filters"));
            } else {
                empty(ui, icon::USERS, t!("servers.nobodys_playing_right_now"), t!("servers.show_all_servers_and_be"));
            }
            ui.vertical_centered(|ui| {
                if filtered && btn(Kind::Plain, t!("servers.clear_filters")).clicked(ui) {
                    let v = &mut self.servers_ui;
                    (v.text, v.mode, v.region) = Default::default();
                    v.hide_full = false;
                } else if self.servers_ui.hide_empty && btn(Kind::Plain, t!("servers.show_all_servers")).clicked(ui) {
                    self.servers_ui.hide_empty = false;
                }
            });
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, list.len(), |ui, range| {
            for s in &list[range] {
                self.server_row(ui, s, true);
            }
        });
    }

    /// One server. Clicking it opens its details on the Servers page.
    pub(super) fn server_row(&mut self, ui: &mut egui::Ui, s: &Server, region: bool) {
        let picked = self.tab == Tab::Servers && self.servers_ui.picked.as_ref() == Some(&s.id);
        let (r, resp) = row(ui, ROW, picked, &s.name, &s.id);
        if !ui.is_rect_visible(r) {
            return;
        }
        // How full it is.
        let box_w = 58.0;
        let left = r.left() + 16.0;
        let count = format!("{}/{}", s.players, s.max);
        ui.painter().text(pos2(left + box_w / 2.0, r.center().y - 6.0), Align2::CENTER_CENTER, count, display(16.0), if s.players > 0 { TEXT } else { MIST });
        let bar = Rect::from_center_size(pos2(left + box_w / 2.0, r.center().y + 11.0), vec2(46.0, 3.0));
        progress(ui, bar, Some(s.players as f32 / s.max.max(1) as f32), if s.full() { AMBER } else { STEEL });

        // In a narrow list the name matters more; a click on the row has the Join button too.
        let with_button = r.width() > 430.0;
        let button_w = if with_button { 112.0 } else { 0.0 };
        let right = r.right() - button_w - if with_button { 24.0 } else { 4.0 };
        let show_region = region && r.width() > 620.0;
        let text_right = if show_region { right - 100.0 } else { right };
        let x = left + box_w + 16.0;
        let mut name_x = x;
        if s.password {
            ui.painter().text(pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, icon::LOCK, icons(13.0), STAR);
            name_x += 19.0;
        }
        line_at(ui, pos2(name_x, r.center().y - 9.0), text_right - name_x - 10.0, &s.name, semibold(15.0), TEXT);
        line_at(ui, pos2(x, r.center().y + 11.0), text_right - x - 10.0, &s.playing(), body(13.5), MIST);
        if show_region {
            line_at(ui, pos2(right - 92.0, r.center().y), 88.0, &s.region, body(13.5), MIST);
        }

        let plan = self.plans.get(&s.id).cloned().unwrap_or_default();
        let get = plan.picks().len();
        // Straight in when there's nothing to decide; otherwise the details say what will change.
        let simple = !s.password && !plan.changes() && (!self.game_up() || self.link.is_some());
        let here = self.here(s);
        let text = if here { t!("servers.youre_here").to_string() } else if s.full() { t!("servers.full").to_string() } else if s.password { t!("servers.password").into() } else if plan.unknown() > 0 || plan.checking() { t!("servers.details").into() } else if get > 0 { if get == 1 { t!("servers.1_mod").into() } else { t!("servers.mods", get) } } else if simple { t!("servers.join").into() } else { t!("servers.details").into() };
        let why = if simple { self.not_now(s, &plan) } else { String::new() };
        let mut open = resp.clicked();
        right_side(ui, &resp.on_hover_cursor(egui::CursorIcon::PointingHand), button_w + 14.0, |ui| {
            if !with_button {
                return;
            }
            let mut b = btn(if simple { Kind::Action } else { Kind::Plain }, &text).width(106.0).enabled(!here && !s.full() && (!simple || (why.is_empty() && !self.busy()))).tip(&why);
            if get > 0 && !here && !s.full() && !s.password {
                b = b.icon(icon::DOWNLOAD);
            }
            if b.clicked(ui) {
                if simple {
                    self.join(s.clone(), String::new());
                } else {
                    open = true;
                }
            }
        });
        if open {
            self.servers_ui.pick(&s.id);
            self.servers_ui.hide_empty &= s.players > 0;
            self.tab = Tab::Servers;
        }
    }

    /// You're on this server right now.
    fn here(&self, s: &Server) -> bool {
        self.state.as_ref().is_some_and(|now| now.on(s))
    }

    /// The game is running and has everything this server needs, or a PartyUp that can get it, so it
    /// goes straight there.
    fn live(&self, plan: &Plan) -> bool {
        self.game_up() && self.link.as_ref().is_some_and(|l| l.syncs || !plan.changes())
    }

    /// Why this server can't be joined at the moment. Empty if it can.
    fn not_now(&self, s: &Server, plan: &Plan) -> String {
        if self.here(s) {
            return t!("servers.youre_on_this_server").into();
        }
        if s.full() {
            return t!("servers.this_server_is_full").into();
        }
        if !self.ready() {
            return t!("common.install_whats_missing_on_home").into();
        }
        if plan.unknown() > 0 {
            return t!("servers.a_mod_it_needs_isnt").into();
        }
        if plan.checking() {
            return t!("servers.looking_up_its_mods_on").into();
        }
        match self.state.as_ref().filter(|_| self.live(plan)) {
            Some(now) if now.step == Step::Asking => t!("servers.titanfall_2_is_asking_whether").into(),
            Some(now) if now.step == Step::Joining => t!("servers.titanfall_2_is_joining", joining = now.joining),
            Some(now) if now.follower() => t!("servers.your_party_leader_picks_the").into(),
            Some(now) if now.not_ready == 1 => t!("servers.1_in_your_party_still").into(),
            Some(now) if now.not_ready > 0 => t!("servers.in_your_party_still_have", not_ready = now.not_ready),
            _ => String::new(),
        }
    }

    fn join(&mut self, server: Server, password: String) {
        // An earlier one that failed is old news.
        self.toasts.retain(|t| t.good);
        let plan = self.plans.get(&server.id).cloned().unwrap_or_default();
        match self.link.clone().filter(|_| self.live(&plan)) {
            Some(link) => self.start(Action::JoinNow { server, password, link, sync: plan.changes() }),
            None => {
                let catalog = self.catalog.clone();
                self.start(Action::Join { server, password, catalog });
            }
        }
    }

    fn server_details(&mut self, ui: &mut egui::Ui, s: &Server) {
        ui.set_min_height(ui.available_height());
        let plan = self.plans.get(&s.id).cloned().unwrap_or_default();
        let picks = plan.picks();
        let mut close = false;
        egui::Panel::bottom("server_join").resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 12, bottom: 0 })).show(ui, |ui| {
            let mut enter = false;
            if s.password {
                ui.label(strong(t!("servers.password")));
                let r = ui.add(egui::TextEdit::singleline(&mut self.servers_ui.password).password(true).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8)));
                enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            let text = if picks.is_empty() { t!("servers.join").to_string() } else { t!("servers.sync_and_join").into() };
            let (live, up) = (self.live(&plan), self.game_up());
            let mut blocked = self.not_now(s, &plan);
            if blocked.is_empty() && s.password && self.servers_ui.password.is_empty() {
                blocked = t!("servers.type_the_servers_password_to").into();
            }
            let party = self.state.as_ref().filter(|_| live).map(|now| now.party).unwrap_or(1);
            let open = s.max.saturating_sub(s.players);
            if !blocked.is_empty() {
                ui.label(small(&blocked));
            } else if up && !live {
                ui.label(small(if plan.changes() { t!("servers.titanfall_2_has_to_restart") } else { t!("servers.titanfall_2_has_to_restart_to_join_from_here") }));
            } else if party > open {
                ui.label(small(if open == 1 { t!("servers.your_party_of_wont_all", party) } else { t!("servers.your_party_of_wont_all_fit_slots_are_open", party, open) }));
            } else if !picks.is_empty() {
                ui.label(small(t!("servers.gets_from_thunderstore_then_joins", picks = mods(picks.len()))));
            }
            let ok = blocked.is_empty() && !self.busy();
            if btn(Kind::Primary, &text).icon(if picks.is_empty() { icon::PLAY } else { icon::DOWNLOAD }).size(48.0, 17.0).width(ui.available_width()).enabled(ok).tip(if live && plan.changes() { t!("servers.titanfall_2_gets_the_mods") } else if live { t!("servers.titanfall_2_goes_straight_there") } else { t!("servers.starts_titanfall_2_and_joins") }).clicked(ui) || (enter && ok) {
                let password = self.servers_ui.password.clone();
                self.join(s.clone(), password);
            }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.allocate_ui(vec2(ui.available_width() - 38.0, 0.0), |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(&s.name).font(display(18.0))).wrap())
                });
                close = icon_btn(icon::X, t!("common.close")).size(28.0, 12.0).width(28.0).clicked(ui);
            });
            ui.label(s.playing());
            ui.label(weak(t!("servers.of_players", players = s.players, max = s.max, region = if s.region.is_empty() { String::new() } else { format!(", {}", s.region) })));
            if !s.description.is_empty() {
                ui.add_space(4.0);
                ui.label(weak(&s.description));
            }
            ui.add_space(8.0);
            if plan.mods.is_empty() {
                status(ui, icon::OK, t!("servers.no_extra_mods_needed"), GOOD);
            } else {
                ui.label(heading(t!("servers.mods_it_needs")));
                for (name, version, have) in &plan.mods {
                    let (i, c, how) = match have {
                        Some(Have::Ready) => (icon::OK, GOOD, t!("common.installed").to_string()),
                        Some(Have::SwitchOn) => (icon::OK, STEEL, t!("servers.installed_will_be_switched_on").into()),
                        Some(Have::Get(p)) => (icon::DOWNLOAD, STEEL, if p.size > 0 { t!("servers.on_thunderstore", size = size_text(p.size)) } else { t!("servers.on_thunderstore_2").into() }),
                        Some(Have::Unknown) => (icon::FAIL, BAD, t!("servers.not_found_on_thunderstore").into()),
                        None => (icon::CLOCK, MIST, t!("servers.looking_it_up").into()),
                    };
                    ui.horizontal_top(|ui| {
                        glyph(ui, i, 15.0, c);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(egui::Label::new(strong(format!("{name} {version}"))).wrap());
                            ui.label(small(how));
                        });
                    });
                }
                if plan.unknown() > 0 {
                    ui.label(small(t!("servers.ask_the_servers_owner_where")));
                }
            }
            if !plan.switch_off.is_empty() {
                ui.add_space(6.0);
                ui.label(heading(t!("servers.switched_off_to_join")));
                ui.label(plan.switch_off.join(", "));
                ui.label(small(t!("servers.this_server_doesnt_run_them")));
            }
            if plan.changes() {
                ui.add_space(4.0);
                ui.label(small(t!("servers.your_own_mod_choices_come")));
            }
        });
        if close {
            self.servers_ui.close();
        }
    }
}

pub(super) const ROW: f32 = 60.0;
