//! Fix Problems: one button for everything that can go wrong by itself. It looks at all of it, puts right what
//! isn't, and says what that was.

use super::*;
use crate::repair;
use crate::swap;

/// The download, or None if it can't be reached right now. The rest is looked at either way.
fn unless_offline(r: Result<Vec<u8>, String>) -> Result<Option<Vec<u8>>, String> {
    match r {
        Err(e) if e == cancelled() => Err(e),
        r => Ok(r.ok()),
    }
}

/// What's known already when the button is pressed.
#[derive(Clone)]
pub struct Fix {
    northstars: Vec<NorthstarRelease>,
    releases: Vec<Release>,
    needs: Needs,
    halfway: bool,
}

impl App {
    pub(super) fn fix_problems(&mut self) {
        let needs = self.needs();
        let restart = !needs.steam.is_empty();
        let halfway = self.halfway.is_some() || self.game.as_deref().is_some_and(an_install_stopped);
        let fix = Action::Fix(Box::new(Fix { northstars: self.northstars.clone().and_then(Result::ok).unwrap_or_default(), releases: self.releases.clone().and_then(Result::ok).unwrap_or_default(), needs, halfway }));
        if restart {
            self.ask_restart(fix, t!("home.steam_only_takes_its_new"));
        } else {
            self.start(fix);
        }
    }
}

pub fn run(w: &Worker, f: Fix, game: &Path, place: &Place) -> Result<Outcome, String> {
    let r2 = &place.r2;
    let (mut fixed, mut open) = (Vec::<String>::new(), Vec::<String>::new());
    w.step(t!("fix.looking_for_problems"));
    finish_installs(game)?;
    if f.halfway {
        fixed.push(t!("fix.an_install_that_stopped_is").into());
    }
    #[cfg(windows)]
    if crate::own::missing() {
        crate::own::repair();
        fixed.push(t!("fix.the_manager_is_in_the").into());
    }

    // Northstar, compared with the download it came from.
    let was = repair::northstar_that_was(game);
    let works = northstar_version(game).is_some();
    let release = f.northstars.iter().find(|n| Some(&n.version) == was.as_ref()).or_else(|| f.needs.northstar.as_ref().or(newest_northstar(&f.northstars)).filter(|_| !works));
    let data = release.map(|n| unless_offline(download_northstar(n, &mut w.download(&t!("common.northstar", version = n.version))))).transpose()?.flatten();
    if let Some(data) = data {
        w.step(t!("fix.looking_at_northstars_files"));
        let bad = damaged_northstar(game, &data)?;
        if bad > 0 || !works {
            mend_northstar(game, &data)?;
            fixed.push(files(bad, "Northstar"));
        }
    } else if !works || release.is_some() || f.northstars.is_empty() {
        open.push(t!("fix.northstars_files_couldnt_be_compared").into());
    }

    // PartyUp the same way.
    let label = installed_label(r2).or_else(saved_label);
    let works = installed_version(r2).is_some();
    let release = f.releases.iter().filter(|r| !r.is_manager).find(|r| Some(&r.label) == label.as_ref()).or(f.needs.partyup.as_ref().filter(|_| !works));
    let mut now = None;
    let data = release.map(|r| unless_offline(download(r, &mut w.download(&t!("common.partyup_3", r = r.label))))).transpose()?.flatten();
    if let Some((r, data)) = release.zip(data) {
        w.step(t!("fix.looking_at_partyups_files"));
        let bad = repair::damaged_partyup(r2, &data)?;
        if bad > 0 || !works {
            repair_zip(r2, &data)?;
            fixed.push(files(bad, "PartyUp"));
            now = Some(r.label.clone());
        }
    } else if !works || release.is_some() || f.releases.is_empty() {
        open.push(t!("fix.partyups_files_couldnt_be_compared").into());
    }

    let strays = stray_copies(r2);
    if strays.iter().filter(|p| std::fs::remove_dir_all(p).is_ok()).count() > 0 {
        fixed.push(t!("fix.an_old_copy_of_partyup").into());
    }
    if crate::leave::split_screen_leftovers(game) {
        fixed.push(t!("fix.what_split_screen_left_behind").into());
    }
    if let Some(ge) = f.needs.proton.filter(|_| f.needs.steam.contains(&steam::Change::Proton(true))) {
        w.launch(|p| proton::get(&ge, p, &mut w.download(t!("home.the_part_for_linux"))))?;
    }
    if !f.needs.steam.is_empty() {
        if let Some(l) = &now {
            save_label(l);
        }
        start::set_up(w, &f.needs.steam)?;
        fixed.push(t!("fix.steam_has_the_settings_that").into());
    }
    let title = match (fixed.is_empty(), open.is_empty()) {
        (false, _) => t!("fix.problems_fixed"),
        (true, true) => t!("fix.no_problems_found"),
        (true, false) => t!("fix.not_everything_was_checked"),
    };
    let text = if fixed.is_empty() && open.is_empty() { t!("fix.everything_is_the_way_it").to_string() } else { fixed.into_iter().chain(open).collect::<Vec<_>>().join("\n") };
    Ok(Outcome { title: title.into(), text, label: now, then: Then::Say, ..Default::default() })
}

fn files(count: usize, of: &str) -> String {
    match count {
        0 | 1 => t!("fix.a_file_of_was_missing", of),
        n => t!("fix.files_of_were_missing_or", n, of),
    }
}

/// An install or an uninstall was cut off, and left its working folder.
fn an_install_stopped(game: &Path) -> bool {
    swap::cut_off(game, crate::leave::STAGING) || swap::cut_off(game, crate::northstar::STAGING) || swap::cut_off(&game.join("R2Northstar"), crate::core::STAGING)
}
