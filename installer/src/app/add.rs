//! Mod profiles, and the ways to get mods besides the catalog: a zip, a link to GitHub or GitLab,
//! Thunderstore's own install button, and moving in from another mod manager.

use super::*;
use crate::modman::{Found, InZip, PackageId, Source};
use crate::sources::{self, Newest};
use crate::{button, movein, profiles};

/// A mod that has been looked at and can go in.
#[derive(Clone)]
pub struct Offer {
    data: Arc<Vec<u8>>,
    pub found: Found,
    source: Option<Source>,
}

/// Something to do with mod profiles.
#[derive(Clone)]
pub enum Change {
    To(String),
    New { name: String, copy: bool },
    Delete(String),
}

/// A dialog with a line to type.
pub struct Question {
    title: &'static str,
    text: String,
    name: &'static str,
    hint: &'static str,
    value: String,
    button: &'static str,
    what: Typed,
    /// It's been on screen, so the line has the keyboard.
    shown: bool,
}

enum Typed {
    NewProfile { copy: bool },
    Rename(String),
    Link,
}

/// A mod somebody pressed Install for on Thunderstore's website.
pub struct Wanted {
    id: PackageId,
    link: String,
    /// The catalog was loaded again to look for it.
    again: bool,
}

fn unchecked() -> &'static str {
    t!("add.nobody_has_checked_this_mod")
}

impl App {
    // ------------------------------------------------------------ profiles

