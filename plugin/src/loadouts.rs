//! Your loadouts on their way to the leader's match (helper only).
//!
//! Someone who joins the leader's private match does so without Northstar's sign-in, so the match
//! only has stand-in data for them. This hands their loadouts to the leader's helper over Steam,
//! under a code made for this one join. Their game shows the match the same code when it connects,
//! and the match puts the loadouts on before they spawn (server/sv_partyup_loadouts.nut).
//!
//! Everybody on a couch has their own, so a member can bring up to four.
//!
//! Member -> host: "L1 <code> <loadouts>". Host -> member: "K1 <code> <check number>".
//! A leader on an older PartyUp never answers. The member's code stays unknown to the game then,
//! and the menu scripts send the loadouts the older way.

use crate::net::{RelayApi, SEATS};
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::ffi::c_int;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

/// 7 is game traffic, 8 is voice.
const CHANNEL: c_int = 9;
/// k_nSteamNetworkingSend_Reliable | AutoRestartBrokenSession
const FLAGS: c_int = 8 | 32;
const AGAIN: Duration = Duration::from_secs(1);
const MOST_TRIES: u32 = 6;
/// A full set is about 5 KB.
const MOST_BYTES: usize = 32 * 1024;
const CODE_LEN: usize = 16;

/// One player's.
#[derive(Default)]
struct Set {
    /// As the menu scripts wrote them. Empty until they have.
    text: String,
    /// For the match we're on our way to. Empty while there's none.
    code: String,
    /// The leader's helper has the current ones.
    known: bool,
    tries: u32,
    sent_at: Option<Instant>,
}

impl Set {
    fn again(&mut self) {
        (self.known, self.tries, self.sent_at) = (false, 0, None);
    }

    fn change(&mut self, text: &str) {
        if text != self.text && is_loadouts(text) {
            self.text = text.to_string();
            self.again();
        }
    }

    /// Nothing to send, or the leader's PartyUp never answers.
    fn settled(&self) -> bool {
        self.known || self.text.is_empty() || self.code.is_empty() || self.tries >= MOST_TRIES
    }
}

#[derive(Default)]
pub struct Loadouts {
    /// Ours, then everybody else's on this couch.
    sets: [Set; SEATS],
    /// Host: what was already handed to our game, the last few of each member, so it only hears of changes.
    passed: HashMap<u64, Vec<String>>,
}

/// Nothing secret, but nobody else in the party should be able to guess it.
fn new_code() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

