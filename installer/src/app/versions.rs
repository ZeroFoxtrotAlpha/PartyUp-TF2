//! Versions: the PartyUp channel you follow, and every release of PartyUp, Northstar with
//! what's new.

use super::*;

#[derive(Default, Clone, Copy, PartialEq)]
enum Of {
    #[default]
    PartyUp,
    Northstar,
}

#[derive(Default)]
pub struct View {
    of: Of,
    /// The release whose notes are open (empty: the newest on your channel).
    picked: String,
    /// The same for Northstar (empty: the newest).
    picked_northstar: String,
}

/// What a button for one version does, next to the one you have.
fn button_for(order: Option<std::cmp::Ordering>, newest: bool) -> (Kind, &'static str) {
    let kind = if newest { Kind::Primary } else { Kind::Plain };
    match order {
        Some(std::cmp::Ordering::Equal) => (Kind::Quiet, t!("common.reinstall")),
        Some(std::cmp::Ordering::Less) => (Kind::Plain, t!("common.downgrade")),
        Some(std::cmp::Ordering::Greater) => (kind, t!("common.update")),
        None => (kind, t!("common.install")),
    }
}

/// The notes of a release, beside the list.
pub fn notes_beside(ui: &mut egui::Ui, title: &str, about: &str, text: &str) {
    let width = (ui.available_width() * 0.46).clamp(300.0, 480.0);
    egui::Panel::right("release_notes").exact_size(width).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(PANEL).outer_margin(Margin { left: 18, right: 0, top: 0, bottom: 18 }).inner_margin(Margin::same(18))).show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.label(RichText::new(title).font(display(19.0)));
        ui.label(weak(about));
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt(title).auto_shrink([false, false]).show(ui, |ui| notes(ui, text));
    });
}

impl App {
    pub(super) fn versions_page(&mut self, ui: &mut egui::Ui) {
        let mut refresh = false;
        page_title(ui, t!("common.versions"), "", |ui| {
            if self.checking_releases || self.checking_northstar {
                ui.add_sized(vec2(32.0, 32.0), egui::Spinner::new().size(16.0).color(STEEL));
            } else {
                refresh = icon_btn(icon::REFRESH, t!("common.refresh")).clicked(ui);
            }
        });
        if refresh {
            self.check_online();
            self.check_northstar();
        }
        choices(ui, &mut self.versions_ui.of, &[(Of::PartyUp, "PartyUp".into()), (Of::Northstar, "Northstar".into())]);
        ui.add_space(4.0);
        match self.versions_ui.of {
            Of::PartyUp => {}
            Of::Northstar => return self.northstar_versions(ui),
        }
        let list: Vec<Release> = match &self.releases {
            Some(Ok(l)) => l.iter().filter(|r| !r.is_manager).cloned().collect(),
            Some(Err(e)) => {
                let e = e.clone();
                empty(ui, icon::LAYERS, t!("versions.the_release_list_didnt_load"), &e);
                ui.vertical_centered(|ui| {
                    if btn(Kind::Plain, t!("common.try_again")).icon(icon::REFRESH).enabled(!self.checking_releases).clicked(ui) {
                        self.check_online();
                    }
                });
                return;
            }
            None => return empty(ui, icon::LAYERS, t!("versions.loading_releases"), t!("versions.asking_github_whats_out")),
        };
        let channels = Channels::from(&list);

        ui.horizontal(|ui| {
            ui.label(strong(t!("versions.partyup_channel")));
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
            "stable" => t!("versions.the_recommended_version"),
            "beta" => t!("versions.fixes_and_features_that_should"),
            "alpha" => t!("versions.newer_features_lightly_tested"),
            "labs" => t!("versions.experiments_and_invited_playtests_may"),
            _ => t!("versions.a_pre_release_channel"),
        };
        ui.label(weak(match &newest {
            Some(r) => t!("versions.home_updates_partyup_to_the", about, r = r.label),
            None => t!("versions.home_updates_partyup_to_the_newest_build_here", about),
        }));
        if let (Some(b), Some(Standing::Unreleased)) = (&self.build, self.standing()) {
            ui.label(RichText::new(t!("versions.you_have_which_isnt_released", b)).color(TEST));
        }
        ui.add_space(8.0);

        let shown = list.iter().find(|r| r.label == self.versions_ui.picked).or_else(|| newest.as_ref().and_then(|n| list.iter().find(|r| r.label == n.label))).cloned();
        if let Some(r) = &shown {
            let about = if r.date.is_empty() { channel_title(&r.channel()) } else { t!("versions.released", channel = channel_title(&r.channel()), date = r.date) };
            notes_beside(ui, &t!("common.partyup_3", r = r.label), &about, &r.notes);
        }

        let have = self.build.clone();
        let can = !self.busy() && self.game.is_some();
        let mut act = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("releases").auto_shrink([false, false]).show(ui, |ui| {
            for r in &list {
                let picked = shown.as_ref().map(|s| s.label == r.label).unwrap_or(false);
                let (rect, resp) = row(ui, 54.0, picked, &r.label, &r.label);
                let x = rect.left() + 18.0;
                line_at(ui, pos2(x, rect.center().y - 9.0), rect.width() - 160.0, &r.label, semibold(15.0), TEXT);
                line_at(ui, pos2(x, rect.center().y + 10.0), rect.width() - 160.0, &channel_title(&r.channel()), body(13.0), MIST);
                let order = have.as_ref().map(|h| version_cmp(&r.label, h));
                let is_newest = newest.as_ref().map(|n| n.label == r.label).unwrap_or(false);
                right_side(ui, &resp, 140.0, |ui| {
                    let (kind, text) = button_for(order, is_newest);
                    if btn(kind, text).enabled(can).clicked(ui) {
                        act = Some(Action::InstallRelease(r.clone()));
                    }
                    if order == Some(std::cmp::Ordering::Equal) {
                        glyph(ui, icon::CHECK, 16.0, GOOD).on_hover_text(t!("common.installed"));
                    }
                });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.versions_ui.picked = r.label.clone();
                }
            }
            ui.add_space(8.0);
            ui.label(small(t!("versions.everyone_in_a_party_should")));
            if btn(Kind::Quiet, t!("versions.older_releases_on_github")).icon(icon::LINK).flush().clicked(ui) {
                sys::open_url(RELEASES_PAGE);
            }
            ui.add_space(18.0);
        });
        if let Some(a) = act {
            self.start(a);
        }
    }

