//! Steam's list of programs that aren't from Steam (shortcuts.vdf), so the manager is in the library with
//! its own pictures and can be opened from Game Mode. No UI here.
//!
//! The file is made of blocks: a kind (0 block, 1 text, 2 number, 7 long number), a name, and the value.
//! 8 ends a block. Anything else, and the file is left alone.

use std::path::{Path, PathBuf};

pub const NAME: &str = "PartyUp Manager";

/// Steam's number for it, which its pictures are named after. Anything with the highest bit set works.
const ID: u32 = 0xD0F7_1A2C;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Block(Vec<(Vec<u8>, Value)>),
    Text(Vec<u8>),
    Number(u32),
    Long([u8; 8]),
}

type Block = Vec<(Vec<u8>, Value)>;

fn read(data: &[u8]) -> Option<Block> {
    fn text(d: &[u8], at: &mut usize) -> Option<Vec<u8>> {
        let end = *at + d.get(*at..)?.iter().position(|b| *b == 0)?;
        let t = d[*at..end].to_vec();
        *at = end + 1;
        Some(t)
    }
    fn block(d: &[u8], at: &mut usize, deep: u8) -> Option<Block> {
        let mut out = Vec::new();
        loop {
            let kind = *d.get(*at)?;
            *at += 1;
            if kind == 8 {
                return Some(out);
            }
            let name = text(d, at)?;
            let value = match kind {
                0 if deep < 16 => Value::Block(block(d, at, deep + 1)?),
                1 => Value::Text(text(d, at)?),
                2 => {
                    let n = d.get(*at..*at + 4)?.try_into().ok()?;
                    *at += 4;
                    Value::Number(u32::from_le_bytes(n))
                }
                7 => {
                    let n = d.get(*at..*at + 8)?.try_into().ok()?;
                    *at += 8;
                    Value::Long(n)
                }
                _ => return None,
            };
            out.push((name, value));
        }
    }
    let mut at = 0;
    let all = block(data, &mut at, 0)?;
    (at == data.len()).then_some(all)
}

fn write(block: &Block) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, value) in block {
        let kind = match value {
            Value::Block(_) => 0,
            Value::Text(_) => 1,
            Value::Number(_) => 2,
            Value::Long(_) => 7,
        };
        out.push(kind);
        out.extend(name);
        out.push(0);
        match value {
            Value::Block(b) => out.extend(write(b)),
            Value::Text(t) => {
                out.extend(t);
                out.push(0);
            }
            Value::Number(n) => out.extend(n.to_le_bytes()),
            Value::Long(n) => out.extend(n),
        }
    }
    out.push(8);
    out
}

/// The programs in the file. None if it isn't one of Steam's, or damaged. No file is an empty list.
fn list(data: &[u8]) -> Option<Block> {
    if data.is_empty() {
        return Some(Vec::new());
    }
    let mut all = read(data)?;
    // What would be written has to be what was read, or something in it isn't understood.
    if write(&all) != data || all.len() != 1 || !all[0].0.eq_ignore_ascii_case(b"shortcuts") {
        return None;
    }
    match all.remove(0).1 {
        Value::Block(b) if b.iter().all(|(_, v)| matches!(v, Value::Block(_))) => Some(b),
        _ => None,
    }
}

fn whole(list: Block) -> Vec<u8> {
    // Steam counts them.
    let counted = list.into_iter().enumerate().map(|(i, (_, v))| (i.to_string().into_bytes(), v)).collect();
    write(&vec![(b"shortcuts".to_vec(), Value::Block(counted))])
}

fn find<'a>(entry: &'a Value, name: &str) -> Option<&'a Value> {
    match entry {
        Value::Block(b) => b.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.as_bytes())).map(|(_, v)| v),
        _ => None,
    }
}

fn quoted(program: &Path) -> Vec<u8> {
    [b"\"", program.as_os_str().as_encoded_bytes(), b"\""].concat()
}

/// How Steam starts the manager: the program itself, or Flatpak with the manager's name as its options.
#[derive(Clone, Debug)]
pub struct Entry {
    pub program: PathBuf,
    pub options: String,
    pub icon: PathBuf,
}

/// It starts this program, or it's one the manager put there for a copy that has moved since.
fn is_ours(entry: &Value, me: &Entry) -> bool {
    let exe = |v: &Value| matches!(v, Value::Text(t) if *t == quoted(&me.program) || t == me.program.as_os_str().as_encoded_bytes());
    // Flatpak alone starts other programs, too.
    let same = || find(entry, "Exe").is_some_and(exe) && (me.options.is_empty() || find(entry, "LaunchOptions") == Some(&Value::Text(me.options.clone().into())));
    find(entry, "appid") == Some(&Value::Number(ID)) || same()
}

