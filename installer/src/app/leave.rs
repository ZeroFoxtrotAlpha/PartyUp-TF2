//! Uninstall: one page for everything that can be taken out again. It says what goes and what stays before
//! anything happens. Windows' Installed Apps opens it, too.

use super::*;
use crate::leave::{another_mod, own_file_goes, steam_changes, How};

/// What's picked on the page, whether Steam has to change something for that, and what's in the game's own
/// folder. A profile of another mod manager can be the one you play with, but it's never touched here.
#[derive(Default)]
pub struct View {
    how: How,
    steam: Option<(How, bool)>,
    there: Option<(Instant, There)>,
}

#[derive(Default, Clone)]
struct There {
    partyup: Option<String>,
    backup: bool,
    /// Mods that are neither PartyUp's nor Northstar's own.
    mods: usize,
    /// Another mod with a folder of its own.
    neighbor: bool,
    /// The other mod managers, and whether PartyUp is in one of them.
    others: Vec<String>,
    partyup_elsewhere: bool,
}

impl App {
    pub(super) fn show_leave(&mut self) {
        (self.tab, self.leave_ui) = (Tab::Leave, View::default());
    }

    pub(super) fn leave_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, t!("leave.uninstall"), "", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(900.0));
            ui.spacing_mut().item_spacing.y = 8.0;
            let how = &mut self.leave_ui.how;
            for (normal, name, about) in [(false, t!("leave.remove_partyup"), t!("leave.northstar_and_your_other_mods")), (true, t!("leave.put_titanfall_2_back_to"), t!("leave.northstar_and_its_mods_go"))] {
                if menu_item(ui, how.normal == normal, name, about) {
                    how.normal = normal;
                }
            }
            ui.add_space(4.0);
            toggle(ui, &mut how.keep, t!("leave.keep_my_settings_for_next"));
            if own_file_goes() {
                toggle(ui, &mut how.manager, t!("leave.remove_partyup_manager_too"));
            }
            ui.add_space(4.0);
            let how = *how;
            let there = self.there();
            let (goes, stays) = (self.goes(how, &there), self.stays(how, &there));
            ui.columns(2, |sides| {
                for (ui, (title, rows, (sign, color))) in sides.iter_mut().zip([(t!("leave.this_goes"), goes, (icon::X, BAD)), (t!("leave.this_stays"), stays, (icon::OK, GOOD))]) {
                    panel(ui, |ui| {
                        ui.label(heading(title));
                        for row in rows {
                            ui.horizontal_top(|ui| {
                                glyph(ui, sign, 15.0, color);
                                ui.add(egui::Label::new(row).wrap());
                            });
                        }
                    });
                }
            });
            if self.steam.1 && self.steam_goes(how) {
                ui.label(weak(match steam::busy() {
                    Some(b) => t!("leave.steam_closes_for_a_moment_and_that", b),
                    None => t!("leave.steam_closes_for_a_moment").into(),
                }));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if btn(Kind::Danger, t!("leave.uninstall_now")).icon(icon::TRASH).size(46.0, 17.0).enabled(!self.busy()).clicked(ui) {
                    self.start(Action::Leave(how));
                }
                if btn(Kind::Plain, t!("common.cancel")).size(46.0, 17.0).enabled(!self.busy()).clicked(ui) {
                    self.tab = Tab::Home;
                }
            });
            ui.add_space(18.0);
        });
    }

    pub(super) fn leave(&mut self, how: How, close: bool) {
        if self.busy() {
            return;
        }
        self.running = running_game_processes();
        let close = close && self.game_up();
        if close {
            sys::kill(&GAME_PROGRAMS);
        } else if self.game_up() {
            self.modal = Some(Modal::GameRunning(Action::Leave(how)));
            return;
        }
        sys::kill(&[HELPER]);
        let game = self.game.clone();
        self.spawn_job(t!("leave.uninstalling"), false, move |w| {
            if close {
                w.step(t!("app.closing_titanfall_2"));
                wait_until_closed()?;
            }
            w.launch(|p| crate::leave::remove(how, game.as_deref(), p))?;
            let title = if how.normal { t!("leave.titanfall_2_is_back_to") } else { t!("leave.partyup_is_gone") };
            Ok(Outcome { title: title.into(), then: Then::Gone(how), ..Default::default() })
        });
    }

    fn there(&mut self) -> There {
        if let Some((_, t)) = self.leave_ui.there.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(3)) {
            return t.clone();
        }
        let r2 = self.game.as_ref().map(|g| g.join("R2Northstar")).unwrap_or_default();
        let mut others: Vec<String> = self.places.iter().filter_map(|p| p.manager.clone()).collect();
        others.dedup();
        let there = There {
            partyup: installed_label(&r2),
            backup: backup_label(&r2).is_some(),
            mods: modman::installed(&r2).iter().filter(|e| !e.is_partyup() && !e.is_core() && !e.is_join_helper()).count(),
            neighbor: self.game.as_deref().is_some_and(another_mod),
            others,
            partyup_elsewhere: self.places.iter().any(|p| p.manager.is_some() && installed_version(&p.r2).is_some()),
        };
        self.leave_ui.there = Some((Instant::now(), there.clone()));
        there
    }

    /// Steam has to change something for that. It's looked up once for each choice.
    fn steam_goes(&mut self, how: How) -> bool {
        match self.leave_ui.steam {
            Some((h, needed)) if h == how => needed,
            _ => {
                let needed = !steam_changes(how).is_empty();
                self.leave_ui.steam = Some((how, needed));
                needed
            }
        }
    }

    fn goes(&self, how: How, there: &There) -> Vec<String> {
        let mut all = Vec::new();
        match &there.partyup {
            Some(b) => all.push(t!("common.partyup", build = b)),
            None if there.backup => all.push(t!("leave.the_backup_of_partyup").into()),
            None => {}
        }
        if how.normal {
            if let Some(v) = &self.northstar {
                all.push(t!("common.northstar", version = v));
            }
            match there.mods {
                0 => {}
                1 => all.push(t!("leave.your_1_mod_for_northstar").into()),
                n => all.push(t!("leave.your_mods_for_northstar", n)),
            }
            if self.starts.northstar == Some(true) {
                all.push(t!("leave.northstar_with_steams_play_button").into());
            }
            if self.proton.as_ref().is_some_and(|p| p.ours.is_some()) {
                all.push(t!("leave.what_partyup_put_in_steam").into());
            }
        }
        if !how.keep {
            all.push(t!("leave.your_settings_favorites_and_recent").into());
            all.push(t!("leave.the_split_screen_players").into());
        }
        if how.manager {
            all.push(if sys::PROTON { t!("leave.partyup_manager_also_in_steams") } else { t!("leave.partyup_manager_and_its_shortcuts") }.into());
        }
        if all.is_empty() {
            all.push(t!("leave.nothing_is_installed").into());
        }
        all
    }

    fn stays(&self, how: How, there: &There) -> Vec<String> {
        let mut all = vec![t!("leave.titanfall_2_with_your_campaign").to_string(), t!("leave.steam_and_the_ea_app").into()];
        if !how.normal && self.northstar.is_some() {
            all.insert(0, t!("leave.northstar_and_your_other_mods_2").into());
        }
        if how.keep {
            all.push(t!("leave.your_settings_favorites_and_recent").into());
        }
        if !how.manager {
            all.push(t!("common.partyup_manager_2").into());
        }
        let others = list(&there.others);
        if there.partyup_elsewhere {
            all.push(t!("leave.your_mods_in_partyup_is", others));
        } else if !there.others.is_empty() {
            all.push(t!("leave.your_mods_in", others));
        }
        if there.neighbor {
            all.push(if how.normal { t!("leave.the_other_mod_and_what_it") } else { t!("leave.the_other_mod_that_has") }.into());
        }
        all
    }

    /// Everything is done, and the manager is out of the list of programs already. Only its window is left.
    pub(super) fn goodbye(&mut self, ui: &mut egui::Ui) {
        let Some(how) = self.gone else { return };
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(HULL)).show(ui, |ui| {
            self.pad.page = ui.max_rect();
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.5 - 130.0).max(20.0));
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                paint_mark(ui.painter(), r);
                ui.add_space(14.0);
                ui.label(RichText::new(if how.normal { t!("leave.titanfall_2_is_back_to") } else { t!("leave.partyup_is_gone") }).font(display(32.0)));
                ui.add_space(4.0);
                ui.label(RichText::new(if how.keep { t!("leave.thanks_for_playing_your_settings") } else { t!("leave.thanks_for_playing") }).font(body(16.0)).color(MIST));
                ui.add_space(18.0);
                let close = btn(Kind::Primary, t!("common.close")).size(46.0, 17.0).width(150.0).show(ui);
                if self.modal.is_none() && ui.memory(|m| m.focused().is_none()) {
                    close.request_focus();
                }
                if close.clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}
