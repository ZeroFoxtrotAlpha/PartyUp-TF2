//! The PC check: how many can play on this PC in split screen, and why not more. The game finds that out with
//! the same code (plugin/src/pc.rs), so both always say the same. Nothing is sent anywhere. No UI here.
//!
//! A broken graphics driver can take the program that asks it down with it, so that part runs in a
//! separate, short-lived copy of the manager (`/pc`).

use crate::pc::{self, Pc, Room, Used};
use crate::prefix::Prefix;
use crate::sys;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Check {
    pub pc: Pc,
    pub room: Room,
    /// What split screen really needed the last time it was played here.
    pub used: Option<Used>,
    /// Width, height, and pictures a second.
    pub screen: Option<[u32; 3]>,
    pub processor: String,
    /// What's free on the game's drive.
    pub free: Option<u64>,
}

/// With less than this, updates and even the game's own files get into trouble.
pub const LITTLE: u64 = 5 << 30;

impl Check {
    pub fn little_space(&self) -> bool {
        self.free.is_some_and(|f| f < LITTLE)
    }
}

/// Everything about this PC. It takes a moment.
pub fn look(game: Option<&Path>) -> Check {
    let mut pc = pc::basics();
    let card = sys::ask_own("/pc", Duration::from_secs(20)).and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(v) = &card {
        let text = |name: &str| v[name].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).collect::<String>();
        (pc.card, pc.driver) = (text("card"), text("driver"));
        (pc.graphics, pc.shared) = (v["graphics"].as_u64().unwrap_or(0) as u32, v["shared"] == true);
    }
    let folder = game.and_then(Prefix::of).map(|p| p.roaming_data()).or_else(|| sys::roaming_data().filter(|_| !sys::PROTON));
    let used = folder.and_then(|d| Used::read(&d.join("PartyUp").join(pc::USED_FILE))).map(|u| if sys::PROTON { from_proton(u, &pc) } else { u });
    let room = pc.room(used.as_ref());
    let used = used.filter(|u| u.pc == pc.mark());
    Check { pc, room, used, screen: sys::screen(), processor: sys::processor(), free: game.and_then(sys::free_space) }
}

/// Proton can give the graphics card another name. If the rest is the same, it's this PC.
fn from_proton(mut used: Used, pc: &Pc) -> Used {
    let mark = pc.mark();
    let rest = |m: &str| m.rsplitn(3, '|').take(2).map(str::to_string).collect::<Vec<_>>();
    if rest(&used.pc) == rest(&mark) {
        used.pc = mark;
    }
    used
}

/// The `/pc` side. It prints what the graphics card says about itself.
pub fn child_main() -> i32 {
    let pc = pc::look();
    println!("{}", json!({ "card": pc.card, "driver": pc.driver, "graphics": pc.graphics, "shared": pc.shared }));
    pc.card.is_empty() as i32
}

/// PartyUp was never made for this processor. Then the manager says so, and changes nothing.
pub fn unsupported() -> bool {
    pc::device() == pc::Kind::Arm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protons_name_for_the_card_doesnt_matter() {
        let pc = Pc { card: "AMD Radeon (RADV)".into(), graphics: 8192, memory: 15400, cores: 6, ..Default::default() };
        let used = |pc: &str| Used { pc: pc.into(), fine: 3, ..Default::default() };
        let theirs = pc.mark().replace("AMD Radeon (RADV)", "Another Name");
        assert_eq!(from_proton(used(&theirs), &pc).pc, pc.mark());
        assert_ne!(from_proton(used("AMD Radeon (RADV)|32|60|6"), &pc).pc, pc.mark(), "more memory: it starts over");
    }
}