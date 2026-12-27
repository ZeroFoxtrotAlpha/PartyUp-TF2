//! Downloads. Every request goes through here: one place for timeouts, progress, cancelling and
//! readable errors.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::time::Duration;

/// What a cancelled download reports. The window shows it as "Cancelled", not as an error.
pub fn cancelled() -> &'static str {
    t!("http.cancelled")
}

/// Big enough for the largest Northstar mods, small enough to stop a runaway download.
const LIMIT: u64 = 4 * 1024 * 1024 * 1024;

/// Who a download comes from, for error messages.
fn site(url: &str) -> &'static str {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    if host.ends_with("github.com") || host.ends_with("githubusercontent.com") {
        "GitHub"
    } else if host.ends_with("gitlab.com") {
        "GitLab"
    } else if host.ends_with("thunderstore.io") {
        "Thunderstore"
    } else if host.ends_with("northstar.tf") {
        t!("http.the_northstar_server_list")
    } else if host.ends_with("steampowered.com") {
        "Steam"
    } else {
        t!("http.the_download_site")
    }
}

pub fn http_get(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    http_get_timeout(url, accept, 30)
}

pub fn http_get_timeout(url: &str, accept: &str, secs: u64) -> Result<Vec<u8>, String> {
    http_get_with(url, accept, secs, &mut |_, _| true)
}

/// Downloads `url`. `on_progress(so_far, total)` runs as data arrives; returning false cancels.
pub fn http_get_with(url: &str, accept: &str, secs: u64, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    fetch(url, accept, secs, on_progress, &mut |part| {
        data.extend_from_slice(part);
        Ok(())
    })?;
    Ok(data)
}

/// The same into a file, for what's too big to hold in memory. Returns its SHA-256.
#[cfg_attr(windows, allow(dead_code))]
pub fn http_save(url: &str, file: &std::path::Path, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String, String> {
    use std::io::Write;
    let fail = |e: std::io::Error| t!("http.couldnt_save_the_download", e);
    let mut out = std::fs::File::create(file).map_err(fail)?;
    let mut sum = Sha256::new();
    fetch(url, "application/octet-stream", 30, on_progress, &mut |part| {
        sum.update(part);
        out.write_all(part).map_err(fail)
    })?;
    out.sync_all().map_err(fail)?;
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn fetch(url: &str, accept: &str, secs: u64, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool, take: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    if let Some(r) = test_answer(url) {
        return take(&r?);
    }
    let who = site(url);
    // No limit on the whole download, only on connecting and on each read stalling, so a big
    // file (Northstar is over 100 MB) on a slow connection still finishes.
    let resp = agent(secs).get(url).set("User-Agent", "PartyUp-Manager").set("Accept", accept).call().map_err(|e| match e {
        ureq::Error::Status(403 | 429, _) if who == "GitHub" => t!("http.github_is_limiting_how_often").to_string(),
        ureq::Error::Status(404, _) => t!("http.doesnt_have_that_file_any", who = capital(who)),
        ureq::Error::Status(code, _) => t!("http.answered_with_error", who = capital(who), code),
        ureq::Error::Transport(t) => t!("http.couldnt_reach", who, kind = t.kind()),
    })?;
    let expected: Option<u64> = resp.header("Content-Length").and_then(|v| v.trim().parse().ok());
    if expected.unwrap_or(0) > LIMIT {
        return Err(t!("http.the_download_is_bigger_than").into());
    }
    let mut so_far = 0u64;
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        if !on_progress(so_far, expected) {
            return Err(cancelled().into());
        }
        let n = reader.read(&mut buf).map_err(|e| t!("http.the_download_stopped_partway_check", e))?;
        if n == 0 {
            break;
        }
        take(&buf[..n])?;
        so_far += n as u64;
        if so_far > LIMIT {
            return Err(t!("http.the_download_is_bigger_than").into());
        }
    }
    if let Some(len) = expected {
        if so_far != len {
            return Err(t!("http.the_download_was_cut_off", so_far = size_text(so_far), total = size_text(len)));
        }
    }
    Ok(())
}

/// A file in a GitHub release, with the checksum GitHub lists for it. Some older ones have none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asset {
    pub url: String,
    pub sha256: Option<String>,
}

impl Asset {
    /// One of a release's "assets".
    pub fn read(v: &serde_json::Value) -> Asset {
        Asset { url: v["browser_download_url"].as_str().unwrap_or_default().into(), sha256: v["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|s| is_checksum(s)).map(str::to_string) }
    }

    pub fn get(&self, what: &str, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
        let data = http_get_with(&self.url, "application/octet-stream", 30, on_progress)?;
        match &self.sha256 {
            Some(sum) => checked(data, sum, what),
            None => Ok(data),
        }
    }
}

pub fn is_checksum(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sha256(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Only what was put online gets installed.
pub fn checked(data: Vec<u8>, sum: &str, what: &str) -> Result<Vec<u8>, String> {
    if sha256(&data).eq_ignore_ascii_case(sum) {
        Ok(data)
    } else {
        Err(t!("http.didnt_arrive_the_way_it", what))
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// "850 KB", "12.4 MB", "1.2 GB".
pub fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

fn agent(secs: u64) -> ureq::Agent {
    let b = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(secs.min(30))).timeout_read(Duration::from_secs(60)).redirects(10);
    #[cfg(not(windows))]
    let b = b.try_proxy_from_env(true);
    b.build()
}

/// In a test folder, http/<url with symbols as _> answers instead of the network. $PARTYUP_WEB is a
/// folder like that for a test where the rest of the system is real. With a file named "offline" there,
/// everything else fails. asked.log says what was asked for, and slow.txt how many
/// seconds an answer takes.
fn test_answer(url: &str) -> Option<Result<Vec<u8>, String>> {
    let dir = crate::sys::test_folder().map(|d| d.join("http")).or_else(|| std::env::var_os("PARTYUP_WEB").map(Into::into))?;
    let key: String = url.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("asked.log")) {
        let _ = std::io::Write::write_all(&mut f, format!("{url}\n").as_bytes());
    }
    if let Some(secs) = std::fs::read_to_string(dir.join("slow.txt")).ok().and_then(|t| t.trim().parse().ok()) {
        std::thread::sleep(Duration::from_secs_f32(secs));
    }
    let answer = std::fs::read(dir.join(key)).ok();
    answer.map(Ok).or_else(|| dir.join("offline").exists().then(|| Err(t!("http.couldnt_reach_offline_test", url = site(url)))))
}