fn is_code(text: &str) -> bool {
    text.len() == CODE_LEN && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Plain letters, numbers and signs, one space between two values: nothing a script could trip over.
pub fn is_loadouts(text: &str) -> bool {
    !text.is_empty() && text.len() <= MOST_BYTES && text.starts_with("1 ") && text.bytes().all(|b| (0x20..0x7F).contains(&b) && b != b'"' && b != b'\\')
}

/// So an answer only counts for the loadouts it was about.
fn check_number(text: &str) -> u32 {
    text.bytes().fold(0x811C_9DC5, |n, b| (n ^ b as u32).wrapping_mul(0x0100_0193))
}

impl Loadouts {
    pub fn set(&mut self, text: &str) {
        self.sets[0].change(text);
    }

    /// Somebody else on this couch, or nobody any more. Their hidden copy made its own code.
    pub fn seat(&mut self, seat: usize, who: Option<(&str, &str)>) {
        let set = &mut self.sets[seat];
        let Some((code, text)) = who.filter(|(code, _)| is_code(code)) else {
            *set = Set::default();
            return;
        };
        if set.code != code {
            set.code = code.to_string();
            set.again();
        }
        set.change(text);
    }

    /// The leader's helper has this one's, or it never will.
    pub fn settled(&self, seat: usize) -> bool {
        self.sets[seat].settled()
    }

    /// On the way into the leader's match, once for every time.
    pub fn joining(&mut self) {
        self.sets[0].code = new_code();
        self.sets.iter_mut().for_each(Set::again);
    }

    pub fn over(&mut self) {
        self.sets[0].code.clear();
        self.sets.iter_mut().for_each(Set::again);
        self.passed.clear();
    }

    /// What our game shows the match. Empty until the leader's helper can say whose it is.
    pub fn code(&self) -> &str {
        if self.sets[0].known { &self.sets[0].code } else { "" }
    }

    /// Member: hands them over, and again after a change.
    pub fn member_tick(&mut self, api: RelayApi, host: u64) {
        let sets = &mut self.sets;
        api.receive_on(CHANNEL, |from, data| {
            for set in sets.iter_mut().filter(|_| from == host) {
                set.known |= is_answer(data, &set.code, check_number(&set.text));
            }
        });
        for set in self.sets.iter_mut() {
            if set.settled() || set.sent_at.map(|t| t.elapsed() < AGAIN).unwrap_or(false) {
                continue;
            }
            set.sent_at = Some(Instant::now());
            set.tries += 1;
            api.send_on(host, format!("L1 {} {}", set.code, set.text).as_bytes(), CHANNEL, FLAGS);
            if set.tries == MOST_TRIES {
                log::info!("The leader's PartyUp didn't take the loadouts, so they go the older way.");
            }
        }
    }

    /// Host: takes them from party members. Returns "<code> <loadouts>" for each new one.
    pub fn host_tick(&mut self, api: RelayApi, allowed: impl Fn(u64) -> bool) -> Vec<String> {
        let mut new = Vec::new();
        api.receive_on(CHANNEL, |from, data| {
            let Some((code, text)) = parse(data).filter(|_| allowed(from)) else { return };
            let line = format!("{code} {text}");
            let known = self.passed.entry(from).or_default();
            if !known.contains(&line) {
                known.retain(|l| !l.starts_with(code));
                if known.len() >= SEATS {
                    known.remove(0);
                }
                known.push(line.clone());
                new.push(line);
            }
            api.send_on(from, format!("K1 {code} {}", check_number(text)).as_bytes(), CHANNEL, FLAGS);
        });
        self.passed.retain(|m, _| allowed(*m));
        new
    }
}

fn parse(data: &[u8]) -> Option<(&str, &str)> {
    let (code, text) = std::str::from_utf8(data).ok()?.strip_prefix("L1 ")?.split_once(' ')?;
    (is_code(code) && is_loadouts(text)).then_some((code, text))
}

fn is_answer(data: &[u8], code: &str, check: u32) -> bool {
    !code.is_empty() && data == format!("K1 {code} {check}").as_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_loadouts_get_through() {
        let code = new_code();
        assert!(is_code(&code) && code != new_code());
        let good = format!("L1 {code} 1 10 28 6 22 0 0 none mp_weapon_r97");
        assert_eq!(parse(good.as_bytes()), Some((code.as_str(), "1 10 28 6 22 0 0 none mp_weapon_r97")));
        let long = format!("L1 {code} 1 {}", "x".repeat(MOST_BYTES));
        for bad in ["", "L1", "L1 ", "L1 short 1 x", &format!("L1 {code} 2 x"), &format!("L1 {code} 1 \"x"), &format!("L1 {code} 1 a\nb"), &format!("L2 {code} 1 x"), &long] {
            assert!(parse(bad.as_bytes()).is_none(), "{}", &bad[..bad.len().min(40)]);
        }
        assert!(parse(&[0xFF, 0xFE]).is_none());
    }

    #[test]
    fn an_answer_only_counts_for_what_was_sent() {
        let check = check_number("1 a");
        assert_ne!(check, check_number("1 b"));
        assert!(is_answer(format!("K1 abc {check}").as_bytes(), "abc", check));
        assert!(!is_answer(format!("K1 abc {check}").as_bytes(), "abd", check));
        assert!(!is_answer(format!("K1  {check}").as_bytes(), "", check));
    }

    #[test]
    fn the_code_is_only_shown_once_the_leader_has_them() {
        let mut l = Loadouts::default();
        l.set("1 a");
        l.joining();
        assert_eq!(l.code(), "");
        l.sets[0].known = true;
        assert_eq!(l.code().len(), CODE_LEN);
        l.set("1 a");
        assert!(l.sets[0].known, "nothing changed");
        l.set("not loadouts");
        assert_eq!(l.sets[0].text, "1 a");
        l.over();
        assert_eq!(l.code(), "");
    }

    #[test]
    fn somebody_on_the_couch_brings_their_own() {
        let mut l = Loadouts::default();
        assert!(l.settled(1), "nobody there");
        l.seat(1, Some(("00112233445566aa", "1 b")));
        assert!(!l.settled(1) && l.settled(2));
        l.sets[1].known = true;
        l.joining();
        assert!(!l.settled(1), "another match has to hear of them, too");
        assert_eq!(l.sets[1].code, "00112233445566aa");
        l.sets[1].known = true;
        l.seat(1, Some(("00112233445566aa", "1 b")));
        assert!(l.settled(1), "nothing changed");
        l.seat(1, Some(("00112233445566aa", "1 c")));
        assert!(!l.settled(1));
        l.sets[1].tries = MOST_TRIES;
        assert!(l.settled(1), "an older PartyUp never answers");
        l.seat(1, None);
        assert!(l.sets[1].code.is_empty());
        l.seat(1, Some(("no code", "1 c")));
        assert!(l.sets[1].code.is_empty());
    }
}