    fn northstar_versions(&mut self, ui: &mut egui::Ui) {
        let list = match &self.northstars {
            Some(Ok(l)) => l.clone(),
            Some(Err(e)) => {
                let e = e.clone();
                empty(ui, icon::LAYERS, t!("versions.the_release_list_didnt_load"), &e);
                ui.vertical_centered(|ui| {
                    if btn(Kind::Plain, t!("common.try_again")).icon(icon::REFRESH).enabled(!self.checking_northstar).clicked(ui) {
                        self.check_northstar();
                    }
                });
                return;
            }
            None => return empty(ui, icon::LAYERS, t!("versions.loading_releases"), t!("versions.asking_github_whats_out")),
        };
        let newest = self.newest_northstar().map(|n| n.version.clone()).unwrap_or_default();
        ui.label(weak(t!("versions.your_mods_partyup_and_launch")));
        ui.add_space(8.0);
        let open = if self.versions_ui.picked_northstar.is_empty() { &newest } else { &self.versions_ui.picked_northstar };
        let open = list.iter().find(|n| n.version == *open).unwrap_or(&list[0]).clone();
        let kind = |n: &NorthstarRelease| if n.test { t!("versions.test_version") } else if n.version == newest { t!("common.newest") } else { t!("versions.release") };
        notes_beside(ui, &t!("common.northstar", version = open.version), &if open.date.is_empty() { kind(&open).to_string() } else { t!("versions.released_2", open = kind(&open), date = open.date) }, &open.notes);

        let have = self.northstar.clone();
        let can = !self.busy() && self.game.is_some();
        let mut get = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("northstars").auto_shrink([false, false]).show(ui, |ui| {
            for n in &list {
                let (rect, resp) = row(ui, 54.0, n.version == open.version, &n.version, &n.version);
                let x = rect.left() + 18.0;
                line_at(ui, pos2(x, rect.center().y - 9.0), rect.width() - 160.0, &n.version, semibold(15.0), TEXT);
                line_at(ui, pos2(x, rect.center().y + 10.0), rect.width() - 160.0, kind(n), body(13.0), MIST);
                let order = have.as_ref().map(|h| version_cmp(&n.version, h));
                right_side(ui, &resp, 140.0, |ui| {
                    let (kind, text) = button_for(order, n.version == newest);
                    if btn(kind, text).enabled(can).clicked(ui) {
                        get = Some(n.clone());
                    }
                    if order == Some(std::cmp::Ordering::Equal) {
                        glyph(ui, icon::CHECK, 16.0, GOOD).on_hover_text(t!("common.installed"));
                    }
                });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.versions_ui.picked_northstar = n.version.clone();
                }
            }
            ui.add_space(8.0);
            if btn(Kind::Quiet, t!("versions.older_releases_on_github")).icon(icon::LINK).flush().clicked(ui) {
                sys::open_url(NORTHSTAR_RELEASES_PAGE);
            }
            ui.add_space(18.0);
        });
        if let Some(n) = get {
            self.get_northstar(n);
        }
    }

    /// Installs a Northstar version, after a warning if PartyUp may not work with it.
    pub(super) fn get_northstar(&mut self, new: NorthstarRelease) {
        // The newest at this moment isn't offered again until there's a newer one still.
        let over = self.newest_northstar().filter(|n| n.version != new.version).map(|n| n.version.clone()).unwrap_or_default();
        let version = new.version.clone();
        let action = Action::InstallNorthstar { new, over };
        if self.installed.is_some() && version_cmp(&version, PARTYUP_FROM).is_lt() {
            self.modal = Some(Modal::Ask {
                title: t!("versions.install_northstar", version),
                text: t!("versions.partyup_was_never_tried_with", partyup_from = PARTYUP_FROM),
                answers: vec![(Kind::Primary, t!("versions.install_anyway").into(), Answer::Do(action)), (Kind::Plain, t!("common.cancel").into(), Answer::No)],
            });
        } else {
            self.start(action);
        }
    }

    pub(super) fn show_northstar_versions(&mut self) {
        (self.versions_ui.of, self.tab) = (Of::Northstar, Tab::Versions);
    }

}
