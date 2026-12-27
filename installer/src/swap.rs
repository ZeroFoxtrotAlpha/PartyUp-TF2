//! Puts new files where the old ones were, all of them or none.
//!
//! What's new is unpacked into a folder of its own first, on the same drive. After that it's only
//! a list of renames, and the list is written down before the first one. If one of them can't be
//! done, because a file is still in use for example, they're all undone. If the PC goes off
//! halfway, or undoing isn't possible either, the folder and its list stay until `repair` can
//! finish it. Old files are only deleted once everything is in its place.

use crate::core::denied;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PLAN: &str = "plan.json";

/// Part of every error that leaves files in between two versions. The others changed nothing.
fn half() -> &'static str {
    t!("swap.the_manager_finishes_this_by")
}

/// An error for the window: says what happened to the files.
pub fn explain(e: String) -> String {
    if halfway(&e) { e } else { t!("swap.nothing_was_changed_and_what", e) }
}

pub fn halfway(e: &str) -> bool {
    e.contains(half())
}

pub struct Swap {
    /// Everything is named from here.
    root: PathBuf,
    /// The working folder in it.
    dir: String,
    moves: Vec<(String, String)>,
    aside: usize,
    done: bool,
}

impl Swap {
    /// Finishes one that was cut off, then starts with an empty folder. If that one can't be
    /// finished yet, its files stay and there's no new one.
    pub fn new(root: &Path, dir: &str) -> Result<Swap, String> {
        repair(root, dir)?;
        let (work, new) = (root.join(dir), root.join(dir).join("new"));
        // Leftovers in there would be installed as well, so a virus scanner gets a second to let go of them.
        for _ in 0..10 {
            if fs::remove_dir_all(&work).is_ok() || !there(&new) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        fs::create_dir_all(&work).and_then(|_| fs::create_dir(&new)).map_err(|e| denied(&new, e))?;
        Ok(Swap { root: root.to_path_buf(), dir: dir.into(), moves: Vec::new(), aside: 0, done: false })
    }

    /// Where to put something new before it's moved into place.
    pub fn fresh(&self, name: &str) -> PathBuf {
        let new = self.root.join(&self.dir).join("new");
        new.join(as_it_is(&new, name))
    }

    /// Moves a file or folder that's there already.
    pub fn rename(&mut self, from: &str, to: &str) {
        self.moves.push((from.into(), to.into()));
    }

    /// Takes something away. It's deleted once everything else is in place.
    pub fn remove(&mut self, what: &str) {
        let what = as_it_is(&self.root, what);
        if fs::symlink_metadata(self.root.join(&what)).is_ok() {
            let to = format!("{}/was/{}", self.dir, self.aside);
            self.aside += 1;
            self.rename(&what, &to);
        }
    }

    /// Moves something from the new folder into place, instead of what was there.
    pub fn put(&mut self, name: &str, to: &str) {
        let from = as_it_is(&self.root.join(&self.dir).join("new"), name);
        let to = as_it_is(&self.root, if name == to { &from } else { to });
        self.remove(&to);
        self.rename(&format!("{}/new/{from}", self.dir), &to);
    }

    /// Does it. After an error, everything is the way it was, unless it's `halfway`.
    pub fn commit(mut self) -> Result<(), String> {
        self.done = true;
        let work = self.root.join(&self.dir);
        if let Err(e) = write_plan(&work, &self.moves) {
            clear(&work);
            return Err(e);
        }
        for (i, m) in self.moves.iter().enumerate() {
            if let Err(e) = patient(&self.root, m) {
                undo(&self.root, &self.moves[..i], patient).map_err(|_| format!("{e}\n\n{}", half()))?;
                clear(&work);
                return Err(e);
            }
        }
        clear(&work);
        Ok(())
    }
}

impl Drop for Swap {
    /// Given up on before it began: only the new files go.
    fn drop(&mut self) {
        if !self.done {
            clear(&self.root.join(&self.dir));
        }
    }
}

fn write_plan(work: &Path, moves: &[(String, String)]) -> Result<(), String> {
    let (plan, tmp) = (work.join(PLAN), work.join("plan.tmp"));
    let text = serde_json::to_vec(moves).map_err(|e| e.to_string())?;
    fs::File::create(&tmp).and_then(|mut f| f.write_all(&text).and_then(|_| f.sync_all())).map_err(|e| denied(&tmp, e))?;
    fs::rename(&tmp, &plan).map_err(|e| denied(&plan, e))
}

fn step(root: &Path, (from, to): &(String, String)) -> Result<(), String> {
    let (from, to) = (root.join(from), root.join(to));
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| denied(parent, e))?;
    }
    fs::rename(&from, &to).map_err(|e| denied(if fs::symlink_metadata(&to).is_ok() { &to } else { &from }, e))
}

