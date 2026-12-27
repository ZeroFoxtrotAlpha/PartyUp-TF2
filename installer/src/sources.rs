//! Mods from GitHub and GitLab: finds the newest release of a project from its link, and the mod in
//! it. No UI here.

use crate::http::{http_get_timeout, Asset, cancelled};
use crate::modman::{look_in, Found, InZip, Source};
use serde_json::Value;

/// How many of a release's zips are looked at. Some have one for every system.
const TRIES: usize = 6;

/// What a pasted link is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Project(Project),
    /// A page on Thunderstore: the package, as "Owner-Name".
    Package(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    gitlab: bool,
    /// "owner/name". GitLab can have groups in between.
    pub path: String,
}

/// Reads a link to any page of a project.
pub fn read_link(text: &str) -> Result<Link, String> {
    let link = text.trim();
    let link = link.split_once("://").map(|(_, rest)| rest).unwrap_or(link);
    let link = link.split(['?', '#']).next().unwrap_or_default();
    let mut parts = link.split('/').filter(|p| !p.is_empty());
    let site = parts.next().unwrap_or_default().to_ascii_lowercase();
    let site = site.trim_start_matches("www.");
    let parts: Vec<&str> = parts.collect();
    let plain = |p: &&str| p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !p.starts_with('.');
    let project = |gitlab: bool, parts: &[&str]| -> Option<Link> {
        let mut parts: Vec<&str> = parts.to_vec();
        if let Some(last) = parts.last_mut() {
            *last = last.strip_suffix(".git").unwrap_or(last);
        }
        (parts.len() >= 2 && parts.iter().all(plain)).then(|| Link::Project(Project { gitlab, path: parts.join("/") }))
    };
    let found = match site {
        "github.com" => project(false, parts.get(..2).unwrap_or_default()),
        "gitlab.com" => project(true, parts.split(|p| *p == "-").next().unwrap_or_default()),
        "thunderstore.io" => {
            let at = parts.iter().position(|p| *p == "p" || *p == "package");
            at.and_then(|i| Some(format!("{}-{}", parts.get(i + 1)?, parts.get(i + 2)?))).map(Link::Package)
        }
        _ => None,
    };
    found.ok_or_else(|| t!("sources.that_isnt_a_link_to").into())
}

impl Project {
    pub fn site(&self) -> &'static str {
        if self.gitlab { "GitLab" } else { "GitHub" }
    }

    pub fn page(&self) -> String {
        format!("https://{}.com/{}", if self.gitlab { "gitlab" } else { "github" }, self.path)
    }

    pub fn owner(&self) -> &str {
        self.path.split('/').next().unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }

    /// The newest release. A test version only counts if there's nothing else.
    pub fn newest(&self) -> Result<Newest, String> {
        let api = if self.gitlab {
            format!("https://gitlab.com/api/v4/projects/{}/releases?per_page=10", self.path.replace('/', "%2F"))
        } else {
            format!("https://api.github.com/repos/{}/releases?per_page=10", self.path)
        };
        let gone = t!("sources.doesnt_have_that_file_any", site = self.site());
        let body = http_get_timeout(&api, "application/json", 20).map_err(|e| if e == gone { t!("sources.theres_no_public_project_at", page = self.page()) } else { e })?;
        let json: Value = serde_json::from_slice(&body).map_err(|e| t!("sources.sent_something_unexpected", site = self.site(), e))?;
        let list = json.as_array().map(Vec::as_slice).unwrap_or_default();
        let is = |r: &Value, what: &str| r[what].as_bool() == Some(true);
        let out = || list.iter().filter(|r| !is(r, "draft") && !is(r, "upcoming_release"));
        let r = out().find(|r| !is(r, "prerelease")).or_else(|| out().next());
        let r = r.ok_or_else(|| t!("sources.has_no_releases_so_theres", page = self.page()))?;
        let tag = r["tag_name"].as_str().unwrap_or_default().to_string();
        let mut zips = Vec::new();
        let mut add = |name: &str, zip: Asset| {
            let ends = |s: &str| s.to_ascii_lowercase().ends_with(".zip");
            if zip.url.starts_with("https://") && (ends(name) || ends(&zip.url)) {
                zips.push((if ends(name) { name.to_string() } else { format!("{name}.zip") }, zip));
            }
        };
        if self.gitlab {
            for a in r["assets"]["links"].as_array().into_iter().flatten() {
                let url = a["direct_asset_url"].as_str().or(a["url"].as_str()).unwrap_or_default();
                add(a["name"].as_str().unwrap_or_default(), Asset { url: url.into(), sha256: None });
            }
        } else {
            for a in r["assets"].as_array().into_iter().flatten() {
                add(a["name"].as_str().unwrap_or_default(), Asset::read(a));
            }
        }
        zips.truncate(TRIES);
        // Without a zip of its own, a mod is often the project itself.
        let source = if self.gitlab {
            r["assets"]["sources"].as_array().into_iter().flatten().find(|s| s["format"] == "zip").and_then(|s| s["url"].as_str()).unwrap_or_default().to_string()
        } else {
            format!("{}/archive/refs/tags/{}.zip", self.page(), tag.replace('%', "%25").replace('#', "%23"))
        };
        if source.starts_with("https://") {
            zips.push((format!("{}.zip", self.name()), Asset { url: source, sha256: None }));
        }
        Ok(Newest { project: self.clone(), tag, zips })
    }
}

/// A release, and the zips a mod could be in.
#[derive(Clone, Debug)]
pub struct Newest {
    pub project: Project,
    pub tag: String,
    zips: Vec<(String, Asset)>,
}

impl Newest {
    pub fn source(&self) -> Source {
        Source { page: self.project.page(), tag: self.tag.clone() }
    }

    /// Downloads the mod: the first zip that has one.
    pub fn get(&self, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<(Vec<u8>, Found), String> {
        let from = (self.project.owner(), self.project.name(), self.tag.as_str());
        let mut why = String::new();
        for (name, zip) in &self.zips {
            let data = match zip.get(name, on_progress) {
                Ok(d) => d,
                Err(e) if e == cancelled() => return Err(e),
                Err(e) => {
                    why = e;
                    continue;
                }
            };
            match look_in(&data, name, Some(from)) {
                Ok(InZip::Mod(found)) => return Ok((data, found)),
                Ok(InZip::PartyUp) => return Err(t!("sources.thats_partyup_it_installs_from").into()),
                Err(e) => why = e,
            }
        }
        Err(t!("sources.the_newest_release_of_has", path = self.project.path, tag = self.tag, why))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let project = |s: &str| match read_link(s) {
            Ok(Link::Project(p)) => p.page(),
            other => format!("{other:?}"),
        };
        assert_eq!(project(" https://github.com/Me/My.Mod/releases/tag/v1 "), "https://github.com/Me/My.Mod");
        assert_eq!(project("github.com/Me/Mod.git"), "https://github.com/Me/Mod");
        assert_eq!(project("https://gitlab.com/group/sub/mod/-/releases?x=1"), "https://gitlab.com/group/sub/mod");
        assert_eq!(read_link("https://thunderstore.io/c/northstar/p/Me/My_Mod/"), Ok(Link::Package("Me-My_Mod".into())));
        for bad in ["", "github.com", "https://github.com/Me", "https://example.com/Me/Mod", "https://github.com/Me/..", "https://github.com/a b/c"] {
            assert!(read_link(bad).is_err(), "{bad}");
        }
    }
}
