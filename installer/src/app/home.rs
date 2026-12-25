//! Home: whether you're ready to play and what to do if not, who's online, and the checklist of
//! everything PartyUp needs.

use super::*;

const ROW_HEIGHT: f32 = super::servers::ROW;

impl App {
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
        let missing = self.northstar.is_none() || self.installed.is_none();
        let offline = matches!(self.releases, Some(Err(_))) || matches!(self.ns_latest, Some(Err(_)));
        let starting = matches!(&self.job, Some(j) if j.name == Action::Play.describe() || j.name.starts_with("Joining"));

        let (title, text) = if let (Some(j), false) = (&self.job, starting) {
            (headline(&j.name), if j.step.is_empty() { "One moment.".into() } else { j.step.clone() })
        } else if self.game_up() {
            self.in_game()
        } else if starting {
            ("Stand By for Titanfall".into(), self.job.as_ref().map(|j| if j.step.is_empty() { "Getting everything ready.".into() } else { j.step.clone() }).unwrap_or_default())
        } else if self.game.is_none() {
            ("Titanfall 2 Isn't Here Yet".into(), "Install it in Steam, or choose its folder if it's already on this PC.".into())
        } else if !self.steam.0 {
            ("Steam Isn't Installed".into(), "Install Steam and sign in, then come back. If it's in an unusual place, point to it under Tools.".into())
        } else if !self.ea.0 {
            ("The EA App Isn't Installed".into(), "Titanfall 2 starts through it, even the Steam copy. Install it and sign in, then come back.".into())
        } else if missing && n.any() {
            let what = [(self.northstar.is_none(), "Northstar"), (self.installed.is_none(), "PartyUp")].iter().filter(|w| w.0).map(|w| w.1).collect::<Vec<_>>().join(" and ");
            ("One Click to Go".into(), format!("{what} still need{} to be installed.", if what.contains(" and ") { "" } else { "s" }))
        } else if missing && offline {
            ("Can't Reach GitHub".into(), "Nothing can be downloaded right now. Check your connection, or use Tools > Install from a Zip File.".into())
        } else if missing && checking {
            ("Checking What's New".into(), "One moment.".into())
        } else if missing {
            ("PartyUp Isn't Installed".into(), format!("There's no {} build online right now. Pick another channel on Versions.", self.channel))
        } else if let Some(b) = &self.broken {
            let ours = b.name == MOD_NAME;
            let way = if !ours { "Switch it off below" } else if self.back().is_some() { "Go back to the version you had below" } else { "Pick another version on Versions" };
            let title = if b.menus { "The Game's Menus Didn't Load" } else { "Your Last Match Didn't Load" };
            let it = if b.menus { "them" } else { "it" };
            (title.into(), format!("{} stopped {it}. {way}, then play.", if ours { "PartyUp" } else { &b.name }))
        } else if n.any() {
            let mut parts = Vec::new();
            if let Some(x) = &n.northstar {
                parts.push(format!("Northstar {}", x.version));
            }
            if let Some(x) = &n.partyup {
                parts.push(format!("PartyUp {}", x.label));
            }
            if let Some(x) = &n.manager {
                parts.push(format!("PartyUp Manager {}", x.manager_version));
            }
            let list = match parts.len() {
                1 => parts.remove(0),
                2 => parts.join(" and "),
                _ => format!("{}, {} and {}", parts[0], parts[1], parts[2]),
            };
            (if list.contains(" and ") { "Updates Are Ready".into() } else { "An Update Is Ready".into() }, format!("{list} can be installed. You can also play first."))
        } else {
            ("Ready to Play".into(), self.online_line())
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
            if self.game.is_none() {
                if btn(Kind::Primary, "Install in Steam").icon(icon::DOWNLOAD).size(46.0, 17.0).enabled(self.steam.0).tip("Opens Titanfall 2's install page in Steam.").clicked(ui) {
                    sys::open_url(TF2_STEAM_INSTALL);
                }
                if btn(Kind::Plain, "Choose Its Folder").icon(icon::FOLDER).size(46.0, 17.0).clicked(ui) {
                    self.pick_folder();
                }
            } else if !self.game_up() && n.any() && self.steam.0 && self.ea.0 {
                // One amber button at a time: this one until Play works.
                let kind = if self.ready() { Kind::Action } else { Kind::Primary };
                let text = if missing { "Install Everything" } else { "Update Everything" };
                let tip = if n.manager.is_some() { "The manager updates last and restarts by itself." } else { "" };
                if btn(kind, text).icon(icon::DOWNLOAD).size(46.0, 17.0).tip(tip).clicked(ui) {
                    self.start(Action::InstallEverything { northstar: n.northstar, partyup: n.partyup, manager: n.manager });
                }
            } else if offline && missing && btn(Kind::Plain, "Try Again").icon(icon::REFRESH).size(46.0, 17.0).clicked(ui) {
                self.check_everything();
            }
        });
    }

    /// The headline while Titanfall 2 is running: what PartyUp says is going on in there.
    fn in_game(&self) -> (String, String) {
        let Some(now) = &self.state else {
            return ("You're in Game".into(), self.online_line());
        };
        let with = now.company().map(|c| format!(" with {c}")).unwrap_or_default();
        match (now.step, now.at) {
            (Step::Asking, _) => ("Leave Your Match?".into(), format!("Titanfall 2 is asking before it joins {}.", now.joining)),
            (Step::Joining, _) => ("On Your Way".into(), format!("Joining {}.", now.joining)),
            (_, Where::Match | Where::Private) if now.own && !now.hosting && !with.is_empty() => (
                "You're in a Private Match".into(),
                "Your party isn't in it. Host Private Match on the Party page opens it to them.".into(),
            ),
            (_, Where::Match) if now.private_match() => ("You're in a Private Match".into(), format!("Playing {}{with}.", if now.own { "your own match" } else { "your party leader's match" })),
            (_, Where::Match) => ("You're in a Match".into(), format!("Playing on {}{with}.", now.server)),
            (_, Where::Private) if now.private_match() => ("You're in a Private Lobby".into(), if with.is_empty() { "It's just you so far.".into() } else { format!("Getting a match ready{with}.") }),
            (_, Where::Private) => ("You're in a Private Lobby".into(), format!("On {}{with}.", now.server)),
            (_, Where::Lobby) if !with.is_empty() => ("You're in the Lobby".into(), format!("In a party{with}. {}", self.party_line(now))),
            (_, Where::Lobby) => ("You're in the Lobby".into(), self.online_line()),
            _ => ("You're in Game".into(), self.online_line()),
        }
    }

    /// How ready the party is while there's somebody to wait for, or else who's online.
    fn party_line(&self, now: &crate::link::State) -> String {
        match (now.leader, now.not_ready) {
            (true, 0) => "Everyone is ready, so you can pick a server.".into(),
            (true, 1) => "1 of them still has to ready up.".into(),
            (true, n) => format!("{n} of them still have to ready up."),
            _ => self.online_line(),
        }
    }

    /// "16 pilots are on 7 servers right now. Thunder and Cole are in Titanfall 2."
    fn online_line(&self) -> String {
        let players = match (&self.servers, &self.servers_error) {
            (Some(list), _) => {
                let (n, on) = (list.iter().map(|s| s.players).sum::<u32>(), list.iter().filter(|s| s.players > 0).count());
                match n {
                    0 => format!("Nobody is on a Northstar server right now. {} are up and waiting.", count(list.len(), "server")),
                    1 => "1 pilot is on Northstar right now.".to_string(),
                    _ => format!("{n} pilots are on {} right now.", count(on, "server")),
                }
            }
            (None, Some(_)) => "Couldn't load the Northstar server list.".into(),
            _ => "Looking for servers.".into(),
        };
        match self.friends.as_deref() {
            None | Some([]) => players,
            Some([a]) => format!("{players} {a} is in Titanfall 2."),
            Some([a, b]) => format!("{players} {a} and {b} are in Titanfall 2."),
            Some([a, b, rest @ ..]) => format!("{players} {a}, {b} and {} are in Titanfall 2.", if rest.len() == 1 { "another friend".into() } else { format!("{} more friends", rest.len()) }),
        }
    }

    /// Problems worth fixing before playing.
    /// The version to go back to. That only helps if it's another build than the one that's in.
    fn back(&self) -> Option<String> {
        self.backup.clone().filter(|b| Some(b) != self.build.as_ref())
    }

    fn warnings(&mut self, ui: &mut egui::Ui) {
        let mut fix = None;
        let mut show = |ui: &mut egui::Ui, text: &str, button: &str, enabled: bool, action: u8| {
            egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(glyph(icon::WARN, 16.0, STAR));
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
            let what = if ours { format!("PartyUp {}", self.build.as_deref().unwrap_or_default()) } else { b.name.clone() };
            let text = format!("{} kept {} from loading.", what.trim(), if b.menus { "the game's menus" } else { "your last match" });
            match (ours, &back) {
                (true, Some(v)) => show(ui, &text, &format!("Go Back to {v}"), free, 3),
                (true, None) => show(ui, &text, "Show Versions", true, 4),
                _ => show(ui, &text, "Switch It Off", free, 5),
            }
        }
        if self.disabled {
            show(ui, "PartyUp is switched off in your mod list.", "Turn It On", free, 0);
        }
        if self.strays > 0 {
            show(ui, &format!("{} of PartyUp in the mods folder can load twice.", if self.strays == 1 { "An old copy".into() } else { format!("{} old copies", self.strays) }), "Remove", free, 1);
        }
        if !self.doubled.is_empty() {
            show(ui, &format!("{} installed twice, so Northstar turns every copy off.", if self.doubled.len() == 1 { format!("{} is", self.doubled[0]) } else { format!("{} mods are", self.doubled.len()) }), "Show Mods", true, 2);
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
                if let Some(e) = self.broken.as_ref().and_then(|b| health::culprit(b, &self.entries)).cloned() {
                    self.start(Action::SwitchMod(e, false));
                }
            }
            _ => {}
        }
    }

    fn busy_servers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.label(heading("Playing Now"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn(Kind::Quiet, "Browse Servers").size(28.0, 13.5).clicked(ui) {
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
                        ui.label(weak("Loading servers"));
                    });
                }
            });
        };
        let busy: Vec<Server> = list.into_iter().filter(|s| s.players > 0).take((((ui.available_height() - 56.0) / ROW_HEIGHT) as usize).clamp(4, 8)).collect();
        if busy.is_empty() {
            return panel(ui, |ui| {
                ui.label(weak("No Northstar server has players right now. Host a private match and bring your party."));
            });
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        for s in &busy {
            self.server_row(ui, s, false);
        }
    }

    /// Steam, the EA app, the game, Northstar, PartyUp and the manager: each with how it is.
    fn setup(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.label(heading("Your Setup"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.checking_releases || self.checking_northstar {
                    ui.label(weak("Checking"));
                    ui.add(egui::Spinner::new().size(14.0).color(STEEL));
                } else if btn(Kind::Quiet, "Check for Updates").icon(icon::REFRESH).size(28.0, 13.5).enabled(!self.busy()).tip("Checks everything here again: what's on this PC, and what's new online.").clicked(ui) {
                    self.check_everything();
                }
            });
        });
        let n = self.needs();
        enum Do {
            Steam,
            Ea,
            Folder,
        }
        let mut act = None;
        const FINE: (&str, Color32) = (icon::OK, GOOD);
        const MISSING: (&str, Color32) = (icon::FAIL, BAD);
        let there = |have: bool| if have { FINE } else { MISSING };
        egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(16, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut line = |ui: &mut egui::Ui, (i, c): (&str, Color32), name: &str, how: String, button: Option<(&str, Do)>| {
                ui.horizontal(|ui| {
                    ui.set_height(37.0);
                    ui.label(glyph(i, 16.0, c));
                    ui.label(strong(name));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((text, d)) = button {
                            if btn(Kind::Plain, text).size(26.0, 13.0).clicked(ui) {
                                act = Some(d);
                            }
                        }
                        ui.add(egui::Label::new(weak(how)).truncate());
                    });
                });
            };
            let client = |(have, up): (bool, bool)| if !have { "Not installed" } else if up { "Running" } else { "Closed" }.to_string();
            line(ui, there(self.steam.0), "Steam", client(self.steam), (self.steam.0 && !self.steam.1).then_some(("Start", Do::Steam)));
            line(ui, there(self.ea.0), "EA App", client(self.ea), (self.ea.0 && !self.ea.1).then_some(("Start", Do::Ea)));
            let game = if self.game_up() { "Running" } else if self.game.is_some() { "Installed" } else { "Not found" };
            line(ui, there(self.game.is_some()), "Titanfall 2", game.into(), self.game.is_none().then_some(("Choose", Do::Folder)));
            // `online` is what the check said: None while it's still running.
            let part = |have: &Option<String>, new: Option<String>, online: Option<bool>| match (have, new, online) {
                (None, _, _) => (MISSING, "Not installed".to_string()),
                (Some(h), Some(v), _) => ((icon::ARROW_UP, STAR), format!("{h}, {v} is out")),
                (Some(h), None, None) => ((icon::CLOCK, MIST), h.clone()),
                (Some(h), None, Some(true)) => (FINE, h.clone()),
                (Some(h), None, Some(false)) => (FINE, format!("{h}, couldn't check")),
            };
            let releases = self.releases.as_ref().map(|r| r.is_ok());
            let (state, how) = part(&self.northstar, n.northstar.as_ref().map(|x| x.version.clone()), self.ns_latest.as_ref().map(|r| r.is_ok()));
            line(ui, state, "Northstar", how, None);
            // A check mark is only for a released build of the channel you picked, or a stable one.
            let standing = self.standing().filter(|_| n.partyup.is_none() && releases.is_some());
            let odd = self.build.as_ref().and_then(|b| match standing? {
                Standing::Fine => None,
                Standing::OtherChannel => Some((format!("{b}, {} build", channel_of(b)), format!("This PartyUp build isn't from {}, the channel you picked.", channel_title(&self.channel)))),
                Standing::Unreleased => Some((format!("{b}, unreleased"), "This PartyUp build isn't released and may not work.".to_string())),
            });
            let (state, how) = match &odd {
                Some((how, _)) => ((icon::WARN, TEST), how.clone()),
                None => part(&self.build, n.partyup.as_ref().map(|x| x.label.clone()), releases),
            };
            line(ui, state, "PartyUp", how, None);
            let (state, how) = part(&Some(MANAGER_VERSION.to_string()), n.manager.as_ref().map(|x| x.manager_version.clone()), releases);
            line(ui, state, "Manager", how, None);
            if let Some((_, why)) = &odd {
                let newest = self.channels().and_then(|c| c.newest_on(&self.channel)).map(|r| format!(" To switch, install {} on Versions.", r.label)).unwrap_or_default();
                ui.add_space(4.0);
                ui.add(egui::Label::new(small(format!("{why}{newest}"))).wrap());
                ui.add_space(8.0);
            }
        });
        match act {
            Some(Do::Steam) => self.spawn_job("Starting Steam", true, |w| {
                w.launch(ensure_steam)?;
                done("Steam Is Running", "")
            }),
            Some(Do::Ea) => self.spawn_job("Starting the EA App", true, |w| {
                w.launch(ensure_ea)?;
                done("The EA App Is Running", "")
            }),
            Some(Do::Folder) => self.pick_folder(),
            None => {}
        }
    }
}

/// "Installing everything" as "Installing Everything".
fn headline(s: &str) -> String {
    s.split(' ').map(|w| if ["a", "and", "from", "in", "of", "on", "the", "to", "with"].contains(&w) { w.to_string() } else { channel_title(w) }).collect::<Vec<_>>().join(" ")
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