/// A name the way it's written in this folder. On Linux "Mods" and "mods" are two folders, and the game
/// only finds one of them. What isn't there keeps its name.
pub fn as_it_is(root: &Path, name: &str) -> String {
    if cfg!(windows) {
        return name.into();
    }
    let (mut at, mut out, mut missing) = (root.to_path_buf(), Vec::new(), false);
    for part in name.split('/') {
        let mut real = part.to_string();
        if !missing && !there(&at.join(part)) {
            let other = fs::read_dir(&at).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.to_lowercase() == part.to_lowercase());
            missing = other.is_none();
            real = other.unwrap_or(real);
        }
        at.push(&real);
        out.push(real);
    }
    out.join("/")
}

/// The same, but a virus scanner or the game closing gets a second to let go of the file.
fn patient(root: &Path, m: &(String, String)) -> Result<(), String> {
    let mut result = step(root, m);
    for _ in 0..10 {
        if result.is_ok() || !there(&root.join(&m.0)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        result = step(root, m);
    }
    result
}

fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The last one first. Stops at one that can't be undone, so what's left is the same as after a swap
/// that was cut off there.
fn undo(root: &Path, moves: &[(String, String)], step: fn(&Path, &(String, String)) -> Result<(), String>) -> Result<(), String> {
    moves.iter().rev().try_for_each(|(from, to)| step(root, &(to.clone(), from.clone())))
}

/// The list goes first: without it, the rest is only leftovers. If it can't go, everything stays
/// until next time.
fn clear(work: &Path) {
    let plan = work.join(PLAN);
    if fs::remove_file(&plan).is_ok() || !there(&plan) {
        let _ = fs::remove_dir_all(work);
    }
}

/// How many of the renames were done before it was cut off. After the last one that was, its file is
/// in the new place and not in the old one, and going back from there, every file is where it was put.
fn done_before(root: &Path, moves: &[(String, String)]) -> usize {
    let fits = |k: &usize| {
        let mut now: HashMap<&str, bool> = HashMap::new();
        !there(&root.join(&moves[k - 1].0))
            && moves[..*k].iter().rev().all(|(from, to)| {
                let was = now.get(to.as_str()).copied().unwrap_or_else(|| there(&root.join(to)));
                now.extend([(to.as_str(), false), (from.as_str(), true)]);
                was
            })
    };
    (1..=moves.len()).rev().find(fits).unwrap_or(0)
}

/// A swap was cut off here.
pub fn cut_off(root: &Path, dir: &str) -> bool {
    root.join(dir).is_dir()
}

/// Finishes a swap that was cut off, or undoes it if that can't be done. An error means that it's still
/// halfway, and that nothing was lost. Without a list, nothing had been changed yet, and only the
/// leftovers go.
pub fn repair(root: &Path, dir: &str) -> Result<(), String> {
    let work = root.join(dir);
    let plan = work.join(PLAN);
    let text = match fs::read(&plan) {
        Ok(t) => t,
        Err(e) if there(&plan) => return Err(format!("{}\n\n{}", denied(&plan, e), half())),
        Err(_) => {
            if work.is_dir() {
                clear(&work);
            }
            return Ok(());
        }
    };
    let Ok(moves) = serde_json::from_slice::<Vec<(String, String)>>(&text) else { return set_aside(&work) };
    for i in done_before(root, &moves)..moves.len() {
        if let Err(e) = step(root, &moves[i]) {
            undo(root, &moves[..i], step).map_err(|_| t!("swap.an_earlier_install_is_still", e, half = half()))?;
            // Something that isn't back in its place, because somebody else changed things meanwhile.
            if moves.iter().any(|(_, to)| to.starts_with(dir) && there(&root.join(to))) {
                return set_aside(&work);
            }
            break;
        }
    }
    clear(&work);
    Ok(())
}

/// Nobody knows where these files belong any more, so they're kept, out of the way.
fn set_aside(work: &Path) -> Result<(), String> {
    let mut name = work.file_name().unwrap_or_default().to_os_string();
    name.push(format!("-kept-{}", crate::sys::unix_time()));
    fs::rename(work, work.with_file_name(name)).map_err(|e| format!("{}\n\n{}", denied(work, e), half()))
}
