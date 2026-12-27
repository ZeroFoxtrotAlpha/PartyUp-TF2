//! Thunderstore's Northstar catalog: loading it (with a copy on disk, so it opens straight away
//! and works offline), searching it, following dependencies, and working out which package holds
//! a mod that a server asks for. No UI here.

use crate::core::version_cmp;
use crate::http::*;
use crate::modman::{is_core, Entry, PackageId};
use crate::sources::Newest;
use crate::sys;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

const INDEX_URL: &str = "https://thunderstore.io/c/northstar/api/v1/package/";
/// Northstar's list of verified mods: exact mod names and versions with their download and checksum.
const VERIFIED_URL: &str = "https://raw.githubusercontent.com/R2Northstar/VerifiedMods/main/verified-mods.json";
/// How old the copy on disk may be before a new one is downloaded.
const FRESH_SECS: u64 = 30 * 60;

#[derive(Clone, Debug)]
pub struct Version {
    pub number: String,
    pub url: String,
    pub size: u64,
    pub deps: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Package {
    pub owner: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub page: String,
    pub icon: String,
    pub categories: Vec<String>,
    pub downloads: u64,
    pub likes: u64,
    /// "2026-12-22T06:26:54Z" style, so text order is time order.
    pub updated: String,
    pub created: String,
    pub nsfw: bool,
    pub deprecated: bool,
    /// Newest first.
    pub versions: Vec<Version>,
}

impl Package {
    pub fn key(&self) -> String {
        format!("{}-{}", self.owner, self.name)
    }
    pub fn id(&self, v: &Version) -> Option<PackageId> {
        PackageId::new(&self.owner, &self.name, &v.number)
    }
    pub fn newest(&self) -> &Version {
        &self.versions[0]
    }
}

#[derive(Default)]
pub struct Catalog {
    pub packages: Vec<Arc<Package>>,
    by_key: HashMap<String, usize>,
    verified: HashMap<String, Vec<Verified>>,
    /// Categories in use, most common first.
    pub categories: Vec<String>,
    /// When this copy was downloaded.
    pub fetched: u64,
    /// Answers find_mod has given: going through every package takes a moment.
    found: Mutex<HashMap<(String, String), Option<Pick>>>,
}

#[derive(Clone, Debug)]
struct Verified {
    version: String,
    url: String,
    sha256: String,
}

/// Tools, launchers and Northstar itself: not mods. Mod Settings is part of Northstar now, and
/// Northstar refuses to load the old separate mod.
fn not_a_mod(owner: &str, name: &str) -> bool {
    owner == "northstar" || matches!((owner, name), ("ebkr", "r2modman") | ("Kesomannen", "GaleModManager") | ("EladNLG", "ModSettings"))
}

impl Catalog {
    fn from_json(index: &[u8], verified: &[u8], fetched: u64) -> Result<Catalog, String> {
        let json: serde_json::Value = serde_json::from_slice(index).map_err(|e| t!("thunderstore.thunderstore_sent_something_unexpected", e))?;
        let list = json.as_array().ok_or(t!("thunderstore.thunderstore_sent_something_unexpected_2"))?;
        let mut packages = Vec::with_capacity(list.len());
        let mut counts: HashMap<String, usize> = HashMap::new();
        for p in list {
            let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
            let (owner, name) = (s("owner"), s("name"));
            if not_a_mod(&owner, &name) {
                continue;
            }
            let raw = p["versions"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
            let mut versions: Vec<Version> = raw
                .iter()
                .filter(|v| v["is_active"].as_bool().unwrap_or(true))
                .filter_map(|v| {
                    let number = v["version_number"].as_str()?;
                    PackageId::new(&owner, &name, number)?;
                    let url = v["download_url"].as_str().filter(|u| u.starts_with("https://"))?;
                    let deps = v["dependencies"].as_array().map(|d| d.iter().filter_map(|d| d.as_str().map(str::to_string)).collect()).unwrap_or_default();
                    Some(Version { number: number.into(), url: url.into(), size: v["file_size"].as_u64().unwrap_or(0), deps })
                })
                .collect();
            if versions.is_empty() {
                continue;
            }
            versions.sort_by(|a, b| version_cmp(&b.number, &a.number));
            let categories: Vec<String> = p["categories"].as_array().map(|c| c.iter().filter_map(|c| c.as_str().map(str::to_string)).collect()).unwrap_or_default();
            for c in &categories {
                *counts.entry(c.clone()).or_default() += 1;
            }
            packages.push(Arc::new(Package {
                title: name.replace('_', " "),
                description: raw.first().and_then(|v| v["description"].as_str()).unwrap_or("").trim().to_string(),
                icon: raw.first().and_then(|v| v["icon"].as_str()).unwrap_or("").to_string(),
                page: s("package_url"),
                downloads: raw.iter().filter_map(|v| v["downloads"].as_u64()).sum(),
                likes: p["rating_score"].as_i64().unwrap_or(0).max(0) as u64,
                updated: s("date_updated"),
                created: s("date_created"),
                nsfw: p["has_nsfw_content"].as_bool().unwrap_or(false),
                deprecated: p["is_deprecated"].as_bool().unwrap_or(false),
                owner,
                name,
                categories,
                versions,
            }));
        }
        let by_key = packages.iter().enumerate().map(|(i, p)| (p.key().to_lowercase(), i)).collect();
        let mut categories: Vec<(String, usize)> = counts.into_iter().collect();
        categories.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut checked: HashMap<String, Vec<Verified>> = HashMap::new();
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_slice(verified) {
            for (name, v) in m {
                let list = v["Versions"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
                let list = list.iter().filter(|v| v["Platform"] == "thunderstore").filter_map(|v| {
                    Some(Verified { version: v["Version"].as_str()?.into(), url: v["DownloadLink"].as_str().filter(|u| u.starts_with("https://"))?.into(), sha256: v["Checksum"].as_str()?.to_lowercase() })
                });
                checked.insert(name, list.collect());
            }
        }
        Ok(Catalog { packages, by_key, verified: checked, categories: categories.into_iter().map(|c| c.0).collect(), fetched, found: Default::default() })
    }

    /// The catalog from disk, however old. None the first time.
    pub fn from_disk() -> Option<Catalog> {
        let dir = sys::cache_dir();
        let index = std::fs::read(dir.join("thunderstore.json")).ok()?;
        let when = std::fs::metadata(dir.join("thunderstore.json")).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        Catalog::from_json(&index, &std::fs::read(dir.join("verified-mods.json")).unwrap_or_default(), when).ok()
    }

    pub fn is_fresh(&self) -> bool {
        sys::unix_time().saturating_sub(self.fetched) < FRESH_SECS
    }

    pub fn download() -> Result<Catalog, String> {
        let index = http_get(INDEX_URL, "application/json")?;
        let dir = sys::cache_dir();
        let verified = http_get(VERIFIED_URL, "application/json").or_else(|e| std::fs::read(dir.join("verified-mods.json")).map_err(|_| e)).unwrap_or_default();
        let catalog = Catalog::from_json(&index, &verified, sys::unix_time())?;
        let _ = std::fs::write(dir.join("thunderstore.json"), &index);
        let _ = std::fs::write(dir.join("verified-mods.json"), &verified);
        Ok(catalog)
    }

    pub fn get(&self, key: &str) -> Option<&Arc<Package>> {
        self.by_key.get(&key.to_lowercase()).map(|i| &self.packages[*i])
    }

    /// A newer version of an installed package, if there is one.
    pub fn update_for(&self, id: &PackageId) -> Option<(&Arc<Package>, &Version)> {
        let p = self.get(&id.key())?;
        version_cmp(&p.newest().number, &id.version).is_gt().then(|| (p, p.newest()))
    }

    /// The package at `version` and everything it needs that isn't installed yet, in the order to
    /// install them. Northstar itself is left out (Home takes care of it).
    pub fn with_dependencies(&self, package: &Arc<Package>, version: &Version, installed: &[Entry]) -> Vec<Pick> {
        let mut out = self.missing(&version.deps, Some(&package.key()), installed);
        out.extend(package.id(version).map(|id| Pick::new(id, version)));
        out
    }

    /// What's needed ("Owner-Name-1.2.3") and isn't installed yet, with what that needs, in the order to
    /// install it. `for_` is the package that needs it.
    pub fn missing(&self, needs: &[String], for_: Option<&str>, installed: &[Entry]) -> Vec<Pick> {
        fn walk(c: &Catalog, deps: &[String], have: &HashSet<String>, seen: &mut HashSet<String>, out: &mut Vec<Pick>) {
            for d in deps {
                let Some(id) = PackageId::parse(d) else { continue };
                let key = id.key().to_lowercase();
                if not_a_mod(&id.owner, &id.name) || have.contains(&key) || !seen.insert(key) {
                    continue;
                }
                let Some(p) = c.get(&id.key()) else { continue };
                walk(c, &p.newest().deps, have, seen, out);
                out.extend(p.id(p.newest()).map(|id| Pick::new(id, p.newest())));
            }
        }
        let have: HashSet<String> = installed.iter().filter_map(|e| e.package.as_ref()).map(|p| p.key().to_lowercase()).collect();
        let mut seen: HashSet<String> = for_.map(str::to_lowercase).into_iter().collect();
        let mut out = Vec::new();
        walk(self, needs, &have, &mut seen, &mut out);
        out
    }

    /// Where to get a mod a server asks for by its in-game name and version. Northstar's verified
    /// list has exact answers; otherwise the package is found by name ("Avalar.TF1.Airbase" is
    /// Avalar-TF1_Airbase), and the download is checked for the right mod before it's installed.
    pub fn find_mod(&self, name: &str, version: &str) -> Option<Pick> {
        if is_core(name) {
            return None;
        }
        let key = (name.to_string(), version.to_string());
        if let Some(known) = self.found.lock().ok().and_then(|f| f.get(&key).cloned()) {
            return known;
        }
        let pick = self.look_for_mod(name, version);
        if let Ok(mut f) = self.found.lock() {
            f.insert(key, pick.clone());
        }
        pick
    }

    fn look_for_mod(&self, name: &str, version: &str) -> Option<Pick> {
        if let Some(v) = self.verified.get(name).and_then(|l| l.iter().find(|v| v.version == version)) {
            let file = v.url.rsplit('/').next().unwrap_or("").trim_end_matches(".zip");
            if let Some(id) = PackageId::parse(file) {
                let size = self.get(&id.key()).and_then(|p| p.versions.iter().find(|x| x.number == id.version)).map(|x| x.size).unwrap_or(0);
                return Some(Pick { id, url: v.url.clone(), size, sha256: Some(v.sha256.clone()), needs_mod: Some((name.into(), version.into())), from: None });
            }
        }
        let (score, p) = self.packages.iter().map(|p| (name_match(name, version, p), p)).max_by_key(|(s, p)| (*s, p.downloads))?;
        if score < 60 {
            return None;
        }
        // The package's version usually matches the mod's; if it has none like it, the mod isn't
        // there in the version the server runs.
        let v = p.versions.iter().find(|v| v.number == version || v.number.trim_end_matches(".0") == version.trim_end_matches(".0"))?;
        Some(Pick { needs_mod: Some((name.into(), version.into())), ..Pick::new(p.id(v)?, v) })
    }

    pub fn search(&self, q: &Query) -> Vec<Arc<Package>> {
        let words: Vec<String> = q.text.to_lowercase().split_whitespace().map(str::to_string).collect();
        let mut hits: Vec<(u32, &Arc<Package>)> = self
            .packages
            .iter()
            .filter(|p| !p.deprecated && (q.nsfw || !p.nsfw))
            .filter(|p| q.category.is_empty() || p.categories.contains(&q.category))
            .filter_map(|p| {
                let (title, owner, about) = (p.title.to_lowercase(), p.owner.to_lowercase(), p.description.to_lowercase());
                let squeezed = title.replace(' ', "");
                let mut rank = 0;
                for w in &words {
                    rank += if title.starts_with(w) || squeezed.starts_with(w) {
                        4
                    } else if title.contains(w) || squeezed.contains(w) {
                        3
                    } else if owner.contains(w) {
                        2
                    } else if about.contains(w) {
                        1
                    } else {
                        return None;
                    };
                }
                Some((rank, p))
            })
            .collect();
        hits.sort_by(|(ra, a), (rb, b)| {
            let order = match q.sort {
                Sort::Downloads => rb.cmp(ra).then_with(|| b.downloads.cmp(&a.downloads)),
                Sort::Updated => b.updated.cmp(&a.updated),
                Sort::Newest => b.created.cmp(&a.created),
                Sort::Likes => b.likes.cmp(&a.likes).then_with(|| b.downloads.cmp(&a.downloads)),
                Sort::Name => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            };
            order.then_with(|| a.key().cmp(&b.key()))
        });
        hits.into_iter().map(|(_, p)| p.clone()).collect()
    }
}

/// One package to download and install.
#[derive(Clone, Debug)]
pub struct Pick {
    pub id: PackageId,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
    /// The mod (name, version) this must turn out to contain, when it was found by name.
    pub needs_mod: Option<(String, String)>,
    /// It's on GitHub or GitLab, not on Thunderstore.
    pub from: Option<Arc<Newest>>,
}

impl Pick {
    pub fn new(id: PackageId, v: &Version) -> Pick {
        Pick { id, url: v.url.clone(), size: v.size, sha256: None, needs_mod: None, from: None }
    }
}

#[derive(Clone, PartialEq, Default)]
pub struct Query {
    pub text: String,
    pub category: String,
    pub sort: Sort,
    pub nsfw: bool,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Sort {
    #[default]
    Downloads,
    Updated,
    Newest,
    Likes,
    Name,
}

impl Sort {
    pub fn all() -> [(Sort, &'static str); 5] {
        [(Sort::Downloads, t!("thunderstore.most_downloaded")), (Sort::Updated, t!("thunderstore.recently_updated")), (Sort::Newest, t!("common.newest")), (Sort::Likes, t!("thunderstore.most_liked")), (Sort::Name, t!("common.name"))]
    }
}

fn squeeze(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// How likely it is that a package holds the mod with this in-game name, 0 to about 145.
fn name_match(name: &str, version: &str, p: &Package) -> u32 {
    let (full, pn, on) = (squeeze(name), squeeze(&p.name), squeeze(&p.owner));
    if full.is_empty() || pn.is_empty() {
        return 0;
    }
    let parts: Vec<String> = name.split(['.', ' ']).map(squeeze).filter(|s| !s.is_empty()).collect();
    let author_first = parts.len() > 1;
    let mut score = if full == pn || full == format!("{on}{pn}") {
        100
    } else if author_first && parts[1..].concat() == pn {
        85
    } else if author_first && parts.last() == Some(&pn) {
        70
    } else if pn.len() >= 5 && full.len() >= 5 && (pn.contains(&full) || full.contains(&pn)) {
        40
    } else {
        return 0;
    };
    if author_first && (on.contains(&parts[0]) || parts[0].contains(&on)) {
        score += 20;
    }
    if p.versions.iter().any(|v| v.number == version) {
        score += 25;
    }
    score
}

/// Downloads a pick and checks it: the checksum when Northstar's list has one, and that it really
/// holds the mod it was picked for.
pub fn fetch(pick: &Pick, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let total = (pick.size > 0).then_some(pick.size);
    let data = http_get_with(&pick.url, "application/octet-stream", 30, &mut |n, t| on_progress(n, t.or(total)))?;
    if pick.sha256.as_ref().is_some_and(|want| &sha256(&data) != want) {
        return Err(t!("thunderstore.doesnt_match_northstars_checksum_for", id = pick.id.name));
    }
    if let Some((name, version)) = &pick.needs_mod {
        let (mods, _) = crate::modman::package_contents(&data)?;
        if !mods.iter().any(|m| &m.name == name && &m.version == version) {
            return Err(t!("thunderstore.on_thunderstore_doesnt_contain_so", full = pick.id.full(), name, version));
        }
    }
    Ok(data)
}

#[cfg(test)]
pub fn test_catalog(index: &str, verified: &str) -> Catalog {
    Catalog::from_json(index.as_bytes(), verified.as_bytes(), 0).unwrap()
}
