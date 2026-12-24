//! Versions: the PartyUp channel you follow, and every release with what's new in it.

use super::*;

#[derive(Default)]
pub struct View {
    /// The release whose notes are open (empty: the newest on your channel).
    picked: String,
}

impl App {
    pub(super) fn versions_page(&mut self, ui: &mut egui::Ui) {
        let mut refresh = false;
        page_title(ui, "Versions", "", |ui| {
            if self.checking_releases {
                ui.add_sized(vec2(32.0, 32.0), egui::Spinner::new().size(16.0).color(STEEL));
            } else {
                refresh = icon_btn(icon::REFRESH, "Refresh").clicked(ui);
            }
        });
        if refresh {
            self.check_online();
        }
        let list: Vec<Release> = match &self.releases {
            Some(Ok(l)) => l.iter().filter(|r| !r.is_manager).cloned().collect(),
            Some(Err(e)) => {
                let e = e.clone();
                empty(ui, icon::LAYERS, "The Release List Didn't Load", &e);
                ui.vertical_centered(|ui| {
                    if btn(Kind::Plain, "Try Again").icon(icon::REFRESH).enabled(!self.checking_releases).clicked(ui) {
                        self.check_online();
                    }
                });
                return;
            }
            None => return empty(ui, icon::LAYERS, "Loading Releases", "Asking GitHub what's out."),
        };
        let channels = Channels::from(&list);

        ui.horizontal(|ui| {
            ui.label(strong("PartyUp Channel"));
            let mut names = channels.names();
            if !names.contains(&self.channel) {
                names.push(self.channel.clone());
            }
            let options: Vec<(String, String)> = names.iter().map(|n| (n.clone(), channel_title(n))).collect();
            if choices(ui, &mut self.channel, &options) {
                save_channel_choice(&self.channel);
                self.versions_ui.picked.clear();
            }
        });
        let newest = channels.newest_on(&self.channel);
        let about = match self.channel.as_str() {
            "stable" => "The recommended version.",
            "beta" => "Fixes and features that should work, but may still have bugs.",
            "alpha" => "Newer features, lightly tested.",
            "labs" => "Experiments and invited playtests. May not work at all.",
            _ => "A pre-release channel.",
        };
        ui.label(weak(format!("{about} Home updates PartyUp to the newest build here{}.", newest.as_ref().map(|r| format!(", {} right now", r.label)).unwrap_or_default())));
        if let (Some(b), Some(Standing::Unreleased)) = (&self.build, self.standing()) {
            ui.label(RichText::new(format!("You have {b}, which isn't released. Installing any version below replaces it.")).color(TEST));
        }
        ui.add_space(8.0);

        let shown = list.iter().find(|r| r.label == self.versions_ui.picked).or_else(|| newest.as_ref().and_then(|n| list.iter().find(|r| r.label == n.label))).cloned();
        if let Some(r) = &shown {
            let width = (ui.available_width() * 0.46).clamp(300.0, 480.0);
            egui::Panel::right("release_notes").exact_size(width).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(PANEL).outer_margin(Margin { left: 18, right: 0, top: 0, bottom: 18 }).inner_margin(Margin::same(18))).show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                ui.label(RichText::new(format!("PartyUp {}", r.label)).font(display(19.0)));
                ui.label(weak(if r.date.is_empty() { channel_title(&r.channel()) } else { format!("{}, released {}", channel_title(&r.channel()), r.date) }));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().id_salt(&r.label).auto_shrink([false, false]).show(ui, |ui| {
                    notes(ui, &r.notes);
                });
            });
        }

        let have = self.build.clone();
        let can = !self.busy() && self.game.is_some();
        let mut act = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("releases").auto_shrink([false, false]).show(ui, |ui| {
            for r in &list {
                let picked = shown.as_ref().map(|s| s.label == r.label).unwrap_or(false);
                let (rect, resp) = row(ui, 54.0, picked, &r.label);
                let x = rect.left() + 18.0;
                line_at(ui, pos2(x, rect.center().y - 9.0), rect.width() - 160.0, &r.label, semibold(15.0), TEXT);
                line_at(ui, pos2(x, rect.center().y + 10.0), rect.width() - 160.0, &channel_title(&r.channel()), body(13.0), MIST);
                let order = have.as_ref().map(|h| version_cmp(&r.label, h));
                let is_newest = newest.as_ref().map(|n| n.label == r.label).unwrap_or(false);
                right_side(ui, rect, 140.0, |ui| {
                    let (kind, text) = match order {
                        Some(std::cmp::Ordering::Equal) => (Kind::Quiet, "Reinstall"),
                        Some(std::cmp::Ordering::Less) => (Kind::Plain, "Downgrade"),
                        Some(_) => (if is_newest { Kind::Primary } else { Kind::Plain }, "Update"),
                        None => (if is_newest { Kind::Primary } else { Kind::Plain }, "Install"),
                    };
                    if btn(kind, text).enabled(can).clicked(ui) {
                        act = Some(Action::InstallRelease(r.clone()));
                    }
                    if order == Some(std::cmp::Ordering::Equal) {
                        ui.label(glyph(icon::CHECK, 16.0, GOOD)).on_hover_text("Installed");
                    }
                });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.versions_ui.picked = r.label.clone();
                }
            }
            ui.add_space(8.0);
            ui.label(small("Everyone in a party should be on the same version. Your settings are kept when you switch."));
            if btn(Kind::Quiet, "Older Releases on GitHub").icon(icon::LINK).flush().clicked(ui) {
                sys::open_url(RELEASES_PAGE);
            }
            ui.add_space(18.0);
        });
        if let Some(a) = act {
            self.start(a);
        }
    }
}
