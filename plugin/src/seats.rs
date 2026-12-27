//! Who sits next to each member, as the party sees it (helper only).
//!
//! Players on a couch aren't on Steam. They play on a member's PC, each with a hidden copy of the game
//! (split/), and come into matches through that member's connection. So every member writes who's next to
//! them into their lobby data, "2:Name|3:Name", and everybody can show and count them.

use crate::net::SEATS;

/// The member data that says who's there.
pub const KEY: &str = "couch";
const NAME_LEN: usize = 32;

/// Somebody next to us: their place on the couch counts from 2, because we're player one.
#[derive(Clone, PartialEq, Debug)]
pub struct Guest {
    pub player: usize,
    pub name: String,
}

fn clean(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && *c != '|').take(NAME_LEN).collect::<String>().trim().to_string()
}

pub fn write(guests: &[Guest]) -> String {
    guests.iter().map(|g| format!("{}:{}", g.player, g.name)).collect::<Vec<_>>().join("|")
}

/// From another PC, so it's only believed as far as it makes sense.
pub fn read(text: &str) -> Vec<Guest> {
    let mut all: Vec<Guest> = Vec::new();
    for one in text.split('|').take(SEATS) {
        let Some((player, name)) = one.split_once(':') else { continue };
        let (Ok(player), name) = (player.parse(), clean(name)) else { continue };
        if (2..=SEATS).contains(&player) && !name.is_empty() && !all.iter().any(|g| g.player == player) {
            all.push(Guest { player, name });
        }
    }
    all.sort_by_key(|g| g.player);
    all
}

/// What the game says about one place: `<player> <code> <name>|<loadouts>`, or `<player>` when it's empty.
pub fn from_game(text: &str) -> Option<(usize, Option<(&str, String, &str)>)> {
    let (player, rest) = text.split_once(' ').unwrap_or((text, ""));
    let player = player.parse().ok().filter(|p| (2..=SEATS).contains(p))?;
    if rest.is_empty() {
        return Some((player, None));
    }
    let (code, rest) = rest.split_once(' ')?;
    let (name, loadouts) = rest.split_once('|')?;
    Some((player, Some((code, clean(name), loadouts))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_couch_reads_the_same_everywhere() {
        let couch = vec![Guest { player: 2, name: "Alex (2)".into() }, Guest { player: 4, name: "Sam: the 2nd".into() }];
        assert_eq!(write(&couch), "2:Alex (2)|4:Sam: the 2nd");
        assert_eq!(read(&write(&couch)), couch);
        assert_eq!(read(""), []);
    }

    #[test]
    fn nonsense_from_another_pc_is_nobody() {
        for bad in ["1:Me", "5:Too many", "2:", "2", "x:Name", "2: \u{1}", ":", "|||"] {
            assert_eq!(read(bad), [], "{bad}");
        }
        assert_eq!(read("2:A|2:B|3:C|4:D|2:E").len(), 3, "one for each place, and no more places than there are");
        assert_eq!(read(&format!("2:{}", "x".repeat(500)))[0].name.len(), NAME_LEN);
    }

    #[test]
    fn what_the_game_says() {
        assert_eq!(from_game("2"), Some((2, None)));
        assert_eq!(from_game("3 00ff Alex (3)|1 a b"), Some((3, Some(("00ff", "Alex (3)".into(), "1 a b")))));
        assert_eq!(from_game("3 00ff Alex|"), Some((3, Some(("00ff", "Alex".into(), "")))));
        for bad in ["", "1", "5 00ff A|", "2 00ff", "2 00ff no loadouts", "x"] {
            assert_eq!(from_game(bad), None, "{bad}");
        }
    }
}
