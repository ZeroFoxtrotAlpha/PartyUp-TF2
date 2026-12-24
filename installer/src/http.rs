//! Downloads. Every request goes through here: one place for timeouts, progress, cancelling and
//! readable errors.

use std::io::Read;
use std::time::Duration;

/// What a cancelled download reports. The window shows it as "Cancelled", not as an error.
pub const CANCELLED: &str = "Cancelled.";

/// Big enough for the largest Northstar mods, small enough to stop a runaway download.
const LIMIT: u64 = 4 * 1024 * 1024 * 1024;

/// Who a download comes from, for error messages.
fn site(url: &str) -> &'static str {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    if host.ends_with("github.com") || host.ends_with("githubusercontent.com") {
        "GitHub"
    } else if host.ends_with("thunderstore.io") {
        "Thunderstore"
    } else if host.ends_with("northstar.tf") {
        "the Northstar server list"
    } else if host.ends_with("steampowered.com") {
        "Steam"
    } else {
        "the download site"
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
    #[cfg(not(windows))]
    if let Some(r) = dev_override(url) {
        return r;
    }
    let who = site(url);
    // No limit on the whole download, only on connecting and on each read stalling, so a big
    // file (Northstar is over 100 MB) on a slow connection still finishes.
    let resp = agent(secs).get(url).set("User-Agent", "PartyUp-Manager").set("Accept", accept).call().map_err(|e| match e {
        ureq::Error::Status(403 | 429, _) if who == "GitHub" => "GitHub is limiting how often this connection can check. Try again in a few minutes.".to_string(),
        ureq::Error::Status(404, _) => format!("{} doesn't have that file any more.", capital(who)),
        ureq::Error::Status(code, _) => format!("{} answered with error {code}.", capital(who)),
        ureq::Error::Transport(t) => format!("Couldn't reach {who} ({}).", t.kind()),
    })?;
    let expected: Option<u64> = resp.header("Content-Length").and_then(|v| v.trim().parse().ok());
    if expected.unwrap_or(0) > LIMIT {
        return Err("The download is bigger than expected, so it was stopped.".into());
    }
    let mut data = Vec::with_capacity(expected.unwrap_or(256 * 1024).min(256 * 1024 * 1024) as usize);
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        if !on_progress(data.len() as u64, expected) {
            return Err(CANCELLED.into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("The download stopped partway ({e}). Check your connection and try again."))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if data.len() as u64 > LIMIT {
            return Err("The download is bigger than expected, so it was stopped.".into());
        }
    }
    if let Some(len) = expected {
        if data.len() as u64 != len {
            return Err(format!("The download was cut off ({} of {}). Check your connection and try again.", size_text(data.len() as u64), size_text(len)));
        }
    }
    Ok(data)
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

/// Development only: $PARTYUP_DEV/http/<url with symbols as _> answers instead of the network, and
/// a file named "offline" there makes every request fail.
#[cfg(not(windows))]
fn dev_override(url: &str) -> Option<Result<Vec<u8>, String>> {
    let dir = crate::sys::dev_dir().join("http");
    let key: String = url.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if dir.join("offline").exists() {
        return Some(Err(format!("Couldn't reach {} (offline test).", site(url))));
    }
    std::fs::read(dir.join(key)).ok().map(Ok)
}
