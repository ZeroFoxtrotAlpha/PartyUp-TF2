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
            Some(l) => format!("{} on {}, {} online in all.", count(l.iter().map(|s| s.players as usize).sum(), "pilot"), count(l.iter().filter(|s| s.players > 0).count(), "server"), l.len()),
            None => String::new(),
        };
        page_title(ui, "Servers", &about, |ui| {
            if self.checking_servers {
                ui.add_sized(vec2(32.0, 32.0), egui::Spinner::new().size(16.0).color(STEEL));
            } else {
                refresh = icon_btn(icon::REFRESH, "Refresh").clicked(ui);
            }
        });
        if refresh {
            self.check_servers();
        }
        let Some(all) = self.servers.clone() else {
            return match self.servers_error.clone() {
                Some(e) => {
                    empty(ui, icon::SERVER, "The Server List Didn't Load", &e);
                    ui.vertical_centered(|ui| {
                        if btn(Kind::Plain, "Try Again").icon(icon::REFRESH).enabled(!self.checking_servers).clicked(ui) {
                            self.check_servers();
                        }
                    });
                }
                None => empty(ui, icon::SERVER, "Loading Servers", "Asking Northstar who's online."),
            };
        };

        let picked = self.servers_ui.picked.as_ref().and_then(|id| all.iter().find(|s| &s.id == id)).cloned();
        if let Some(s) = picked {
            egui::Panel::right("server_details").exact_size(322.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(PANEL).outer_margin(Margin { left: 18, right: 0, top: 0, bottom: 18 }).inner_margin(Margin::same(18))).show(ui, |ui| self.server_details(ui, &s));
        }

        let party = self.state.as_ref().map(|now| now.party).unwrap_or(1).max(1);
        // The one you're on, or are looking at, is never hidden.
        let on = self.state.as_ref().filter(|now| now.in_match()).map(|now| now.server.clone()).unwrap_or_default();
        let shown = |v: &View, s: &Server| (!v.hide_empty || s.players > 0) && (!v.hide_full || s.max.saturating_sub(s.players) >= party || s.name == on || v.picked.as_ref() == Some(&s.id));
        ui.horizontal(|ui| {
            let v = &mut self.servers_ui;
            let width = (ui.available_width() - 216.0).clamp(120.0, 210.0);
            search(ui, &mut v.text, "Search servers", width);
            toggle(ui, &mut v.hide_empty, "Hide Empty");
            toggle(ui, &mut v.hide_full, &if party > 1 { format!("Room for {party}") } else { "Hide Full".into() });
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
                select(ui, "mode", (left - 12.0).min(158.0), &mut v.mode, &list("Any Mode", modes));
            }
            if ui.available_width() > 130.0 {
                select(ui, "region", 122.0, &mut v.region, &list("Any Region", regions));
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
                empty(ui, icon::SEARCH, "No Server Matches", "Try fewer filters.");
            } else {
                empty(ui, icon::USERS, "Nobody's Playing Right Now", "Show all servers and be the first, or host a private match for your party.");
            }
            ui.vertical_centered(|ui| {
                if filtered && btn(Kind::Plain, "Clear Filters").clicked(ui) {
                    let v = &mut self.servers_ui;
                    (v.text, v.mode, v.region) = Default::default();
                    v.hide_full = false;
                } else if self.servers_ui.hide_empty && btn(Kind::Plain, "Show All Servers").clicked(ui) {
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
        let (r, resp) = row(ui, ROW, picked, &s.name);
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
        let text = if here { "You're Here".to_string() } else if s.full() { "Full".to_string() } else if s.password { "Password".into() } else if plan.unknown() > 0 || plan.checking() { "Details".into() } else if get > 0 { super::count(get, "Mod") } else if simple { "Join".into() } else { "Details".into() };
        let why = if simple { self.not_now(s, &plan) } else { String::new() };
        let mut open = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        right_side(ui, r, button_w + 14.0, |ui| {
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
        self.state.as_ref().is_some_and(|now| now.in_match() && now.server == s.name)
    }

    /// The game is running and has everything this server needs, or a PartyUp that can get it, so it
    /// goes straight there.
    fn live(&self, plan: &Plan) -> bool {
        self.game_up() && self.link.as_ref().is_some_and(|l| l.syncs || !plan.changes())
    }

    /// Why this server can't be joined at the moment. Empty if it can.
    fn not_now(&self, s: &Server, plan: &Plan) -> String {
        if self.here(s) {
            return "You're on this server.".into();
        }
        if s.full() {
            return "This server is full.".into();
        }
        if !self.ready() {
            return "Install what's missing on Home first.".into();
        }
        if plan.unknown() > 0 {
            return "A mod it needs isn't on Thunderstore.".into();
        }
        if plan.checking() {
            return "Looking up its mods on Thunderstore.".into();
        }
        match self.state.as_ref().filter(|_| self.live(plan)) {
            Some(now) if now.step == Step::Asking => "Titanfall 2 is asking whether to leave your match.".into(),
            Some(now) if now.step == Step::Joining => format!("Titanfall 2 is joining {}.", now.joining),
            Some(now) if now.follower() => "Your party leader picks the server, and you follow them in.".into(),
            Some(now) if now.not_ready > 0 => format!("{} in your party still {} to ready up.", now.not_ready, if now.not_ready == 1 { "has" } else { "have" }),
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
                ui.label(strong("Password"));
                let r = ui.add(egui::TextEdit::singleline(&mut self.servers_ui.password).password(true).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8)));
                enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            let text = if picks.is_empty() { "Join".to_string() } else { "Sync and Join".into() };
            let (live, up) = (self.live(&plan), self.game_up());
            let mut blocked = self.not_now(s, &plan);
            if blocked.is_empty() && s.password && self.servers_ui.password.is_empty() {
                blocked = "Type the server's password to join.".into();
            }
            let party = self.state.as_ref().filter(|_| live).map(|now| now.party).unwrap_or(1);
            let open = s.max.saturating_sub(s.players);
            if !blocked.is_empty() {
                ui.label(small(&blocked));
            } else if up && !live {
                ui.label(small(if plan.changes() { "Titanfall 2 has to restart for this server's mods. With PartyUp 1.7 or newer it gets them while it runs." } else { "Titanfall 2 has to restart to join from here. With PartyUp 1.7 or newer it joins right away." }));
            } else if party > open {
                ui.label(small(format!("Your party of {party} won't all fit: {} open.", if open == 1 { "1 slot is".into() } else { format!("{open} slots are") })));
            } else if !picks.is_empty() {
                ui.label(small(format!("Gets {} from Thunderstore, then joins.", super::count(picks.len(), "mod"))));
            }
            let ok = blocked.is_empty() && !self.busy();
            if btn(Kind::Primary, &text).icon(if picks.is_empty() { icon::PLAY } else { icon::DOWNLOAD }).size(48.0, 17.0).width(ui.available_width()).enabled(ok).tip(if live && plan.changes() { "Titanfall 2 gets the mods ready without restarting, then goes there. Your party follows." } else if live { "Titanfall 2 goes straight there, and your party follows." } else { "Starts Titanfall 2 and joins this server by itself." }).clicked(ui) || (enter && ok) {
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
                close = icon_btn(icon::X, "Close").size(28.0, 12.0).width(28.0).clicked(ui);
            });
            ui.label(s.playing());
            ui.label(weak(format!("{} of {} players{}", s.players, s.max, if s.region.is_empty() { String::new() } else { format!(", {}", s.region) })));
            if !s.description.is_empty() {
                ui.add_space(4.0);
                ui.label(weak(&s.description));
            }
            ui.add_space(8.0);
            if plan.mods.is_empty() {
                status(ui, icon::OK, "No extra mods needed", GOOD);
            } else {
                ui.label(heading("Mods It Needs"));
                for (name, version, have) in &plan.mods {
                    let (i, c, how) = match have {
                        Some(Have::Ready) => (icon::OK, GOOD, "Installed".to_string()),
                        Some(Have::SwitchOn) => (icon::OK, STEEL, "Installed, will be switched on".into()),
                        Some(Have::Get(p)) => (icon::DOWNLOAD, STEEL, if p.size > 0 { format!("On Thunderstore, {}", size_text(p.size)) } else { "On Thunderstore".into() }),
                        Some(Have::Unknown) => (icon::FAIL, BAD, "Not found on Thunderstore".into()),
                        None => (icon::CLOCK, MIST, "Looking it up".into()),
                    };
                    ui.horizontal_top(|ui| {
                        ui.label(glyph(i, 15.0, c));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(egui::Label::new(strong(format!("{name} {version}"))).wrap());
                            ui.label(small(how));
                        });
                    });
                }
                if plan.unknown() > 0 {
                    ui.label(small("Ask the server's owner where to get the missing one, or check their Discord if the description has it."));
                }
            }
            if !plan.switch_off.is_empty() {
                ui.add_space(6.0);
                ui.label(heading("Switched Off to Join"));
                ui.label(plan.switch_off.join(", "));
                ui.label(small("This server doesn't run them, and everyone needs the same ones."));
            }
            if plan.changes() {
                ui.add_space(4.0);
                ui.label(small("Your own mod choices come back the next time you press Play."));
            }
        });
        if close {
            self.servers_ui.close();
        }
    }
}

pub(super) const ROW: f32 = 60.0;
