//! Network, Tools, and Labs & Bug Reports.

use super::*;

/// PartyUp's layouts, shared on Steam: the number at the end of the link Steam gives for one. The
/// ones without a number don't have a button yet.
fn layouts() -> [(&'static str, Option<u64>); 3] {
    [("Steam Deck", None), ("Steam Controller", None), (t!("more.other_controllers"), None)]
}
/// What they put where, and the key each one presses (partyup_keys.nut gives those out).
fn button_list() -> [(&'static str, &'static str, &'static str); 4] {
    [
        (t!("more.l4_or_the_left_grip"), t!("more.push_to_talk_while_you"), "B"),
        (t!("more.r4_or_the_right_grip"), t!("more.ping_where_youre_looking"), "H"),
        ("L5", t!("more.mute_your_party_microphone"), "M"),
        (t!("more.d_pad_right"), t!("more.tap_for_a_party_ping"), ""),
    ]
}

/// The widest these pages get.
const PAGE: f32 = 900.0;

impl App {
    // ------------------------------------------------------------ Network

    pub(super) fn network_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, t!("common.network"), t!("more.private_matches_run_through_the"), |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            ui.horizontal(|ui| {
                // The first check starts by itself.
                if btn(Kind::Plain, if self.checking_net { t!("more.checking") } else { t!("common.check_again") }).icon(icon::ACTIVITY).enabled(!self.checking_net).clicked(ui) || !self.net_asked {
                    self.check_network();
                }
                if let Some(n) = &self.net {
                    if btn(Kind::Quiet, t!("more.copy_the_result")).icon(icon::COPY).clicked(ui) {
                        ui.ctx().copy_text(n.lines().join("\n"));
                        self.log(t!("more.network_check_copied_to_the"));
                        self.toast(t!("more.copied"), "", true, None);
                    }
                }
            });
            ui.add_space(8.0);
            if let Some(n) = &self.net {
                panel(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        glyph(ui, if n.good { icon::OK } else { icon::WARN }, 24.0, if n.good { GOOD } else { STAR });
                        ui.vertical(|ui| {
                            ui.label(RichText::new(if n.good { t!("more.youre_good_to_go") } else { t!("more.something_needs_attention") }).font(display(19.0)));
                            ui.add(egui::Label::new(&n.verdict).wrap());
                        });
                    });
                });
                panel(ui, |ui| {
                    egui::Grid::new("net").num_columns(3).min_col_width(0.0).spacing([14.0, 12.0]).show(ui, |ui| {
                        for (what, how, fine) in &n.items {
                            glyph(ui, if *fine { icon::OK } else { icon::FAIL }, 16.0, if *fine { GOOD } else { BAD });
                            ui.label(strong(what));
                            ui.label(weak(channel_title(how)));
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(2.0);
                ui.label(small(t!("more.in_the_game_network_check")));
            }
            if self.firewall == Some(true) {
                ui.add_space(8.0);
                panel(ui, |ui| {
                    ui.label(strong(t!("more.old_firewall_rule")));
                    ui.label(weak(t!("more.the_1_5_labs_builds")));
                    if btn(Kind::Plain, t!("more.remove_it")).tip(t!("more.windows_asks_for_admin_permission")).clicked(ui) {
                        remove_firewall_rule();
                        self.log(t!("more.asked_windows_to_remove_the"));
                        // Look again once there's been time to approve it.
                        let bus = self.bus.clone();
                        std::thread::spawn(move || {
                            for _ in 0..20 {
                                std::thread::sleep(Duration::from_secs(3));
                                if !firewall_rule_exists() {
                                    return bus.send(Msg::Firewall(false));
                                }
                            }
                        });
                    }
                });
            }
            ui.add_space(18.0);
        });
    }

    // ------------------------------------------------------------ Tools

    pub(super) fn tools_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, t!("common.tools"), "", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            ui.spacing_mut().item_spacing.y = 8.0;
            self.folders(ui);
            self.start_tools(ui);
            controller_layouts(ui);
            self.northstar_tools(ui);
            self.partyup_tools(ui);
            self.mods_tools(ui);
            if sys::PROTON {
                self.linux_tools(ui);
            }
            self.manager_tools(ui);
            ui.add_space(18.0);
        });
    }

    fn folders(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.label(heading(t!("more.folders")));
            let line = |ui: &mut egui::Ui, name: &str, path: Option<String>, buttons: &mut dyn FnMut(&mut egui::Ui)| {
                ui.horizontal(|ui| {
                    let high = theme::tap(34.0);
                    ui.set_height(high);
                    ui.allocate_ui_with_layout(vec2(92.0, high), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(92.0);
                        ui.label(strong(name));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        buttons(ui);
                        let (text, color) = path.as_deref().map(|p| (p, MIST)).unwrap_or((t!("common.not_found"), STAR));
                        theme::line(ui, ui.available_width(), text, body(14.5), color);
                    });
                });
            };
            // Always as wide, so the Choose buttons line up.
            let last = |ui: &mut egui::Ui, button: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(vec2(72.0, theme::tap(34.0)), Layout::right_to_left(Align::Center), |ui| {
                    ui.set_min_width(72.0);
                    button(ui);
                });
            };
            let game = self.game.clone();
            line(ui, t!("common.titanfall_2"), game.as_ref().map(|g| g.display().to_string()), &mut |ui| {
                last(ui, &mut |ui| {
                    if btn(Kind::Quiet, t!("more.open")).enabled(game.is_some()).clicked(ui) {
                        if let Some(g) = &game {
                            sys::open_folder(g);
                        }
                    }
                });
                if btn(Kind::Plain, t!("common.choose")).enabled(!self.busy()).clicked(ui) {
                    self.pick_folder();
                }
            });
            // On Linux, Steam is where the system has it, and the EA app is inside the game's Proton folder.
            for (name, key, found, exes) in [("Steam", "SteamExe", steam_exe(), &["steam.exe"][..]), ("EA App", "EaExe", ea_exe(), &["EADesktop.exe", "Origin.exe"][..])].into_iter().filter(|_| !sys::PROTON) {
                let chosen = saved_path(key).is_some();
                line(ui, name, found.map(|p| p.display().to_string()), &mut |ui| {
                    last(ui, &mut |ui| {
                        if chosen && btn(Kind::Quiet, t!("more.reset")).tip(t!("more.find_it_automatically_again")).clicked(ui) {
                            save_path(key, None);
                        }
                    });
                    if btn(Kind::Plain, t!("common.choose")).tip(t!("more.only_needed_if_its_installed")).clicked(ui) {
                        if let Some(p) = sys::pick_file(&t!("more.pick", exes = exes[0]), exes[0], "exe") {
                            if p.file_name().map(|n| exes.iter().any(|e| n.eq_ignore_ascii_case(e))).unwrap_or(false) {
                                save_path(key, Some(&p));
                                self.log(format!("{name}: {}", p.display()));
                                self.refresh();
                            } else {
                                let which = if let [a, b] = exes { t!("more.a_or_b", a, b) } else { exes[0].to_string() };
                                self.error(t!("more.thats_a_different_program"), t!("more.pick_in_the_folder_is", exes = which, name));
                            }
                        }
                    }
                });
            }
        });
    }

    fn northstar_tools(&mut self, ui: &mut egui::Ui) {
        let can = !self.busy() && self.game.is_some();
        panel(ui, |ui| {
            ui.label(heading("Northstar"));
            let latest = self.newest_northstar().cloned();
            ui.label(weak(match (&self.northstar, &latest) {
                (Some(h), Some(n)) if version_cmp(&n.version, h).is_gt() => t!("more.version_is_installed_and_is", have = h, version = n.version),
                (Some(h), Some(n)) if n.version == *h => t!("more.version_is_installed_the_newest", have = h),
                (Some(h), Some(n)) => t!("more.version_is_installed_a_test", have = h, version = n.version),
                (Some(h), None) => t!("more.version_is_installed", have = h),
                (None, Some(n)) => t!("more.not_installed_is_the_newest", version = n.version),
                (None, None) => t!("more.not_installed").into(),
            }));
            if let Some(Err(e)) = &self.northstars {
                ui.label(small(e));
            }
            ui.horizontal(|ui| {
                if let Some(n) = latest.clone() {
                    let (kind, text) = match self.northstar.as_deref().map(|h| version_cmp(&n.version, h)) {
                        None => (Kind::Primary, t!("more.install", version = n.version)),
                        Some(std::cmp::Ordering::Greater) => (Kind::Primary, t!("more.update_to", version = n.version)),
                        Some(std::cmp::Ordering::Less) => (Kind::Plain, t!("more.switch_to", version = n.version)),
                        Some(_) => (Kind::Plain, t!("common.repair").into()),
                    };
                    if btn(kind, &text).enabled(can).tip(t!("more.your_other_mods_partyup_and")).clicked(ui) {
                        self.get_northstar(n);
                    }
                }
                if btn(Kind::Quiet, t!("common.check_again")).icon(icon::REFRESH).enabled(!self.checking_northstar).clicked(ui) {
                    self.check_northstar();
                }
                if btn(Kind::Quiet, t!("more.other_versions")).icon(icon::HISTORY).clicked(ui) {
                    self.show_northstar_versions();
                }
                if btn(Kind::Quiet, t!("more.logs")).icon(icon::FOLDER).enabled(self.game.is_some()).clicked(ui) {
                    if let Some(r) = self.r2() {
                        sys::open_folder(&r.join("logs"));
                    }
                }
            });
        });
    }

    fn partyup_tools(&mut self, ui: &mut egui::Ui) {
        let can = !self.busy() && self.game.is_some();
        panel(ui, |ui| {
            ui.label(heading("PartyUp"));
            ui.label(weak(match (&self.build, &self.backup) {
                (Some(h), Some(b)) => t!("more.version_is_installed_and_is_kept_as_a_backup", have = h, b),
                (Some(h), None) => t!("more.version_is_installed_the_one", have = h),
                (None, Some(b)) => t!("more.not_installed_version_is_kept", b),
                (None, None) => t!("more.not_installed").into(),
            }));
            ui.horizontal(|ui| {
                if self.backup.is_some() && btn(Kind::Plain, t!("more.go_back_to_the_backup")).icon(icon::UNDO).enabled(can).clicked(ui) {
                    self.start(Action::Restore);
                }
                if btn(Kind::Plain, t!("more.install_from_a_zip_file")).enabled(can).tip(t!("more.for_offline_installs_a_partyup")).clicked(ui) {
                    if let Some(p) = sys::pick_file(t!("more.pick_a_partyup_package_zip"), t!("more.partyup_package"), "zip") {
                        self.start(Action::InstallZip(p));
                    }
                }
                if btn(Kind::Quiet, t!("common.open_folder")).icon(icon::FOLDER).enabled(self.installed.is_some()).clicked(ui) {
                    if let Some(p) = self.r2().and_then(|r| installed_packages(&r.join("packages")).into_iter().next()) {
                        sys::open_folder(&p);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if btn(Kind::Danger, t!("common.uninstall_partyup")).enabled(!self.busy()).clicked(ui) {
                    self.show_leave();
                }
                ui.label(weak(t!("more.or_put_titanfall_2_back")));
            });
        });
    }

    /// Linux: which Proton the game has, and the manager in Steam's library.
    fn linux_tools(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.proton.clone() else { return };
        let mut flip = None;
        panel(ui, |ui| {
            ui.label(heading("Linux"));
            let text = match (&p.tool, &p.ours) {
                _ if p.uses_ours() => t!("more.titanfall_2_uses_which_the", ours = p.ours.clone().unwrap_or_default()),
                (Some(tool), _) if p.picked() => t!("more.titanfall_2_uses_which_you", tool),
                _ => t!("more.titanfall_2_has_no_ge").into(),
            };
            ui.add(egui::Label::new(weak(text)).wrap());
            if !steam::library_works() {
                return;
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if switch(ui, self.in_library, !self.busy(), t!("more.partyup_manager_in_steams_library")).clicked() {
                    flip = Some(!self.in_library);
                }
                ui.label(strong(t!("more.partyup_manager_in_steams_library")));
            });
            ui.add(egui::Label::new(weak(t!("more.with_its_own_pictures_so"))).wrap());
        });
        if let Some(on) = flip {
            self.ask_restart(Action::Library(on), t!("more.steam_only_changes_its_library"));
        }
    }

    fn manager_tools(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.label(heading(t!("common.partyup_manager_2")));
            ui.label(weak(match store() {
                Some(store) => t!("more.this_is_version_its_updates", version = MANAGER_VERSION, store),
                None => t!("more.this_is_version_it_updates", version = MANAGER_VERSION),
            }));
            ui.add_space(2.0);
            egui::Grid::new("manager_choices").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                if store().is_none() {
                    ui.label(strong(t!("more.manager_updates")));
                    if choices(ui, &mut self.manager_track, &[("stable".into(), t!("more.stable").into()), ("testing".into(), t!("more.testing").into())]) {
                        save_manager_track(&self.manager_track);
                    }
                    ui.end_row();
                }
                ui.label(strong(t!("more.large_layout")));
                self.large_choice(ui);
                ui.end_row();
                ui.label(strong(t!("more.streamer_mode")));
                let mut streamer = self.streamer;
                if choices(ui, &mut streamer, &[(false, t!("common.off").into()), (true, t!("more.hide_friends_names").into())]) {
                    self.set_streamer(streamer);
                }
                ui.end_row();
                ui.label(strong(t!("more.when_the_game_starts")));
                if choices(ui, &mut self.minimize, &[(false, t!("more.stay_open").into()), (true, t!("more.minimize").into())]) {
                    sys::set_setting("WhenPlaying", if self.minimize { "minimize" } else { "" });
                }
                ui.end_row();
            });
            ui.label(weak(t!("more.partyup_in_the_game_has")));
            ui.add(egui::Label::new(weak(t!("more.partyup_is_a_free_fan"))).wrap());
            if btn(Kind::Quiet, t!("more.licenses")).flush().clicked(ui) {
                self.error(t!("more.licenses"), concat!(include_str!("../../THIRD-PARTY.txt"), "\n", include_str!("../../THIRD-PARTY-RUST.txt")));
            }
        });
    }

    // ------------------------------------------------------------ Labs & Bug Reports

    pub(super) fn labs_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, t!("common.labs_bug_reports"), "", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            panel(ui, |ui| {
                ui.label(heading(t!("more.bug_report")));
                ui.label(t!("more.puts_a_zip_on_your"));
                ui.label(weak(t!("more.nothing_is_uploaded_send_the")));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if btn(Kind::Primary, t!("more.make_a_bug_report")).icon(icon::BUG).size(46.0, 17.0).enabled(!self.busy() && self.game.is_some()).clicked(ui) {
                        let (r2, installed) = (self.r2().unwrap_or_default(), self.build.clone());
                        self.spawn_job(t!("more.making_the_bug_report"), false, move |_| {
                            let path = make_bug_report(&r2, installed.as_deref())?;
                            Ok(Outcome { title: t!("more.bug_report_saved").into(), text: t!("more.its_on_your_desktop", file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), then: Then::Reveal(path), ..Default::default() })
                        });
                    }
                    if btn(Kind::Quiet, t!("more.github_issues")).icon(icon::LINK).clicked(ui) {
                        sys::open_url(ISSUES_PAGE);
                    }
                });
            });
            ui.add_space(8.0);
            panel(ui, |ui| {
                ui.label(heading(t!("more.labs")));
                if !self.on_labs() {
                    ui.label(weak(t!("more.labs_builds_are_invited_playtests")));
                    return;
                }
                ui.label(t!("more.youre_on_a_labs_playtest"));
                ui.label(weak(t!("more.you_can_go_back_whenever")));
                let ch = self.channels();
                ui.horizontal(|ui| {
                    let can = !self.busy() && self.game.is_some();
                    for (channel, name, r) in [("stable", t!("more.stable"), ch.as_ref().and_then(|c| c.stable.clone())), ("alpha", t!("more.alpha"), ch.as_ref().and_then(|c| c.alpha.clone()))] {
                        if let Some(r) = r {
                            if btn(Kind::Plain, &t!("more.go_to", name, r = r.label)).enabled(can).clicked(ui) {
                                self.channel = channel.into();
                                save_channel_choice(&self.channel);
                                self.start(Action::InstallRelease(r));
                            }
                        }
                    }
                });
            });
        });
    }
}

