//! The couch and the party. Who sits here goes to PartyUp's Steam helper, so friends see them and a
//! friend's match gets their loadouts. The helper answers with a port for each of them, and that's where
//! their copies connect when a friend hosts.

use serde_json::Value;
use std::sync::atomic::Ordering::*;
use std::time::{Duration, Instant};

use super::share::{self, SEATS};

const LOOK: Duration = Duration::from_millis(100);
const AGAIN: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Friends {
    /// Where each copy connects, or 0 while the leader's PC doesn't know them.
    pub ways: [u16; SEATS],
    /// What the leader's match knows player one by: whoever is on their couch goes when they go.
    pub code: String,
    /// Player one's EA account and, for when that's not known yet, the Steam account.
    pub ea: u64,
    steam: u64,
    looked: Option<Instant>,
    /// What the helper was told, for each place: code, name, and the loadouts by their change count.
    told: [Option<(String, String, u32)>; SEATS],
    helper: u32,
    wait: Option<Instant>,
}

impl Friends {
    /// What the helper says. The same state the menus get.
    pub fn look(&mut self, now: Instant) {
        if self.looked.is_some_and(|l| now.duration_since(l) < LOOK) {
            return;
        }
        self.looked = Some(now);
        self.take(&crate::party_state());
    }

    fn take(&mut self, state: &str) {
        let state: Value = serde_json::from_str(state).unwrap_or(Value::Null);
        self.ways = std::array::from_fn(|i| state["ways"][i].as_u64().and_then(|p| p.try_into().ok()).unwrap_or(0));
        self.code = state["code"].as_str().unwrap_or("").to_string();
        // The Steam ID's lower half is the account. Without Steam there's no party either.
        self.steam = state["meId"].as_str().and_then(|id| id.parse::<u64>().ok()).unwrap_or(0) as u32 as u64;
    }

    /// The match keeps players apart by the number of their EA account, and everybody on a couch has the same
    /// one. So the others get a number of their own that's made from it: 9, then their place, then player one's in
    /// 16 digits. It's the same every time, no other couch has it, and it's far longer than any of EA's.
    pub fn id(&self, player: usize) -> String {
        const MOST: u64 = 10u64.pow(15);
        let whose = if self.ea != 0 { self.ea % MOST } else { 9 * MOST + self.steam };
        format!("9{player}{whose:016}")
    }

    /// Who's here, by code and name. The helper hears about every change, and about everybody again after
    /// it had to start over.
    pub fn introduce(&mut self, now: Instant, here: [Option<(String, String)>; SEATS]) {
        let helper = crate::HELPERS.load(Relaxed);
        if helper != self.helper {
            self.helper = helper;
            self.told = Default::default();
        }
        if self.wait.is_some_and(|w| now < w) {
            return;
        }
        for (i, one) in here.into_iter().enumerate() {
            let player = i + 2;
            let seat = share::seat(player);
            let one = one.map(|(code, name)| (code, name, seat.map_or(0, |s| s.loadouts.changes())));
            if one == self.told[i] {
                continue;
            }
            let line = match &one {
                Some((code, name, _)) => format!("{player} {code} {}|{}", name.replace('|', ""), seat.map(|s| s.loadouts.get()).unwrap_or_default()),
                None => player.to_string(),
            };
            if !crate::to_helper("SEAT", &line) {
                self.wait = Some(now + AGAIN);
                return;
            }
            self.told[i] = one;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_couches_never_have_the_same_number() {
        let (mut a, mut b) = (Friends::default(), Friends::default());
        a.take(r#"{"meId":"76561198000000001","ways":[0,0,0],"code":""}"#);
        b.take(r#"{"meId":"76561198000000002","ways":[5000,0,70000],"code":"ab"}"#);
        let ids = |a: &Friends, b: &Friends| (2..=4).flat_map(|p| [a.id(p), b.id(p)]).collect::<std::collections::HashSet<String>>();
        let without = ids(&a, &b);
        (a.ea, b.ea) = (1000000000001, 1000000000012);
        let with = ids(&a, &b);
        assert_eq!(a.id(3), "930001000000000001");
        assert_eq!((without.len(), with.len(), without.union(&with).count()), (6, 6, 12));
        for id in without.iter().chain(&with) {
            // The game keeps it as a number, and EA's own have 13 digits.
            assert!(id.len() == 18 && id.starts_with('9') && id.parse::<u64>().is_ok(), "{id}");
        }
        assert_eq!((b.ways, b.code.as_str()), ([5000, 0, 0], "ab"));
        b.take("");
        assert_eq!((b.ways, b.id(2).as_str()), ([0; SEATS], "920001000000000012"), "without Steam it's still the same one");
    }
}
