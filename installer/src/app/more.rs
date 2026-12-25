//! Network, Tools, and Labs & Bug Reports.

use super::*;

/// The widest these pages get.
const PAGE: f32 = 900.0;

impl App {
    // ------------------------------------------------------------ Network

    pub(super) fn network_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Network", "Private matches run through the Steam relay, so there are no ports to open. This checks that Steam and its relay can be reached from here.", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            ui.horizontal(|ui| {
                // The first check starts by itself.
                if btn(Kind::Plain, if self.checking_net { "Checking..." } else { "Check Again" }).icon(icon::ACTIVITY).enabled(!self.checking_net).clicked(ui) || !self.net_asked {
                    self.check_network();
                }
                if let Some(n) = &self.net {
                    if btn(Kind::Quiet, "Copy the Result").icon(icon::COPY).clicked(ui) {
                        ui.ctx().copy_text(n.lines().join("\n"));
                        self.log("Network check copied to the clipboard.");
                        self.toast("Copied", "", true, None);
                    }
                }
            });
            ui.add_space(8.0);
            if let Some(n) = &self.net {
                panel(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.label(glyph(if n.good { icon::OK } else { icon::WARN }, 24.0, if n.good { GOOD } else { STAR }));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(if n.good { "You're Good to Go" } else { "Something Needs Attention" }).font(display(19.0)));
                            ui.add(egui::Label::new(&n.verdict).wrap());
                        });
                    });
                });
                panel(ui, |ui| {
                    egui::Grid::new("net").num_columns(3).min_col_width(0.0).spacing([14.0, 12.0]).show(ui, |ui| {
                        for (what, how, fine) in &n.items {
                            ui.label(glyph(if *fine { icon::OK } else { icon::FAIL }, 16.0, if *fine { GOOD } else { BAD }));
                            ui.label(strong(what));
                            ui.label(weak(channel_title(how)));
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(2.0);
                ui.label(small("In the game, Network Check on the Party page (under Help and Tools, or /p netcheck) tests the relay itself."));
            }
            if self.firewall == Some(true) {
                ui.add_space(8.0);
                panel(ui, |ui| {
                    ui.label(strong("Old Firewall Rule"));
                    ui.label(weak("The 1.5 Labs builds added a rule for UDP 37015. PartyUp doesn't use it any more."));
                    if btn(Kind::Plain, "Remove It").tip("Windows asks for admin permission.").clicked(ui) {
                        remove_firewall_rule();
                        self.log("Asked Windows to remove the old firewall rule (approve the admin prompt).");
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
        page_title(ui, "Tools", "", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            ui.spacing_mut().item_spacing.y = 8.0;
            self.folders(ui);
            self.northstar_tools(ui);
            self.partyup_tools(ui);
            self.manager_tools(ui);
            ui.add_space(18.0);
        });
    }

    fn folders(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.label(heading("Folders"));
            let line = |ui: &mut egui::Ui, name: &str, path: Option<String>, buttons: &mut dyn FnMut(&mut egui::Ui)| {
                ui.horizontal(|ui| {
                    ui.set_height(34.0);
                    ui.allocate_ui_with_layout(vec2(92.0, 34.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(92.0);
                        ui.label(strong(name));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        buttons(ui);
                        let (text, color) = path.as_deref().map(|p| (p, MIST)).unwrap_or(("Not found", STAR));
                        theme::line(ui, ui.available_width(), text, body(14.5), color);
                    });
                });
            };
            // Always as wide, so the Choose buttons line up.
            let last = |ui: &mut egui::Ui, button: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(vec2(72.0, 34.0), Layout::right_to_left(Align::Center), |ui| {
                    ui.set_min_width(72.0);
                    button(ui);
                });
            };
            let game = self.game.clone();
            line(ui, "Titanfall 2", game.as_ref().map(|g| g.display().to_string()), &mut |ui| {
                last(ui, &mut |ui| {
                    if btn(Kind::Quiet, "Open").enabled(game.is_some()).clicked(ui) {
                        if let Some(g) = &game {
                            sys::open_folder(g);
                        }
                    }
                });
                if btn(Kind::Plain, "Choose").enabled(!self.busy()).clicked(ui) {
                    self.pick_folder();
                }
            });
            for (name, key, found, exes) in [("Steam", "SteamExe", steam_exe(), &["steam.exe"][..]), ("EA App", "EaExe", ea_exe(), &["EADesktop.exe", "Origin.exe"][..])] {
                let chosen = saved_path(key).is_some();
                line(ui, name, found.map(|p| p.display().to_string()), &mut |ui| {
                    last(ui, &mut |ui| {
                        if chosen && btn(Kind::Quiet, "Reset").tip("Find it automatically again.").clicked(ui) {
                            save_path(key, None);
                        }
                    });
                    if btn(Kind::Plain, "Choose").tip("Only needed if it's installed somewhere the manager can't find.").clicked(ui) {
                        if let Some(p) = sys::pick_file(&format!("Pick {}", exes[0]), exes[0], "exe") {
                            if p.file_name().map(|n| exes.iter().any(|e| n.eq_ignore_ascii_case(e))).unwrap_or(false) {
                                save_path(key, Some(&p));
                                self.log(format!("{name}: {}", p.display()));
                                self.refresh();
                            } else {
                                self.error("That's a Different Program", format!("Pick {}, in the folder {name} is installed in.", exes.join(" or ")));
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
            let latest = self.ns_latest.as_ref().and_then(|r| r.as_ref().ok()).cloned();
            ui.label(weak(match (&self.northstar, &latest) {
                (Some(h), Some(n)) if version_cmp(&n.version, h).is_gt() => format!("Version {h} is installed, and {} is out.", n.version),
                (Some(h), Some(_)) => format!("Version {h} is installed, the newest there is."),
                (Some(h), None) => format!("Version {h} is installed."),
                (None, Some(n)) => format!("Not installed. {} is the newest.", n.version),
                (None, None) => "Not installed.".into(),
            }));
            if let Some(Err(e)) = &self.ns_latest {
                ui.label(small(e));
            }
            ui.horizontal(|ui| {
                if let Some(n) = latest.clone() {
                    let (kind, text) = match self.northstar.as_deref().map(|h| version_cmp(&n.version, h)) {
                        None => (Kind::Primary, format!("Install {}", n.version)),
                        Some(std::cmp::Ordering::Greater) => (Kind::Primary, format!("Update to {}", n.version)),
                        Some(std::cmp::Ordering::Less) => (Kind::Plain, format!("Switch to {}", n.version)),
                        Some(_) => (Kind::Plain, "Repair".into()),
                    };
                    if btn(kind, &text).enabled(can).tip("Your other mods, PartyUp and launch options are kept.").clicked(ui) {
                        self.start(Action::InstallNorthstar(n));
                    }
                }
                if btn(Kind::Quiet, "Check Again").icon(icon::REFRESH).enabled(!self.checking_northstar).clicked(ui) {
                    self.check_northstar();
                }
                if btn(Kind::Quiet, "Release Notes").icon(icon::LINK).clicked(ui) {
                    sys::open_url(NORTHSTAR_RELEASES_PAGE);
                }
                if btn(Kind::Quiet, "Logs").icon(icon::FOLDER).enabled(self.game.is_some()).clicked(ui) {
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
                (Some(h), Some(b)) => format!("Version {h} is installed, and {b} is kept as a backup."),
                (Some(h), None) => format!("Version {h} is installed. The one before is kept each time you update."),
                (None, Some(b)) => format!("Not installed. Version {b} is kept as a backup."),
                (None, None) => "Not installed.".into(),
            }));
            ui.horizontal(|ui| {
                if self.backup.is_some() && btn(Kind::Plain, "Go Back to the Backup").icon(icon::UNDO).enabled(can).clicked(ui) {
                    self.start(Action::Restore);
                }
                if btn(Kind::Plain, "Install from a Zip File").enabled(can).tip("For offline installs: a PartyUp zip from GitHub or Thunderstore.").clicked(ui) {
                    if let Some(p) = sys::pick_file("Pick a PartyUp package zip", "PartyUp package", "zip") {
                        self.start(Action::InstallZip(p));
                    }
                }
                if btn(Kind::Quiet, "Open Folder").icon(icon::FOLDER).enabled(self.installed.is_some()).clicked(ui) {
                    if let Some(p) = self.r2().and_then(|r| installed_packages(&r.join("packages")).into_iter().next()) {
                        sys::open_folder(&p);
                    }
                }
            });
            if self.installed.is_some() || self.strays > 0 {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if btn(Kind::Danger, "Uninstall PartyUp").enabled(can).clicked(ui) {
                        self.modal = Some(Modal::ConfirmUninstall);
                    }
                    if switch(ui, self.remove_settings, true, "Also remove my settings").clicked() {
                        self.remove_settings = !self.remove_settings;
                    }
                    ui.label(weak("Also remove my settings, favorites and recent players"));
                });
            }
        });
    }

    fn manager_tools(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.label(heading("PartyUp Manager"));
            ui.label(weak(format!("This is version {MANAGER_VERSION}. It updates itself from GitHub.")));
            ui.add_space(2.0);
            egui::Grid::new("manager_choices").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                ui.label(strong("Manager Updates"));
                if choices(ui, &mut self.manager_track, &[("stable".into(), "Stable".into()), ("testing".into(), "Testing".into())]) {
                    save_manager_track(&self.manager_track);
                }
                ui.end_row();
                ui.label(strong("When the Game Starts"));
                if choices(ui, &mut self.minimize, &[(false, "Stay Open".into()), (true, "Minimize".into())]) {
                    sys::set_setting("WhenPlaying", if self.minimize { "minimize" } else { "" });
                }
                ui.end_row();
            });
        });
    }

    // ------------------------------------------------------------ Labs & Bug Reports

    pub(super) fn labs_page(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Labs & Bug Reports", "", |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(PAGE));
            panel(ui, |ui| {
                ui.label(heading("Bug Report"));
                ui.label("Puts a zip on your desktop with your two newest Northstar logs, your mod list, versions and a network check. The logs include your Steam name.");
                ui.label(weak("Nothing is uploaded. Send the zip to PartyUp's developer on Discord or in a GitHub issue, with a line on what you were doing."));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if btn(Kind::Primary, "Make a Bug Report").icon(icon::BUG).size(46.0, 17.0).enabled(!self.busy() && self.game.is_some()).clicked(ui) {
                        let (root, installed) = (self.place.as_ref().map(|p| p.root()).unwrap_or_default(), self.build.clone());
                        self.spawn_job("Making the bug report", false, move |_| {
                            let path = make_bug_report(&root, installed.as_deref())?;
                            Ok(Outcome { title: "Bug Report Saved".into(), text: format!("It's on your desktop: {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), then: Then::Reveal(path), ..Default::default() })
                        });
                    }
                    if btn(Kind::Quiet, "GitHub Issues").icon(icon::LINK).clicked(ui) {
                        sys::open_url(ISSUES_PAGE);
                    }
                });
            });
            ui.add_space(8.0);
            panel(ui, |ui| {
                ui.label(heading("Labs"));
                if !self.on_labs() {
                    ui.label(weak("Labs builds are invited playtests of something experimental. If you've been invited, pick Labs on Versions."));
                    return;
                }
                ui.label("You're on a Labs playtest. Thanks for testing!");
                ui.label(weak("You can go back whenever you like. Your settings are kept."));
                let ch = self.channels();
                ui.horizontal(|ui| {
                    let can = !self.busy() && self.game.is_some();
                    for (name, r) in [("Stable", ch.as_ref().and_then(|c| c.stable.clone())), ("Alpha", ch.as_ref().and_then(|c| c.alpha.clone()))] {
                        if let Some(r) = r {
                            if btn(Kind::Plain, &format!("Go to {name} {}", r.label)).enabled(can).clicked(ui) {
                                self.channel = name.to_lowercase();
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