/// Tools: what goes on a controller's buttons, and Steam's page for it.
fn controller_layouts(ui: &mut egui::Ui) {
    panel(ui, |ui| {
        ui.label(heading(t!("more.controller_layouts")));
        ui.label(weak(t!("more.steam_can_put_partyup_on")));
        ui.add_space(2.0);
        egui::Grid::new("layouts").num_columns(3).spacing([24.0, 6.0]).show(ui, |ui| {
            for (button, what, key) in button_list() {
                ui.label(strong(button));
                ui.label(what);
                ui.label(weak(if key.is_empty() { String::new() } else { t!("more.key", key) }));
                ui.end_row();
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            for (name, id) in layouts() {
                if let Some(id) = id {
                    if btn(Kind::Plain, name).icon(icon::GAMEPAD).tip(t!("more.opens_this_layout_in_steam")).clicked(ui) {
                        sys::open_url(&format!("steam://controllerconfig/{}/{id}", TF2_APPID));
                    }
                }
            }
            if btn(Kind::Quiet, t!("more.open_controller_settings")).icon(icon::GAMEPAD).flush().tip(t!("more.steams_own_page_for_titanfall")).clicked(ui) {
                sys::open_url(&format!("steam://controllerconfig/{}", TF2_APPID));
            }
        });
    });
}