/// Steam has the manager like this already, and this is its number.
pub fn there(data: &[u8], me: &Entry) -> Option<u32> {
    let all = list(data)?;
    let e = &all.iter().find(|(_, e)| is_ours(e, me))?.1;
    let is = |name: &str, bytes: &[u8]| matches!(find(e, name), Some(Value::Text(t)) if t == bytes);
    let right = is("Exe", &quoted(&me.program)) && is("icon", me.icon.as_os_str().as_encoded_bytes()) && (me.options.is_empty() || is("LaunchOptions", me.options.as_bytes()));
    match find(e, "appid") {
        Some(Value::Number(id)) if right => Some(*id),
        _ => None,
    }
}

/// The same list with the manager in it, and its number. What you changed about it yourself stays.
pub fn with(data: &[u8], me: &Entry) -> Option<(Vec<u8>, u32)> {
    let (program, icon) = (me.program.as_path(), me.icon.as_path());
    let mut all = list(data)?;
    let text = |t: &[u8]| Value::Text(t.to_vec());
    let folder = [b"\"", program.parent().unwrap_or(Path::new("/")).as_os_str().as_encoded_bytes(), b"/\""].concat();
    let now = [("Exe", text(&quoted(program))), ("StartDir", text(&folder)), ("icon", text(icon.as_os_str().as_encoded_bytes()))];
    if let Some((_, Value::Block(e))) = all.iter_mut().find(|(_, e)| is_ours(e, me)) {
        // Options you added yourself stay, unless they're Flatpak's from another copy of the manager.
        let flatpaks = e.iter().any(|(n, v)| n.eq_ignore_ascii_case(b"LaunchOptions") && matches!(v, Value::Text(t) if t.ends_with(crate::APP_ID.as_bytes())));
        let options = (!me.options.is_empty() || flatpaks).then(|| ("LaunchOptions", text(me.options.as_bytes())));
        for (name, value) in now.into_iter().chain(options) {
            match e.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name.as_bytes())) {
                Some((_, v)) => *v = value,
                None => e.push((name.into(), value)),
            }
        }
        // One without a number is from a very old Steam.
        let id = match e.iter().find(|(n, _)| n.eq_ignore_ascii_case(b"appid")) {
            Some((_, Value::Number(id))) if *id != 0 => *id,
            _ => {
                e.retain(|(n, _)| !n.eq_ignore_ascii_case(b"appid"));
                e.insert(0, (b"appid".to_vec(), Value::Number(ID)));
                ID
            }
        };
        return Some((whole(all), id));
    }
    let [exe, dir, picture] = now;
    let number = |n| Value::Number(n);
    let new = [
        ("appid", number(ID)),
        ("AppName", text(NAME.as_bytes())),
        exe,
        dir,
        picture,
        ("ShortcutPath", text(b"")),
        ("LaunchOptions", text(me.options.as_bytes())),
        ("IsHidden", number(0)),
        ("AllowDesktopConfig", number(1)),
        ("AllowOverlay", number(1)),
        ("OpenVR", number(0)),
        ("Devkit", number(0)),
        ("DevkitGameID", text(b"")),
        ("DevkitOverrideAppID", number(0)),
        ("LastPlayTime", number(0)),
        ("FlatpakAppID", text(b"")),
        ("tags", Value::Block(Vec::new())),
    ];
    all.push((Vec::new(), Value::Block(new.into_iter().map(|(n, v)| (n.into(), v)).collect())));
    Some((whole(all), ID))
}

/// The list without the manager, and the number it had. None if it isn't in there.
pub fn without(data: &[u8], me: &Entry) -> Option<(Vec<u8>, u32)> {
    let mut all = list(data)?;
    let at = all.iter().position(|(_, e)| is_ours(e, me))?;
    let (_, gone) = all.remove(at);
    let id = match find(&gone, "appid") {
        Some(Value::Number(id)) => *id,
        _ => ID,
    };
    Some((whole(all), id))
}

/// How many programs are in there. None if it can't be read.
pub fn count(data: &[u8]) -> Option<usize> {
    list(data).map(|l| l.len())
}

