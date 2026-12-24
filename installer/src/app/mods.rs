//! Mods: what's installed (switch, update, remove) and Thunderstore's Northstar catalog (search,
//! install with everything a mod needs), for the game folder or a mod manager profile.

use super::*;
use crate::thunderstore::{Package, Query, Sort};

#[derive(PartialEq, Clone, Copy, Default)]
enum Side {
    #[default]
    Installed,
    Browse,
}

#[derive(Default)]
pub struct View {
    side: Side,
    find: String,
    show_core: bool,
    query: Query,
    hits: Vec<Arc<Package>>,
    hits_for: Option<Query>,
    /// The open details: a package ("Owner-Name"), or an installed folder.
    package: Option<String>,
    folder: Option<PathBuf>,
    /// The version picked in the details (empty: the newest).
    version: String,
}

impl View {
    /// The catalog changed: search again.
    pub fn stale(&mut self) {
        self.hits_for = None;
    }
    pub fn close(&mut self) {
        self.package = None;
        self.folder = None;
        self.version.clear();
    }
    pub fn show_installed(&mut self) {
        self.side = Side::Installed;
        self.close();
    }
    fn open_package(&mut self, key: String) {
        self.close();
        self.package = Some(key);
    }
}

const ROW: f32 = 62.0;

impl App {
    pub(super) fn mods_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Mods", "", |ui| {
            if self.places.len() > 1 {
                self.place_picker(ui, "mods_place", 240.0);
            }
        });
        if self.game.is_none() {
            return empty(ui, icon::PUZZLE, "Titanfall 2 Wasn't Found", "Choose its folder on Home, and your mods show up here.");
        }
        let updates = self.updates.clone();
        let mut side = self.mods_ui.side;
        ui.horizontal(|ui| {
            let mine = self.entries.iter().filter(|e| !e.is_core() && !e.is_join_helper()).count();
            if choices(ui, &mut side, &[(Side::Installed, format!("Installed ({mine})")), (Side::Browse, "Browse Thunderstore".into())]) {
                self.mods_ui.side = side;
                self.mods_ui.close();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if side == Side::Installed && !updates.is_empty() {
                    let text = if updates.len() == 1 { "Update 1 Mod".into() } else { format!("Update All {}", updates.len()) };
                    if btn(Kind::Primary, &text).icon(icon::ARROW_UP).enabled(!self.busy()).clicked(ui) {
                        self.start(Action::GetMods { title: format!("Updating {}", count(updates.len(), "mod")), picks: updates.iter().map(|u| u.1.clone()).collect() });
                    }
                }
                if side == Side::Browse {
                    if self.checking_catalog {
                        ui.add(egui::Spinner::new().size(16.0).color(STEEL));
                    } else if icon_btn(icon::REFRESH, "Refresh").clicked(ui) {
                        self.check_catalog(true);
                    }
                }
            });
        });
        ui.add_space(4.0);

        let details = egui::Frame::new().fill(PANEL).outer_margin(Margin { left: 18, right: 0, top: 0, bottom: 18 }).inner_margin(Margin::same(18));
        let folder = self.mods_ui.folder.as_ref().and_then(|f| self.entries.iter().find(|e| &e.dir == f)).cloned();
        let package = self.mods_ui.package.as_ref().and_then(|k| self.catalog.as_ref()?.get(k)).cloned();
        if folder.is_some() || package.is_some() {
            egui::Panel::right("mod_details").exact_size(322.0).resizable(false).show_separator_line(false).frame(details).show(ui, |ui| match (package, folder) {
                (Some(p), _) => self.package_details(ui, &p),
                (None, Some(e)) => self.folder_details(ui, &e),
                _ => {}
            });
        }
        match side {
            Side::Installed => self.installed_mods(ui, &updates),
            Side::Browse => self.browse(ui),
        }
    }

    // ------------------------------------------------------------ installed

    fn installed_mods(&mut self, ui: &mut egui::Ui, updates: &[(Entry, Pick)]) {
        let r2 = self.r2();
        ui.horizontal(|ui| {
            search(ui, &mut self.mods_ui.find, "Search your mods", 230.0);
            if btn(Kind::Quiet, "Open Folder").icon(icon::FOLDER).clicked(ui) {
                if let Some(r) = &r2 {
                    sys::open_folder(r);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let on = self.mods_ui.show_core;
                if ui.available_width() > 210.0 {
                    if switch(ui, on, true, "Show Northstar's Own Mods").clicked() {
                        self.mods_ui.show_core = !on;
                    }
                    ui.label(weak("Show Northstar's Own Mods"));
                }
            });
        });
        ui.add_space(4.0);
        if !self.doubled.is_empty() {
            egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(glyph(icon::WARN, 16.0, STAR));
                    ui.add(egui::Label::new(format!("{} on in more than one copy. Northstar turns every copy off, so keep one and switch off or remove the rest.", if self.doubled.len() == 1 { format!("{} is", self.doubled[0]) } else { format!("{} are", self.doubled.join(", ")) })).wrap());
                });
            });
        }
        let want = self.mods_ui.find.to_lowercase();
        let list: Vec<Entry> = self
            .entries
            .iter()
            .filter(|e| !e.is_join_helper() && (self.mods_ui.show_core || !e.is_core()))
            .filter(|e| want.split_whitespace().all(|w| e.title.to_lowercase().contains(w) || e.package.as_ref().map(|p| p.owner.to_lowercase().contains(w)).unwrap_or(false) || e.mods.iter().any(|m| m.info.name.to_lowercase().contains(w))))
            .cloned()
            .collect();
        if list.is_empty() {
            if want.is_empty() {
                empty(ui, icon::PACKAGE, "No Mods Yet", "Browse Thunderstore for maps, skins, titans and more. They install with everything they need.");
                ui.vertical_centered(|ui| {
                    if btn(Kind::Action, "Browse Thunderstore").clicked(ui) {
                        self.mods_ui.side = Side::Browse;
                    }
                });
            } else {
                empty(ui, icon::SEARCH, "No Mod Matches", "Nothing you have installed has that in its name.");
            }
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, list.len(), |ui, range| {
            for e in &list[range] {
                self.installed_row(ui, e, updates.iter().find(|u| u.0.dir == e.dir).map(|u| &u.1));
            }
        });
    }

    /// Not Northstar's own, not PartyUp (Tools uninstalls that), and nothing a mod manager put in
    /// its profile: it keeps its own list of those.
    fn can_remove(&self, e: &Entry) -> bool {
        let theirs = e.package.is_none() && self.place.as_ref().map(|p| p.manager.is_some()).unwrap_or(false);
        !e.is_core() && !e.is_partyup() && !theirs
    }

    fn installed_row(&mut self, ui: &mut egui::Ui, e: &Entry, update: Option<&Pick>) {
        let picked = self.mods_ui.folder.as_ref() == Some(&e.dir);
        let (r, resp) = row(ui, ROW, picked, &e.title);
        if !ui.is_rect_visible(r) {
            return;
        }
        let info = e.package.as_ref().and_then(|p| self.catalog.as_ref()?.get(&p.key())).cloned();
        let icon_at = Rect::from_min_size(r.min + vec2(14.0, 11.0), vec2(40.0, 40.0));
        self.mod_picture(ui, icon_at, info.as_deref().map(|p| p.icon.as_str()), &e.title);
        let x = icon_at.right() + 14.0;
        let right = r.right() - 96.0 - if update.is_some() { 104.0 } else { 0.0 };
        let ink = if e.on() || e.mods.is_empty() { TEXT } else { MIST };
        let w = line_at(ui, pos2(x, r.center().y - 10.0), right - x - 60.0, &e.title, semibold(15.0), ink);
        line_at(ui, pos2(x + w + 8.0, r.center().y - 9.5), 90.0, &e.version, body(13.0), MIST);
        let about = if e.mods.iter().any(|m| m.info.name == "Mod Settings") {
            "Part of Northstar now, so Northstar skips this copy. You can remove it."
        } else if e.is_partyup() { "Updates come from Home and Versions." } else { e.description.as_str() };
        line_at(ui, pos2(x, r.center().y + 11.0), right - x, about, body(13.0), MIST);

        let mut act = None;
        right_side(ui, r, 200.0, |ui| {
            let free = !self.busy();
            if !self.can_remove(e) {
                ui.add_space(42.0);
            } else if icon_btn(icon::TRASH, "Remove").enabled(free).clicked(ui) {
                act = Some(Action::RemoveMod(e.clone()));
            }
            if e.mods.is_empty() {
                ui.label(small("Plugin"));
            } else if switch(ui, e.on(), free && !e.is_core(), &e.title).clicked() {
                act = Some(Action::SwitchMod(e.clone(), !e.on()));
            }
            if let Some(p) = update {
                if btn(Kind::Plain, "Update").tip(&format!("Version {} is out.", p.id.version)).enabled(free).clicked(ui) {
                    act = Some(Action::GetMods { title: format!("Updating {}", e.title), picks: vec![p.clone()] });
                }
            }
        });
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.mods_ui.close();
            self.mods_ui.folder = Some(e.dir.clone());
        }
        if let Some(a) = act {
            self.start(a);
        }
    }

    // ------------------------------------------------------------ Thunderstore

    fn browse(&mut self, ui: &mut egui::Ui) {
        let Some(catalog) = self.catalog.clone() else {
            return match self.catalog_error.clone() {
                Some(e) => {
                    empty(ui, icon::PACKAGE, "Thunderstore Didn't Load", &e);
                    ui.vertical_centered(|ui| {
                        if btn(Kind::Plain, "Try Again").icon(icon::REFRESH).enabled(!self.checking_catalog).clicked(ui) {
                            self.check_catalog(true);
                        }
                    });
                }
                None => empty(ui, icon::PACKAGE, "Loading Thunderstore", "Getting the list of Northstar mods. It's kept on this PC, so next time it opens straight away."),
            };
        };
        let categories: Vec<(String, String)> = std::iter::once((String::new(), "All Categories".to_string())).chain(catalog.categories.iter().map(|c| (c.clone(), c.clone()))).collect();
        let sorts: Vec<(Sort, String)> = Sort::ALL.iter().map(|(s, l)| (*s, l.to_string())).collect();
        ui.horizontal(|ui| {
            let q = &mut self.mods_ui.query;
            let width = ui.available_width().min(230.0);
            search(ui, &mut q.text, "Search Thunderstore", width);
            if ui.available_width() > 170.0 {
                select(ui, "category", 150.0, &mut q.category, &categories);
            }
            if ui.available_width() > 180.0 {
                select(ui, "sort", 164.0, &mut q.sort, &sorts);
            }
            if ui.available_width() > 130.0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if switch(ui, q.nsfw, true, "Show NSFW").clicked() {
                        q.nsfw = !q.nsfw;
                    }
                    ui.label(weak("Show NSFW"));
                });
            }
        });
        if self.catalog_error.is_some() {
            ui.label(small("Thunderstore can't be reached right now. This is the list from last time."));
        }
        ui.add_space(4.0);
        let v = &mut self.mods_ui;
        let changed = v.hits_for.as_ref() != Some(&v.query);
        if changed {
            v.hits = catalog.search(&v.query);
            v.hits_for = Some(v.query.clone());
        }
        let hits = std::mem::take(&mut v.hits);
        if hits.is_empty() {
            empty(ui, icon::SEARCH, "No Mod Matches", "Try fewer words, or look in all categories.");
        } else {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut area = egui::ScrollArea::vertical().id_salt("browse").auto_shrink([false, false]);
            if changed {
                area = area.vertical_scroll_offset(0.0);
            }
            area.show_rows(ui, ROW, hits.len(), |ui, range| {
                for p in &hits[range] {
                    self.package_row(ui, p);
                }
            });
        }
        self.mods_ui.hits = hits;
    }

    /// The newest installed version of a package.
    fn installed_package(&self, p: &Package) -> Option<Entry> {
        self.entries
            .iter()
            .filter(|e| e.package.as_ref().map(|i| i.key().eq_ignore_ascii_case(&p.key())).unwrap_or(false))
            .max_by(|a, b| version_cmp(&a.version, &b.version))
            .cloned()
    }

    fn package_row(&mut self, ui: &mut egui::Ui, p: &Arc<Package>) {
        let picked = self.mods_ui.package.as_ref() == Some(&p.key());
        let (r, resp) = row(ui, ROW, picked, &p.title);
        if !ui.is_rect_visible(r) {
            return;
        }
        let icon_at = Rect::from_min_size(r.min + vec2(14.0, 9.0), vec2(44.0, 44.0));
        self.mod_picture(ui, icon_at, Some(&p.icon), &p.title);
        let x = icon_at.right() + 14.0;
        let numbers = r.width() > 600.0;
        // In a narrow list the name matters more; the details have the button too.
        let have = self.installed_package(p);
        let with_button = r.width() > 430.0;
        let right = r.right() - if with_button { 130.0 } else if have.is_some() { 40.0 } else { 6.0 } - if numbers { 84.0 } else { 0.0 };
        let w = line_at(ui, pos2(x, r.center().y - 10.0), (right - x) * 0.68, &p.title, semibold(15.0), TEXT);
        line_at(ui, pos2(x + w + 8.0, r.center().y - 9.5), right - x - w - 12.0, &format!("by {}", p.owner), body(13.0), MIST);
        line_at(ui, pos2(x, r.center().y + 11.0), right - x - 8.0, &p.description, body(13.0), MIST);
        if numbers {
            ui.painter().text(pos2(right + 74.0, r.center().y), Align2::RIGHT_CENTER, short_number(p.downloads), semibold(13.5), MIST);
            let g = pos2(right + 74.0 - 8.0 * short_number(p.downloads).len() as f32 - 12.0, r.center().y);
            ui.painter().text(g, Align2::CENTER_CENTER, icon::DOWNLOAD, icons(12.0), MIST);
        }
        let mut get = false;
        right_side(ui, r, 124.0, |ui| {
            let free = !self.busy();
            if !with_button {
                if have.is_some() {
                    ui.label(glyph(icon::CHECK, 16.0, GOOD));
                }
                return;
            }
            match &have {
                Some(e) if e.is_partyup() || version_cmp(&p.newest().number, &e.version).is_le() => {
                    status(ui, icon::CHECK, "Installed", GOOD);
                }
                Some(_) => get = btn(Kind::Plain, "Update").icon(icon::ARROW_UP).width(104.0).enabled(free).clicked(ui),
                None => get = btn(Kind::Action, "Install").width(104.0).enabled(free).tip(&size_text(p.newest().size)).clicked(ui),
            }
        });
        if get {
            self.get_package(p, "");
        } else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.mods_ui.open_package(p.key());
        }
    }

    /// Installs a package (at `version`, or the newest) with everything it needs.
    fn get_package(&mut self, p: &Arc<Package>, version: &str) {
        let Some(c) = self.catalog.clone() else { return };
        let v = p.versions.iter().find(|v| v.number == version).unwrap_or(p.newest());
        let picks = c.with_dependencies(p, v, &self.entries);
        self.start(Action::GetMods { title: format!("Installing {}", p.title), picks });
    }

    fn package_details(&mut self, ui: &mut egui::Ui, p: &Arc<Package>) {
        ui.set_min_height(ui.available_height());
        let have = self.installed_package(p);
        let chosen = p.versions.iter().find(|v| v.number == self.mods_ui.version).unwrap_or(p.newest()).clone();
        let also: Vec<Pick> = self.catalog.as_ref().map(|c| c.with_dependencies(p, &chosen, &self.entries)).unwrap_or_default().into_iter().filter(|x| x.id.key() != p.key()).collect();
        let partyup = p.key().eq_ignore_ascii_case(&format!("{AUTHOR}-{MOD_NAME}"));
        egui::Panel::bottom("package_install").resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 12, bottom: 0 })).show(ui, |ui| {
            if partyup {
                ui.label(small("PartyUp installs from Home and Versions, on the channel you picked."));
                return;
            }
            if !also.is_empty() {
                ui.label(small(format!("Also installs {}.", also.iter().map(|x| x.id.name.replace('_', " ")).collect::<Vec<_>>().join(", "))));
            }
            ui.horizontal(|ui| {
                let versions: Vec<(String, String)> = p.versions.iter().enumerate().map(|(i, v)| (if i == 0 { String::new() } else { v.number.clone() }, if i == 0 { format!("{} (Newest)", v.number) } else { v.number.clone() })).collect();
                ui.label(weak("Version"));
                select(ui, "version", 170.0, &mut self.mods_ui.version, &versions);
            });
            let text = match &have {
                None => "Install",
                Some(e) => match version_cmp(&chosen.number, &e.version) {
                    std::cmp::Ordering::Greater => "Update",
                    std::cmp::Ordering::Less => "Downgrade",
                    std::cmp::Ordering::Equal => "Reinstall",
                },
            };
            let kind = if text == "Reinstall" || text == "Downgrade" { Kind::Plain } else { Kind::Primary };
            if btn(kind, text).icon(icon::DOWNLOAD).size(48.0, 17.0).width(ui.available_width()).enabled(!self.busy()).clicked(ui) {
                self.get_package(p, &chosen.number);
            }
        });
        let mut close = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            close = self.details_top(ui, Some(&p.icon), &p.title, &format!("by {}", p.owner));
            ui.add_space(4.0);
            if let Some(e) = &have {
                status(ui, icon::CHECK, &format!("{} installed", e.version), GOOD);
            }
            ui.label(&p.description);
            ui.add_space(6.0);
            egui::Grid::new("facts").num_columns(2).min_row_height(22.0).spacing([18.0, 2.0]).show(ui, |ui| {
                let mut fact = |k: &str, v: String| {
                    ui.label(weak(k));
                    ui.add(egui::Label::new(v).wrap());
                    ui.end_row();
                };
                fact("Downloads", thousands(p.downloads));
                fact("Likes", thousands(p.likes));
                fact("Size", size_text(chosen.size));
                fact("Updated", p.updated.chars().take(10).collect());
            });
            if !p.categories.is_empty() {
                ui.label(small(p.categories.join(", ")));
            }
            ui.add_space(4.0);
            if btn(Kind::Quiet, "Thunderstore Page").icon(icon::LINK).flush().clicked(ui) {
                sys::open_url(&p.page);
            }
            if let Some(e) = &have {
                if self.can_remove(e) && btn(Kind::Quiet, "Remove").icon(icon::TRASH).flush().enabled(!self.busy()).clicked(ui) {
                    self.start(Action::RemoveMod(e.clone()));
                }
            }
        });
        if close {
            self.mods_ui.close();
        }
    }

    fn folder_details(&mut self, ui: &mut egui::Ui, e: &Entry) {
        ui.set_min_height(ui.available_height());
        let info = e.package.as_ref().and_then(|p| self.catalog.as_ref()?.get(&p.key())).cloned();
        let mut close = false;
        let mut act = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let by = match (&e.package, &self.place) {
                (Some(p), _) => format!("by {}", p.owner),
                (None, Some(Place { manager: Some(m), .. })) => format!("In the profile, from {m}"),
                _ => "In the mods folder".into(),
            };
            close = self.details_top(ui, info.as_deref().map(|p| p.icon.as_str()), &e.title, &by);
            ui.label(weak(format!("Version {}", if e.version.is_empty() { "unknown" } else { &e.version })));
            if !e.description.is_empty() {
                ui.label(&e.description);
            }
            ui.add_space(6.0);
            let free = !self.busy();
            if e.mods.len() > 1 {
                ui.label(heading(format!("{} Mods Inside", e.mods.len())));
                for m in &e.mods {
                    ui.horizontal(|ui| {
                        if switch(ui, m.enabled, free, &m.info.name).clicked() {
                            act = Some(Action::SwitchMod(Entry { mods: vec![m.clone()], title: m.info.name.clone(), ..e.clone() }, !m.enabled));
                        }
                        ui.add(egui::Label::new(&m.info.name).truncate());
                    });
                }
                ui.add_space(6.0);
            }
            if e.mods.iter().any(|m| m.info.required_on_client) && !e.is_core() {
                ui.label(small("Everyone in a match needs this one. While it's on, friends without it can't join your private matches."));
            }
            if let (None, Some(m), false) = (&e.package, self.place.as_ref().and_then(|p| p.manager.as_ref()), e.is_core()) {
                ui.label(small(format!("{m} installed this one and keeps track of it, so update or remove it there. Switching it on and off works here.")));
            }
            if e.plugin {
                ui.label(small("Contains a plugin, which runs with the game even when its mods are off. Remove it to stop it."));
            }
            ui.add_space(6.0);
            if let Some(p) = &info {
                if btn(Kind::Quiet, "Versions and Info").icon(icon::HISTORY).flush().clicked(ui) {
                    self.mods_ui.open_package(p.key());
                }
            }
            if btn(Kind::Quiet, "Open Folder").icon(icon::FOLDER).flush().clicked(ui) {
                sys::open_folder(&e.dir);
            }
            if self.can_remove(e) && btn(Kind::Quiet, "Remove").icon(icon::TRASH).flush().enabled(free).clicked(ui) {
                act = Some(Action::RemoveMod(e.clone()));
            }
        });
        if close {
            self.mods_ui.close();
        }
        if let Some(a) = act {
            self.start(a);
        }
    }

    /// Icon, name and author at the top of the details. True when closed.
    fn details_top(&mut self, ui: &mut egui::Ui, icon_url: Option<&str>, title: &str, by: &str) -> bool {
        let mut close = false;
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
            self.mod_picture(ui, r, icon_url, title);
            ui.allocate_ui(vec2(ui.available_width() - 38.0, 0.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(egui::Label::new(RichText::new(title).font(display(18.0))).wrap());
                    ui.add(egui::Label::new(weak(by)).wrap());
                });
            });
            close = icon_btn(icon::X, "Close").size(28.0, 12.0).width(28.0).clicked(ui);
        });
        close
    }

    /// The mod's icon, or its first letter while there isn't one.
    fn mod_picture(&mut self, ui: &egui::Ui, r: Rect, url: Option<&str>, title: &str) {
        match url.filter(|u| !u.is_empty()).and_then(|u| self.picture(u)) {
            Some(t) => {
                ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(r, 0.0, RAIL);
                let first = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
                ui.painter().text(r.center(), Align2::CENTER_CENTER, first, display(r.height() * 0.45), MIST);
            }
        }
    }
}

/// 105716 as "106K".
fn short_number(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=9_949 => format!("{:.1}K", n as f64 / 1000.0),
        9_950..=999_499 => format!("{:.0}K", n as f64 / 1000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