    /// Profiles are for the game's own folder. The other mod managers have theirs.
    pub(super) fn has_profiles(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.manager.is_none())
    }

    pub(super) fn profile_menu(&mut self, ui: &mut egui::Ui) {
        if !self.has_profiles() {
            return;
        }
        let names: Vec<String> = self.profiles.names().map(str::to_string).collect();
        let now = self.profiles.picked().to_string();
        let shown = btn(Kind::Plain, &if self.profiles.next.is_some() { t!("add.profile_next_start", now) } else { t!("add.profile", now) }).icon(icon::LAYERS).enabled(!self.busy()).show(ui);
        let mut pick = None;
        egui::Popup::menu(&shown).align(egui::RectAlign::BOTTOM_END).width(270.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for n in &names {
                    if menu_item(ui, *n == now, n, "") {
                        pick = Some(Ok(n.clone()));
                    }
                }
            });
            menu_rule(ui);
            let mut ask = |what: Typed, title, text: &str, value: String, button| pick = Some(Err(Question { title, text: text.into(), name: t!("common.name"), hint: t!("common.name"), value, button, what, shown: false }));
            if menu_command(ui, t!("add.new_profile"), t!("add.every_mod_starts_switched_off")) {
                ask(Typed::NewProfile { copy: false }, t!("add.new_profile"), t!("add.a_profile_remembers_which_mods"), String::new(), t!("add.create"));
            }
            if menu_command(ui, t!("add.copy_this_one"), t!("add.starts_with_the_same_mods")) {
                ask(Typed::NewProfile { copy: true }, t!("add.copy_this_profile"), &t!("add.the_new_one_starts_with", now), self.profiles.free_name(&now), t!("add.create"));
            }
            if menu_command(ui, t!("add.rename"), "") {
                ask(Typed::Rename(now.clone()), t!("add.rename_this_profile"), "", now.clone(), t!("add.rename"));
            }
            if names.len() > 1 && menu_command(ui, t!("add.delete"), t!("add.its_mods_stay_installed")) {
                self.modal = Some(Modal::Ask {
                    title: t!("add.delete_2", now),
                    text: t!("add.its_mods_stay_installed_only").into(),
                    answers: vec![(Kind::Danger, t!("add.delete").into(), Answer::Do(Action::Profile(Change::Delete(now.clone())))), (Kind::Plain, t!("common.cancel").into(), Answer::No)],
                });
            }
            if pick.is_some() || self.modal.is_some() {
                ui.close();
            }
        });
        match pick {
            Some(Ok(name)) if name != now => self.pick_profile(name),
            Some(Err(q)) => self.modal = Some(Modal::Type(q)),
            _ => {}
        }
    }

    /// Next to Play, once there's more than one.
    pub(super) fn profile_picker(&mut self, ui: &mut egui::Ui) {
        if !self.has_profiles() || self.profiles.list.len() < 2 {
            return;
        }
        let mut now = self.profiles.picked().to_string();
        let options: Vec<(String, String)> = self.profiles.names().map(|n| (n.to_string(), n.to_string())).collect();
        let changed = ui.add_enabled_ui(!self.busy(), |ui| select(ui, t!("add.mod_profile"), ui.available_width(), &mut now, &options)).inner;
        ui.label(small(if self.profiles.next.is_some() { t!("add.mod_profile_from_the_next") } else { t!("add.mod_profile") }));
        if changed {
            self.pick_profile(now);
        }
    }

    fn pick_profile(&mut self, name: String) {
        if !self.game_up() {
            return self.start(Action::Profile(Change::To(name)));
        }
        let Some(r2) = self.r2() else { return };
        match profiles::later(&r2, &name) {
            Ok(()) => {
                self.profiles = Profiles::load(&r2);
                if self.profiles.next.is_some() {
                    self.toast(t!("add.is_next", name), t!("add.titanfall_2_is_open_so"), true, None);
                }
            }
            Err(e) => self.error(t!("add.couldnt_change_the_profile"), e),
        }
    }

    /// Done on the spot, with the game closed.
    pub(super) fn change_profile(&mut self, r2: &Path, change: Change) {
        let (what, done) = match &change {
            Change::To(name) => (profiles::switch(r2, name), t!("add.profile_2", name)),
            Change::New { name, copy } => (profiles::make(r2, name, *copy), t!("add.profile_3", what = name.trim())),
            Change::Delete(name) => (profiles::delete(r2, name), t!("add.is_deleted", name)),
        };
        match what {
            Ok(()) => {
                let on = modman::installed(r2).iter().filter(|e| !e.is_core() && !e.is_partyup() && !e.is_join_helper() && e.on()).count();
                self.log(format!("{done}."));
                self.toast(done, match on {
                    0 => t!("add.no_mods_are_on").into(),
                    1 => t!("add.1_mod_is_on").into(),
                    _ => t!("add.mods_are_on", on),
                }, true, None);
            }
            Err(e) => self.error(t!("add.couldnt_change_the_profile"), e),
        }
    }

    /// The profile that was picked while the game was open.
    pub(super) fn catch_up(&mut self) {
        if self.profiles.next.is_none() || !self.has_profiles() {
            return;
        }
        let Some(r2) = self.r2() else { return };
        match profiles::catch_up(&r2) {
            Ok(Some(name)) => self.log(t!("common.profile", name)),
            Ok(None) => {}
            Err(e) => {
                // Said once. Play tries again.
                self.profiles.next = None;
                self.log(t!("add.couldnt_change_the_profile_2", n = e.replace('\n', " ")));
                return;
            }
        }
        self.scan();
    }

    // ------------------------------------------------------------ typing

    /// What's wrong with the line so far. None if it can go on.
    pub(super) fn wrong(&self, q: &Question) -> Option<String> {
        match &q.what {
            Typed::NewProfile { .. } => self.profiles.refuses(&q.value, None).map(str::to_string),
            Typed::Rename(old) => self.profiles.refuses(&q.value, Some(old)).map(str::to_string),
            Typed::Link => sources::read_link(&q.value).err(),
        }
    }

    /// The dialog itself. Some(true) to go on, Some(false) to stop.
    pub(super) fn question(&self, ui: &mut egui::Ui, q: &mut Question) -> Option<bool> {
        ui.label(RichText::new(q.title).font(display(20.0)));
        if !q.text.is_empty() {
            ui.add(egui::Label::new(&q.text).wrap());
        }
        let line = field(ui, &mut q.value, q.name, q.hint, ui.available_width());
        if !q.shown {
            q.shown = true;
            line.request_focus();
        }
        let wrong = self.wrong(q);
        if let Some(w) = wrong.as_ref().filter(|_| !q.value.trim().is_empty()) {
            ui.label(RichText::new(w).font(body(14.0)).color(STAR));
        }
        ui.add_space(4.0);
        let enter = line.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let mut out = None;
        ui.horizontal(|ui| {
            if (btn(Kind::Primary, q.button).enabled(wrong.is_none()).clicked(ui) || enter) && wrong.is_none() {
                out = Some(true);
            }
            if btn(Kind::Plain, t!("common.cancel")).clicked(ui) {
                out = Some(false);
            }
        });
        if enter && out.is_none() {
            line.request_focus();
        }
        out
    }

    pub(super) fn answered(&mut self, q: Question) {
        let value = q.value.trim().to_string();
        match q.what {
            Typed::NewProfile { copy } => self.start(Action::Profile(Change::New { name: value, copy })),
            Typed::Rename(old) => {
                let Some(r2) = self.r2() else { return };
                self.profiles.rename(&old, &value);
                if let Err(e) = self.profiles.save(&r2) {
                    self.profiles = Profiles::load(&r2);
                    self.error(t!("add.couldnt_rename_the_profile"), e);
                }
            }
            Typed::Link => self.look_at_link(&value),
        }
    }

    // ------------------------------------------------------------ adding mods

    pub(super) fn add_menu(&mut self, ui: &mut egui::Ui) {
        let theirs: Vec<Place> = self.places.iter().filter(|p| p.manager.is_some()).cloned().collect();
        let shown = btn(Kind::Plain, t!("add.add")).icon(icon::DOWNLOAD).enabled(!self.busy()).show(ui);
        let mut pick = None;
        egui::Popup::menu(&shown).align(egui::RectAlign::BOTTOM_START).width(290.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, (title, about)) in [(t!("add.from_a_link"), t!("add.a_mod_on_github_or")), (t!("add.from_a_file"), t!("add.a_zip_with_a_northstar"))].into_iter().enumerate() {
                if menu_command(ui, title, about) {
                    pick = Some(i);
                }
            }
            if !theirs.is_empty() {
                let mut names: Vec<String> = theirs.iter().filter_map(|p| p.manager.clone()).collect();
                names.dedup();
                if menu_command(ui, t!("add.move_in"), &t!("add.your_mods_from", names = list(&names))) {
                    pick = Some(2);
                }
            }
            if pick.is_some() {
                ui.close();
            }
        });
        match pick {
            Some(0) => {
                self.modal = Some(Modal::Type(Question {
                    title: t!("add.install_from_a_link"),
                    text: t!("add.the_manager_gets_the_newest").into(),
                    name: t!("add.link"),
                    hint: "https://github.com/owner/name",
                    value: String::new(),
                    button: t!("add.look_it_up"),
                    what: Typed::Link,
                    shown: false,
                }))
            }
            Some(1) => {
                if let Some(p) = sys::pick_file(t!("add.pick_a_zip_with_a"), t!("add.northstar_mod"), "zip") {
                    self.look_at_file(p);
                }
            }
            Some(_) => self.modal = Some(Modal::MoveIn(theirs.into_iter().map(|p| (movein::count(&p), p)).collect())),
            None => {}
        }
    }

    fn look_at_link(&mut self, link: &str) {
        match sources::read_link(link) {
            Err(e) => self.error(t!("add.that_link_doesnt_work"), e),
            Ok(sources::Link::Package(key)) => match self.catalog.as_ref().and_then(|c| c.get(&key)) {
                Some(p) => {
                    let key = p.key();
                    self.mods_ui.show_package(key);
                }
                None => self.error(t!("add.that_mod_isnt_in_the"), t!("add.isnt_one_of_thunderstores_northstar", what = key.replace(['-', '_'], " "))),
            },
            Ok(sources::Link::Project(p)) => self.spawn_job(&t!("add.looking_at", path = p.path), true, move |w| {
                w.step(&t!("add.asking_for_the_newest_release", site = p.site()));
                let newest = p.newest()?;
                let (data, found) = newest.get(&mut w.download(p.name()))?;
                Ok(Outcome { then: Then::Offered(Offer { data: Arc::new(data), found, source: Some(newest.source()) }), ..Default::default() })
            }),
        }
    }

    /// A zip that was picked, or dropped on the window.
    pub(super) fn look_at_file(&mut self, file: PathBuf) {
        self.tab = Tab::Mods;
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.spawn_job(&t!("add.reading", name), false, move |_| {
            let data = std::fs::read(&file).map_err(|e| t!("add.cant_read", file = file.display(), e))?;
            let then = match modman::look_in(&data, &name, None).map_err(|e| format!("{name}\n\n{e}"))? {
                InZip::PartyUp => Then::Do(Action::InstallZip(file)),
                InZip::Mod(found) => Then::Offered(Offer { data: Arc::new(data), found, source: None }),
            };
            Ok(Outcome { then, ..Default::default() })
        });
    }

    /// Asks before a mod nobody has checked goes in. A zip you picked yourself is only a question if
    /// it has a program in it.
    pub(super) fn offered(&mut self, offer: Offer) {
        let f = &offer.found;
        let also = self.catalog.as_ref().map(|c| c.missing(&f.needs, Some(&f.id.key()), &self.entries)).unwrap_or_default();
        let mut text = match &offer.source {
            Some(s) => t!("add.from", tag = s.tag, page = s.page, unchecked = unchecked()),
            None => unchecked().to_string(),
        };
        text += if f.plugin {
            t!("add.it_has_a_plugin_in")
        } else {
            t!("add.only_install_it_if_you")
        };
        if !also.is_empty() {
            text += &t!("add.also_installs", what = list(&also.iter().map(|p| p.id.name.replace('_', " ")).collect::<Vec<_>>()));
        }
        let (ask, title) = (offer.source.is_some() || f.plugin, t!("add.install", title = f.title));
        let action = Action::AddMod(offer, also);
        if ask {
            self.modal = Some(Modal::Ask { title, text, answers: vec![(Kind::Primary, t!("common.install").into(), Answer::Do(action)), (Kind::Plain, t!("common.cancel").into(), Answer::No)] });
        } else {
            self.start(action);
        }
    }

    /// The profiles of other mod managers. Returns the one to copy.
    pub(super) fn move_in_dialog(&self, ui: &mut egui::Ui, list: &[(usize, Place)]) -> Option<Option<Place>> {
        ui.label(RichText::new(t!("add.move_in")).font(display(20.0)));
        ui.label(t!("add.copies_a_profiles_mods_into"));
        let mut out = None;
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (n, place) in list {
                let (r, resp) = row(ui, 52.0, false, &place.label(), &place.r2);
                line_at(ui, pos2(r.left() + 14.0, r.center().y - 9.0), r.width() - 130.0, &place.name, semibold(15.0), TEXT);
                line_at(ui, pos2(r.left() + 14.0, r.center().y + 10.0), r.width() - 130.0, &format!("{}, {}", place.manager.as_deref().unwrap_or_default(), mods(*n)), body(13.0), MIST);
                right_side(ui, &resp, 110.0, |ui| {
                    if btn(Kind::Action, t!("add.copy")).width(84.0).enabled(*n > 0).clicked(ui) {
                        out = Some(Some(place.clone()));
                    }
                });
            }
        });
        ui.add_space(4.0);
        if btn(Kind::Plain, t!("common.cancel")).clicked(ui) {
            out = Some(None);
        }
        out
    }

    /// Zips dropped on the window, and what it says while one hangs over it.
    pub(super) fn drops(&mut self, ctx: &egui::Context) {
        let zip = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        let (over, dropped) = ctx.input(|i| (i.raw.hovered_files.iter().any(|f| f.path.as_deref().is_some_and(zip)), i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| zip(p))));
        if self.busy() || self.modal.is_some() || self.game.is_none() {
            return;
        }
        if let Some(file) = dropped {
            return self.look_at_file(file);
        }
        if over {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            let r = ctx.content_rect();
            p.rect_filled(r, 0.0, Color32::from_black_alpha(170));
            p.rect_stroke(r.shrink(14.0), 0.0, Stroke::new(2.0, AMBER), egui::StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, t!("add.drop_the_zip_to_install"), display(24.0), TEXT);
        }
    }

    // ------------------------------------------------------------ Thunderstore's button

    /// Picks up a link from the website.
    pub(super) fn collect_link(&mut self) {
        let Some(link) = button::collect() else { return };
        if link == crate::leave::LEAVE {
            return self.show_leave();
        }
        match button::parse(&link) {
            Some(id) => self.wanted = Some(Wanted { id, link, again: false }),
            None => self.log(t!("add.a_link_from_the_browser")),
        }
    }

    /// Asks about the mod behind the link, once the list has loaded and nothing else is going on.
    pub(super) fn answer_link(&mut self) {
        if self.busy() || self.modal.is_some() || self.game.is_none() {
            return;
        }
        let Some(w) = &mut self.wanted else { return };
        let found = self.catalog.as_ref().and_then(|c| c.get(&w.id.key())).and_then(|p| Some((p.clone(), p.versions.iter().find(|v| v.number == w.id.version)?.clone())));
        let Some((p, v)) = found else {
            if self.checking_catalog {
                return;
            }
            if !w.again {
                w.again = true;
                return self.check_catalog(true);
            }
            let (link, name) = (w.link.clone(), w.id.full());
            self.wanted = None;
            if button::pass_on(&link) {
                self.log(t!("add.isnt_a_northstar_mod_so", name, others = button::others().unwrap_or_default()));
            } else if self.catalog_error.is_some() {
                self.error(t!("common.thunderstore_didnt_load"), t!("add.so_cant_be_installed_right", name));
            } else {
                self.error(t!("add.that_isnt_a_northstar_mod"), t!("add.isnt_in_thunderstores_list_for", name));
            }
            return;
        };
        self.wanted = None;
        if p.key().eq_ignore_ascii_case(&format!("{AUTHOR}-{MOD_NAME}")) {
            self.tab = Tab::Versions;
            return self.toast(t!("add.partyup_installs_from_here"), t!("add.pick_a_version_on_this"), true, None);
        }
        self.mods_ui.show_package(p.key());
        self.tab = Tab::Mods;
        if self.entries.iter().any(|e| e.package.as_ref().is_some_and(|i| i.same_package(&w_id(&p, &v)) && i.version == v.number)) {
            return self.toast(t!("add.is_installed_already", title = p.title), t!("add.version", number = v.number), true, None);
        }
        let Some(c) = &self.catalog else { return };
        let picks = c.with_dependencies(&p, &v, &self.entries);
        let also: Vec<String> = picks.iter().filter(|x| x.id.key() != p.key()).map(|x| x.id.name.replace('_', " ")).collect();
        let also = if also.is_empty() { String::new() } else { t!("add.also_installs_2", also = list(&also)) };
        self.modal = Some(Modal::Ask {
            title: t!("add.install", title = p.title),
            text: t!("add.version_by_from_thunderstore", number = v.number, owner = p.owner, also),
            answers: vec![(Kind::Primary, t!("common.install").into(), Answer::Do(Action::GetMods { title: t!("common.installing", title = p.title), picks, update: false })), (Kind::Plain, t!("common.cancel").into(), Answer::No)],
        });
    }

    /// Tools: who gets Thunderstore's button.
    pub(super) fn mods_tools(&mut self, ui: &mut egui::Ui) {
        // Which program opens Thunderstore's links outside of Flatpak's sandbox is up to the desktop.
        if sys::sandboxed() {
            return;
        }
        // Linux starts a program to find out, so that's not for every picture.
        let (on, others) = self.button.get_or_insert_with(|| (button::is_on(), button::others())).clone();
        let mut flip = false;
        panel(ui, |ui| {
            ui.label(heading(t!("common.mods")));
            ui.horizontal(|ui| {
                flip = switch(ui, on, true, t!("add.install_from_thunderstores_website")).clicked();
                ui.label(strong(t!("add.install_from_thunderstores_website")));
            });
            ui.label(weak(match others.filter(|_| on) {
                Some(other) => t!("add.install_with_mod_manager_on", other),
                None if on => t!("add.install_with_mod_manager_on_thunderstore_io_opens_this").into(),
                None => t!("add.makes_install_with_mod_manager").into(),
            }));
        });
        if !flip {
            return;
        }
        self.button = None;
        match button::owner().filter(|_| !on) {
            Some(other) => {
                self.modal = Some(Modal::Ask {
                    title: t!("add.has_thunderstores_button", other),
                    text: t!("add.one_program_on_this_pc", other),
                    answers: vec![(Kind::Primary, t!("add.use_it_here").into(), Answer::Button), (Kind::Plain, t!("common.cancel").into(), Answer::No)],
                })
            }
            None if on => {
                button::turn_off();
                self.log(t!("add.thunderstores_install_button_doesnt_open"));
            }
            None => self.take_button(),
        }
    }

    pub(super) fn take_button(&mut self) {
        if let Ok(me) = sys::own_file() {
            button::turn_on(&me);
        }
        self.button = None;
        if button::is_on() {
            self.log(t!("add.thunderstores_install_button_opens_the"));
        } else {
            self.error(t!("common.that_didnt_work"), t!("add.the_system_didnt_let_the"));
        }
    }

    // ------------------------------------------------------------ updates from GitHub and GitLab

    /// Looks for newer releases of the mods that came from a link.
    pub(super) fn check_sources(&mut self) {
        let mut pages: Vec<String> = self.entries.iter().filter_map(|e| Some(e.source.as_ref()?.page.clone())).collect();
        pages.sort();
        pages.dedup();
        if pages.is_empty() {
            return;
        }
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            let found = pages.into_iter().filter_map(|page| match sources::read_link(&page) {
                Ok(sources::Link::Project(p)) => Some((page, Arc::new(p.newest().ok()?))),
                _ => None,
            });
            bus.send(Msg::Sources(found.collect()));
        });
    }

    /// The newer release of a mod from a link, if there is one.
    pub(super) fn newer_source(&self, e: &Entry) -> Option<Pick> {
        let have = e.source.as_ref()?;
        let new: &Arc<Newest> = self.sources.get(&have.page).filter(|n| n.tag != have.tag)?;
        let id = PackageId { version: modman::number(&new.tag), ..e.package.clone()? };
        Some(Pick { id, url: String::new(), size: 0, sha256: None, needs_mod: None, from: Some(new.clone()) })
    }
}

