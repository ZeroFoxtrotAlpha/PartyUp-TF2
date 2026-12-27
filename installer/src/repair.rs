//! Fix Problems: finds what's missing or damaged of Northstar and PartyUp, by comparing every file with the
//! download it came from. Virus scanners take files away, and drives lose some. No UI here; app/fix.rs puts
//! things right and says what it was.

use crate::core::*;
use crate::modman::parse_mod_json;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// Files that people change themselves. They're only damaged when they're gone or empty.
pub fn is_text(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["cfg", "txt"].iter().any(|t| e.eq_ignore_ascii_case(t)))
}

fn same(there: &Path, file: &mut zip::read::ZipFile<'_, Cursor<&[u8]>>) -> bool {
    let Ok(size) = fs::metadata(there).map(|m| m.len()) else { return false };
    if is_text(there) {
        return size > 0 || file.size() == 0;
    }
    let mut data = Vec::new();
    size == file.size() && file.read_to_end(&mut data).is_ok() && fs::read(there).is_ok_and(|have| have == data)
}

/// How many files of a download aren't there the way they came. `place` says where one belongs, and None that
/// it doesn't matter.
pub fn damaged(zip_bytes: &[u8], place: &dyn Fn(&str) -> Option<PathBuf>) -> Result<usize, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut count = 0;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        if file.is_dir() {
            continue;
        }
        if let Some(there) = safe(file.name()).and_then(|name| place(&name)) {
            count += !same(&there, &mut file) as usize;
        }
    }
    Ok(count)
}

/// The same for an installed PartyUp.
pub fn damaged_partyup(northstar: &Path, zip_bytes: &[u8]) -> Result<usize, String> {
    let Some(dir) = installed_packages(&northstar.join("packages")).into_iter().next() else { return Ok(1) };
    damaged(zip_bytes, &|name| Some(dir.join(name)))
}

/// The Northstar that was here, also when so much of it is gone that it can't start.
pub fn northstar_that_was(game: &Path) -> Option<String> {
    let text = fs::read(game.join("R2Northstar/mods/Northstar.Client/mod.json")).ok()?;
    Some(parse_mod_json(&text).version).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn finds_what_isnt_right() {
        let dir = std::env::temp_dir().join(format!("partyup-repair-{}", std::process::id()));
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in [("a/one.dll", "one"), ("a/two.dll", "two"), ("a/three.dll", "three"), ("a/four.cfg", "four"), ("a/five.cfg", "five"), ("skip.txt", "x"), ("a/fine.nut", "fine")] {
            out.start_file::<_, ()>(name, Default::default()).unwrap();
            out.write_all(data.as_bytes()).unwrap();
        }
        let zip = out.finish().unwrap().into_inner();
        fs::create_dir_all(dir.join("a")).unwrap();
        for (name, data) in [("a/one.dll", "owe"), ("a/two.dll", ""), ("a/four.cfg", "mine now"), ("a/five.cfg", ""), ("a/fine.nut", "fine")] {
            fs::write(dir.join(name), data).unwrap();
        }
        // Changed, empty, gone, and an empty text. Your own text is fine.
        assert_eq!(damaged(&zip, &|n| (n != "skip.txt").then(|| dir.join(n))).unwrap(), 4);
        assert!(damaged(b"no zip", &|_| None).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