/// Steam's own names for a program's pictures, in the account's grid folder.
pub fn pictures(id: u32) -> [(String, &'static [u8]); 4] {
    [
        (format!("{id}p.png"), include_bytes!("../assets/steam/capsule.png")),
        (format!("{id}.png"), include_bytes!("../assets/steam/header.png")),
        (format!("{id}_hero.png"), include_bytes!("../assets/steam/hero.png")),
        (format!("{id}_logo.png"), include_bytes!("../assets/steam/logo.png")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Steam writes when there's nothing in it.
    const EMPTY: &[u8] = b"\0shortcuts\0\x08\x08";

    fn other(n: &str) -> Vec<u8> {
        let mut e = format!("\0{n}\0\x02appid\0").into_bytes();
        e.extend(0x9000_0001u32.to_le_bytes());
        e.extend(b"\x01AppName\0Caf\xc3\xa9\0\x01Exe\0\"/usr/bin/x\" -y\0\x07Later\0\x01\x02\x03\x04\x05\x06\x07\x08\0tags\0\x010\0Mine\0\x08\x08");
        e
    }

    fn me(program: &str) -> Entry {
        Entry { program: program.into(), options: String::new(), icon: "/home/a b/icon.png".into() }
    }

    #[test]
    fn the_manager_goes_in_and_out_and_nothing_else_changes() {
        let flatpak = Entry { options: format!("run {}", crate::APP_ID), ..me("/usr/bin/flatpak") };
        for me in [&me("/home/a b/PartyUp.AppImage"), &flatpak] {
            in_and_out(me);
        }
        // From Flathub's to GitHub's and back: one entry, started the right way each time.
        let (first, _) = with(EMPTY, &flatpak).unwrap();
        let (second, _) = with(&first, &me("/x")).unwrap();
        assert!(there(&second, &me("/x")).is_some() && there(&second, &flatpak).is_none() && !second.windows(4).any(|w| w == b"run "));
        assert_eq!(with(&second, &flatpak).unwrap().0, first);
        // Somebody else's Flatpak isn't ours.
        let other = with(EMPTY, &Entry { options: "run org.example.Other".into(), ..flatpak.clone() }).unwrap().0;
        let other: Vec<u8> = other.windows(4).position(|w| w == ID.to_le_bytes()).map(|i| [&other[..i], &7u32.to_le_bytes(), &other[i + 4..]].concat()).unwrap();
        assert!(without(&other, &flatpak).is_none());
        assert_eq!(count(&with(&other, &flatpak).unwrap().0), Some(2));
    }

    fn in_and_out(me: &Entry) {
        let mine = [b"\0shortcuts\0".to_vec(), other("0"), other("1"), b"\x08\x08".to_vec()].concat();
        for before in [EMPTY, &mine] {
            let (with_it, id) = with(before, me).unwrap();
            assert_eq!((id, there(&with_it, me)), (ID, Some(ID)));
            assert_eq!(count(&with_it), count(before).map(|n| n + 1));
            // Again changes nothing.
            assert_eq!(with(&with_it, me).unwrap().0, with_it);
            assert_eq!(without(&with_it, me).unwrap(), (before.to_vec(), ID));
        }
        assert_eq!(with(&[], me), with(EMPTY, me));
        assert!(without(&mine, me).is_none() && there(&mine, me).is_none());
    }

    #[test]
    fn one_you_added_yourself_is_used() {
        let x = &me("/usr/bin/x");
        let mut mine = [b"\0shortcuts\0".to_vec(), other("0"), b"\x08\x08".to_vec()].concat();
        let at = mine.windows(3).position(|w| w == b" -y").unwrap();
        mine.drain(at..at + 3);
        let (now, id) = with(&mine, x).unwrap();
        assert_eq!((id, count(&now)), (0x9000_0001, Some(1)));
        assert!(now.windows(5).any(|w| w == b"Caf\xc3\xa9") && there(&now, x) == Some(id));
        // The file moved: the same entry follows.
        let (first, _) = with(EMPTY, x).unwrap();
        let (moved, id) = with(&first, &me("/new/x")).unwrap();
        assert_eq!((id, count(&moved)), (ID, Some(1)));
        assert!(there(&moved, x).is_none());
    }

    #[test]
    fn a_damaged_list_is_left_alone() {
        let whole = with(EMPTY, &me("/x")).unwrap().0;
        for bad in [&whole[..whole.len() - 1], &whole[..40], b"\0shortcuts\0\x08", b"\0shortcuts\0\x08\x08\x08", b"\0other\0\x08\x08", b"\x05shortcuts\0\x08\x08", b"text"] {
            assert!(with(bad, &me("/x")).is_none(), "{bad:?}");
        }
    }
}
