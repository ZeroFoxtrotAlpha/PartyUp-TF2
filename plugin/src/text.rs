//! Every text people can read, from texts/english.json. Another language is another file next to it.
use std::{collections::HashMap, fmt::Display, sync::LazyLock};

const ENGLISH: &str = include_str!("../texts/english.json");

static TEXTS: LazyLock<HashMap<String, String>> = LazyLock::new(|| read(ENGLISH));

/// `{"home": {"play": "Play"}}` as `home.play`.
fn read(file: &str) -> HashMap<String, String> {
    let groups: HashMap<String, HashMap<String, String>> = serde_json::from_str(file).unwrap_or_default();
    groups.into_iter().flat_map(|(group, texts)| texts.into_iter().map(move |(name, text)| (format!("{group}.{name}"), text))).collect()
}

/// A text without anything to fill in. One that's missing shows its name, so it's easy to find.
pub fn get(key: &'static str) -> &'static str {
    TEXTS.get(key).map_or(key, |t| t.as_str())
}

/// A text with `{name}` in it, in any order.
pub fn fill(key: &'static str, values: &[(&str, &dyn Display)]) -> String {
    put(get(key), values)
}

fn put(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('}') else { break };
        match values.iter().find(|(name, _)| *name == &rest[1..end]) {
            Some((_, value)) => out.push_str(&value.to_string()),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// `t!("home.play")`, or `t!("home.players", count, server = &row.name)`.
#[macro_export]
macro_rules! t {
    (@ $name:ident) => { $name };
    (@ $name:ident $value:expr) => { $value };
    ($key:literal) => { $crate::text::get($key) };
    ($key:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::text::fill($key, &[$((stringify!($name), &$crate::t!(@ $name $($value)?) as &dyn std::fmt::Display)),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    fn code(folder: &Path, out: &mut String) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                code(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("text.rs") {
                out.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }

    fn places(text: &str) -> BTreeSet<String> {
        text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|(name, _)| name.to_string()).collect()
    }

    /// The names a call fills in: `count` and `server` in `, count, server = &row.name)`.
    fn names(rest: &str) -> BTreeSet<String> {
        let (mut depth, mut names, mut word, mut open, mut quoted, mut escaped) = (0, BTreeSet::new(), String::new(), false, false, false);
        for c in rest.chars() {
            if quoted {
                quoted = escaped || c != '"';
                escaped = !escaped && c == '\\';
                continue;
            }
            let ends = depth == 0 && matches!(c, ',' | '=' | ')');
            if ends && open && !word.is_empty() {
                names.insert(std::mem::take(&mut word));
            }
            match c {
                '"' => (quoted, open) = (true, false),
                '(' | '[' | '{' => (depth, open) = (depth + 1, false),
                ')' if depth == 0 => break,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => (open, word) = (true, String::new()),
                '=' => open = false,
                c if open && (c.is_alphanumeric() || c == '_') => word.push(c),
                c if !c.is_whitespace() => open = false,
                _ => {}
            }
        }
        names
    }

    /// Every text the code asks for is in the file with the same places to fill in, and nothing in the file is left over.
    #[test]
    fn the_file_and_the_code_agree() {
        let mut all = String::new();
        // Next to it, because under Wine this PC's folders are somewhere else.
        code(Path::new("src"), &mut all);
        let texts = read(ENGLISH);
        assert!(texts.len() > 100, "the file can't be read");
        let (mut used, mut wrong) = (BTreeSet::new(), Vec::new());
        let start = "t!(\"";
        for (at, _) in all.match_indices(start) {
            // `format!("…")` and the like end the same way
            if all[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let Some((key, rest)) = all[at + start.len()..].split_once('"') else { continue };
            used.insert(key.to_string());
            let names = names(rest);
            match texts.get(key) {
                None => wrong.push(format!("{key} isn't in the file")),
                Some(text) if places(text) != names => wrong.push(format!("{key} is filled with {names:?}, and has {:?}", places(text))),
                _ => {}
            }
        }
        wrong.extend(texts.keys().filter(|k| !used.contains(*k)).map(|k| format!("{k} isn't used")));
        wrong.sort();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn fills_in_any_order() {
        assert_eq!(get("nothing.like_this"), "nothing.like_this");
        assert_eq!(put("no {b} and {a}, {b} {c}", &[("a", &1), ("b", &"two")]), "no two and 1, two {c}");
        assert_eq!(put("half {a", &[("a", &1)]), "half {a");
    }
}
