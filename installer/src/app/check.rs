//! PC Check: behind the Split Screen line in Your Setup. It says how many can play here and what would make
//! it more, in plain words. The numbers are under Details.

use super::*;
use crate::check::Check;
use crate::pc::Short;

#[derive(Default)]
pub struct View {
    details: bool,
}

impl App {
    pub(super) fn check_pc(&mut self) {
        if !self.checking_pc {
            self.checking_pc = true;
            let (bus, game) = (self.bus.clone(), self.game.clone());
            std::thread::spawn(move || bus.send(Msg::Pc(Box::new(crate::check::look(game.as_deref())))));
        }
    }

    /// What the line in Your Setup says.
    pub(super) fn split_screen_line(&self) -> ((&'static str, Color32), String) {
        match &self.pc {
            None => ((icon::CLOCK, MIST), t!("home.checking").into()),
            Some(c) if c.pc.card.is_empty() => ((icon::WARN, TEST), t!("check.the_graphics_card_didnt_answer").into()),
            Some(c) if c.room.players < 2 => ((icon::WARN, TEST), t!("check.not_on_this_pc").into()),
            Some(c) => ((icon::OK, GOOD), t!("check.up_to_players", n = c.room.players)),
        }
    }

    pub(super) fn check_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, t!("check.pc_check"), "", |ui| {
            if self.checking_pc {
                ui.add(egui::Spinner::new().size(14.0).color(STEEL));
            } else if btn(Kind::Plain, t!("common.check_again")).icon(icon::REFRESH).clicked(ui) {
                self.check_pc();
            }
        });
        let Some(c) = self.pc.clone() else {
            ui.label(weak(t!("home.checking")));
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(900.0));
            ui.spacing_mut().item_spacing.y = 10.0;
            panel(ui, |ui| {
                ui.set_width(ui.available_width());
                let known = !c.pc.card.is_empty();
                let title = match c.room.players {
                    _ if !known => t!("check.the_graphics_card_didnt_answer").to_string(),
                    1 => t!("check.one_can_play_on_this").into(),
                    n => t!("check.up_to_can_play_on", n),
                };
                ui.label(RichText::new(title).font(display(24.0)));
                let more = match c.room.short {
                    _ if !known => t!("check.update_its_driver_or_restart"),
                    None => t!("check.everybody_gets_a_part_of"),
                    Some(Short::Memory) => t!("check.more_would_need_more_memory"),
                    Some(Short::Graphics) => t!("check.more_would_need_a_graphics"),
                    Some(Short::Processor) => t!("check.more_would_need_a_faster"),
                    Some(Short::Speed) => t!("check.with_one_more_it_was"),
                };
                ui.add(egui::Label::new(more).wrap());
                if sys::PROTON {
                    ui.label(small(t!("check.not_tested_yet_on_a")));
                }
            });
            panel(ui, |ui| {
                ui.set_width(ui.available_width());
                let pads = self.pad.controllers();
                let (sign, how) = match pads {
                    0 => ((icon::CLOCK, MIST), t!("check.none_connected_everybody_besides").to_string()),
                    1 => ((icon::OK, GOOD), t!("check.one_connected").into()),
                    n => ((icon::OK, GOOD), t!("check.connected", n)),
                };
                fact(ui, sign, t!("check.controllers"), &how);
                if let Some(free) = c.free {
                    let little = c.little_space();
                    let free = crate::http::size_text(free);
                    let how = if little { t!("check.only_left_updates_need_more", free) } else { t!("check.on_the_drive_with", free) };
                    fact(ui, if little { (icon::WARN, TEST) } else { (icon::OK, GOOD) }, t!("check.free_space"), &how);
                    #[cfg(windows)]
                    if little && btn(Kind::Action, t!("check.free_up_space")).clicked(ui) {
                        sys::make_room();
                    }
                }
            });
            if btn(Kind::Plain, if self.check_ui.details { t!("check.hide_details") } else { t!("check.details") }).clicked(ui) {
                self.check_ui.details = !self.check_ui.details;
            }
            if self.check_ui.details {
                panel(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (name, value) in numbers(&c) {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(vec2(170.0, 20.0), Layout::left_to_right(Align::Center), |ui| ui.label(weak(name)));
                            ui.add(egui::Label::new(value).truncate());
                        });
                    }
                });
            }
            ui.label(small(t!("check.nothing_about_your_pc_is")));
            ui.add_space(18.0);
        });
    }
}

fn fact(ui: &mut egui::Ui, (sign, color): (&str, Color32), name: &str, how: &str) {
    ui.horizontal(|ui| {
        glyph(ui, sign, 16.0, color);
        ui.label(strong(name));
        ui.add(egui::Label::new(weak(how)).wrap());
    });
}

fn numbers(c: &Check) -> Vec<(&'static str, String)> {
    let gb = |mb: u32| crate::http::size_text((mb as u64) << 20);
    let mut all = vec![
        (t!("check.graphics_card"), c.pc.card.clone()),
        (t!("check.graphics_memory"), if c.pc.shared { t!("check.shared_with_the_pcs_memory").to_string() } else { gb(c.pc.graphics) }),
        (t!("check.driver"), c.pc.driver.clone()),
        (t!("check.memory"), gb(c.pc.memory)),
        (t!("check.processor"), t!("check.cores", name = c.processor, n = c.pc.cores)),
        (t!("check.system"), sys::os_version()),
        (t!("check.screen"), c.screen.map(|[w, h, hz]| t!("check.by_at_hz", w, h, hz)).unwrap_or_default()),
    ];
    if let Some(u) = c.used.as_ref().filter(|u| u.players > 1) {
        let memory = u.memory[0] + u.memory[1] * (u.players as u32 - 1);
        let graphics = u.graphics[0] + u.graphics[1] * (u.players as u32 - 1);
        all.push((t!("check.last_split_screen_match"), t!("check.players_fps_of_memory_and", n = u.players, fps = u.speed, memory = gb(memory), graphics = gb(graphics))));
    }
    all.retain(|(_, v)| !v.trim().is_empty());
    all
}