fn w_id(p: &thunderstore::Package, v: &thunderstore::Version) -> PackageId {
    PackageId { owner: p.owner.clone(), name: p.name.clone(), version: v.number.clone() }
}

/// Installs a mod that was looked at, and first what it needs.
pub fn install(w: &Worker, r2: &Path, offer: &Offer, also: &[Pick]) -> Result<Outcome, String> {
    let mut with = get_mods(w, r2, also, false)?;
    let f = &offer.found;
    w.step(&t!("common.installing", title = f.title));
    modman::install_package(r2, &f.id, &offer.data, true, offer.source.as_ref())?;
    let text = if with.is_empty() { String::new() } else { t!("add.also_installed", with = list(&std::mem::take(&mut with))) };
    done(t!("add.installed", title = f.title), text)
}

/// Downloads an update from GitHub or GitLab. One that suddenly has a program in it doesn't go in
/// without a question.
pub fn update(w: &Worker, r2: &Path, pick: &Pick, new: &Newest, what: &str) -> Result<(), String> {
    let (data, found) = new.get(&mut w.download(what))?;
    let had = modman::installed(r2).iter().any(|e| e.plugin && e.package.as_ref().is_some_and(|i| i.same_package(&pick.id)));
    if found.plugin && !had {
        return Err(t!("add.has_a_plugin_in_it", title = found.title, tag = new.tag, page = new.project.page()));
    }
    w.step(&t!("common.installing", title = found.title));
    // Always under the name it has, so it replaces the old one.
    let id = PackageId { version: found.id.version, ..pick.id.clone() };
    modman::install_package(r2, &id, &data, true, Some(&new.source())).map(|_| ())
}

/// Copies a profile of another mod manager.
pub fn move_in(w: &Worker, from: &Place, game: &Path) -> Result<Outcome, String> {
    w.step(&t!("add.copying", from = from.label()));
    let r2 = game.join("R2Northstar");
    std::fs::create_dir_all(&r2).map_err(|e| denied(&r2, e))?;
    let mut last = Instant::now();
    let moved = movein::move_in(from, &r2, &mut |so_far, total| {
        if last.elapsed() > Duration::from_millis(80) {
            last = Instant::now();
            w.bus.send(Msg::Step(t!("add.copying_of", so_far = size_text(so_far), total = size_text(total)), Some(so_far as f32 / total.max(1) as f32)));
        }
        !w.cancelled()
    })?;
    let mut text = t!("add.came_along_with_a_mod", mods = mods(moved.mods), profile = moved.profile);
    if let Some(v) = &moved.partyup {
        text += &t!("add.partyup_was_newer_than_yours", v);
    }
    Ok(Outcome { title: t!("add.youve_moved_in").into(), text, label: moved.partyup, then: Then::GameFolder, ..Default::default() })
}
