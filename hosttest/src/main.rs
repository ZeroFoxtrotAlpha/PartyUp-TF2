//! PartyUp Host Test: can this PC host a Titanfall 2 / Northstar private match
//! without manual port forwarding?
//!
//! Checks, in order:
//!   1. This PC's local address
//!   2. Your public IPv4 address (asks api.ipify.org)
//!   3. Your router over UPnP: its internet-side (WAN) address, which reveals CGNAT or double NAT
//!   4. UPnP auto port forwarding: opens UDP 37015 for 60 seconds, then closes it again
//!   5. A public IPv6 address (asks api6.ipify.org)
//!   6. Whether UDP 37015 is free on this PC
//! Then it says which hosting options should work. Nothing is left changed on the router.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

const GAME_PORT: u16 = 37015;

fn main() {
    println!("PartyUp Host Test {}", env!("CARGO_PKG_VERSION"));
    println!("Checks whether this PC can host a Northstar private match without port forwarding.");
    println!("Nothing is changed permanently. This takes up to about 20 seconds.\n");

    let mut report = Report::default();

    // 1. local address
    step("This PC's local address");
    report.local = local_ipv4();
    match report.local {
        Some(ip) => ok(&ip.to_string()),
        None => bad("not found (are you online?)"),
    }

    // 2. public IPv4
    step("Your public IPv4 address");
    report.public = http_text("https://api.ipify.org").and_then(|t| t.trim().parse::<Ipv4Addr>().ok());
    match report.public {
        Some(ip) => ok(&ip.to_string()),
        None => bad("couldn't check (offline, or blocked by a firewall)"),
    }

    // 3. router over UPnP
    step("Your router (UPnP)");
    let gateway = igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(5)), ..Default::default() });
    match &gateway {
        Ok(gw) => {
            report.upnp_found = true;
            ok(&format!("found at {}", gw.addr));
            step("Router's internet-side (WAN) address");
            match gw.get_external_ip() {
                Ok(IpAddr::V4(wan)) => {
                    report.wan = Some(wan);
                    ok(&wan.to_string());
                }
                Ok(other) => ok(&other.to_string()),
                Err(e) => bad(&format!("router didn't say ({e})")),
            }
        }
        Err(_) => bad("no UPnP router answered (UPnP is off, or the router doesn't support it)"),
    }

    // 4. UPnP port mapping
    if let (Ok(gw), Some(local)) = (&gateway, report.local) {
        step(&format!("UPnP auto port forward (UDP {GAME_PORT}, 60 seconds)"));
        let addr = SocketAddr::new(IpAddr::V4(local), GAME_PORT);
        match gw.add_port(igd_next::PortMappingProtocol::UDP, GAME_PORT, addr, 60, "PartyUp host test") {
            Ok(()) => {
                report.upnp_mapped = true;
                ok("the router opened the port");
                let _ = gw.remove_port(igd_next::PortMappingProtocol::UDP, GAME_PORT);
                println!("      (closed it again)");
            }
            Err(e) => bad(&format!("the router refused ({e})")),
        }
    }

    // 5. IPv6
    step("Public IPv6 address");
    report.ipv6 = http_text("https://api6.ipify.org").map(|t| t.trim().to_string()).filter(|t| t.contains(':'));
    match &report.ipv6 {
        Some(ip) => ok(ip),
        None => bad("none (your connection is IPv4 only)"),
    }

    // 6. game port free
    step(&format!("UDP {GAME_PORT} free on this PC"));
    match UdpSocket::bind(("0.0.0.0", GAME_PORT)) {
        Ok(_) => ok("yes"),
        Err(_) => bad("in use (is Titanfall 2 or a Northstar server running?)"),
    }

    println!("\n========================================================");
    for line in report.verdict() {
        println!("{line}");
    }
    println!("========================================================");
    println!("\nPaste everything above into the PartyUp chat or a GitHub issue if you need help.");
    print!("Press Enter to close...");
    let _ = std::io::stdout().flush();
    let _ = std::io::stdin().read_line(&mut String::new());
}

#[derive(Default)]
struct Report {
    local: Option<Ipv4Addr>,
    public: Option<Ipv4Addr>,
    upnp_found: bool,
    wan: Option<Ipv4Addr>,
    upnp_mapped: bool,
    ipv6: Option<String>,
}

impl Report {
    fn verdict(&self) -> Vec<String> {
        let mut out = vec!["RESULT".to_string()];
        let cgnat = self.wan.map(is_cgnat).unwrap_or(false);
        let double_nat = self.wan.map(|w| is_private(w) && !is_cgnat(w)).unwrap_or(false);
        let mismatch = matches!((self.wan, self.public), (Some(w), Some(p)) if w != p && !cgnat && !double_nat);

        if cgnat {
            out.push("CGNAT: your internet provider shares one public address between many customers.".into());
            out.push("  Port forwarding and UPnP can't work. Use the Steam relay (planned), playit.gg,".into());
            out.push("  ZeroTier/Tailscale, or a rented server. You can also ask your ISP for a public IPv4.".into());
        } else if double_nat {
            out.push("DOUBLE NAT: there's another router in front of yours (e.g. ISP modem + your own router).".into());
            out.push("  Put the ISP modem in bridge mode, or forward the port on both. Otherwise use the".into());
            out.push("  Steam relay (planned), playit.gg or ZeroTier/Tailscale.".into());
        } else if mismatch {
            out.push("Your router's address doesn't match your public address: likely CGNAT or a VPN.".into());
            out.push("  If a VPN is on, turn it off and run this again.".into());
        } else if self.upnp_mapped {
            out.push("GOOD: UPnP works. PartyUp can open the port for you automatically (planned),".into());
            out.push("  and you keep normal Northstar sign-in and saved loadouts.".into());
            out.push("  If friends still can't join, check that Windows Firewall allows NorthstarLauncher.exe.".into());
        } else if self.upnp_found {
            out.push("UPnP is on but the router refused to open the port. Forward UDP 37015 by hand in".into());
            out.push("  your router's settings, or use the Steam relay (planned), playit.gg or ZeroTier.".into());
        } else if self.public.is_some() {
            out.push("No UPnP: turn on UPnP in your router's settings and run this again, or forward".into());
            out.push("  UDP 37015 by hand. Without either, use the Steam relay (planned), playit.gg or ZeroTier.".into());
        } else {
            out.push("Couldn't reach the internet, so nothing could be checked. Check your connection.".into());
        }
        if self.ipv6.is_some() {
            out.push("You have public IPv6, which can skip NAT entirely if your friends have it too.".into());
        }
        out
    }
}

fn step(name: &str) {
    print!("- {name}: ");
    let _ = std::io::stdout().flush();
}

fn ok(text: &str) {
    println!("OK  {text}");
}

fn bad(text: &str) {
    println!("--  {text}");
}

/// The address this PC uses to reach the internet (no packet is sent).
fn local_ipv4() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

fn http_text(url: &str) -> Option<String> {
    ureq::get(url).set("User-Agent", "PartyUp-HostTest").timeout(Duration::from_secs(6)).call().ok()?.into_string().ok()
}

/// 100.64.0.0/10, the shared address space ISPs use for CGNAT.
fn is_cgnat(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 100 && (64..=127).contains(&o[1])
}

fn is_private(ip: Ipv4Addr) -> bool {
    ip.is_private() || is_cgnat(ip) || ip.is_link_local()
}
