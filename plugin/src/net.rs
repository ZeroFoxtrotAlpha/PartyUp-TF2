//! Hosting a private match without port forwarding (helper only).
//!
//! Two ways, tried in this order by "Host Private Match":
//!   1. UPnP: ask the host's router to open UDP 37015. Northstar then works exactly as with
//!      manual port forwarding: the server is listed, members join through the server browser,
//!      and normal sign-in keeps everyone's loadouts.
//!   2. Steam relay: game traffic is carried over Steam's relay network (Steam Datagram Relay)
//!      with ISteamNetworkingMessages, so nothing needs to be reachable from the internet.
//!      Each member's helper opens a local UDP port; their game connects to 127.0.0.2:<port>,
//!      and the host's helper hands the packets to the listen server on 127.0.0.1:37015.
//!      Not 127.0.0.1 for the game: the engine treats that as its own local server and never
//!      sends real packets there. 127.0.0.2 is still this PC (Windows loops back all of 127/8).
//!      Direct connect needs ns_auth_allow_insecure 1 on the host, so loadouts reset.

use std::collections::{HashMap, HashSet};
use std::ffi::{c_int, c_void};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const GAME_PORT: u16 = 37015;
/// Steam networking-messages channel for game traffic.
const CHANNEL: c_int = 7;
/// k_nSteamNetworkingSend_Unreliable | NoNagle | AutoRestartBrokenSession
const SEND_FLAGS: c_int = 0 | 1 | 32;

pub const CB_SESSION_REQUEST: c_int = 1250 + 1;
pub const CB_SESSION_FAILED: c_int = 1250 + 2;

type P = *mut c_void;

/// SteamNetworkingIdentity holding a SteamID (k_ESteamNetworkingIdentityType_SteamID = 16).
#[repr(C, align(8))]
pub struct Identity([u8; 136]);

impl Identity {
    pub fn steam(id: u64) -> Identity {
        let mut b = [0u8; 136];
        b[0..4].copy_from_slice(&16i32.to_le_bytes());
        b[4..8].copy_from_slice(&8i32.to_le_bytes());
        b[8..16].copy_from_slice(&id.to_le_bytes());
        Identity(b)
    }
}

/// Steam ID from a SteamNetworkingIdentity at `offset` in a callback payload.
pub fn identity_at(data: &[u8], offset: usize) -> Option<u64> {
    let kind = i32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?);
    if kind != 16 {
        return None;
    }
    Some(u64::from_le_bytes(data.get(offset + 8..offset + 16)?.try_into().ok()?))
}

/// Opaque SteamNetworkingMessage_t; fields are read by offset (Steamworks SDK 1.5x+ layout).
#[repr(C)]
pub struct NetMsg {
    _private: [u8; 0],
}

/// The ISteamNetworkingMessages functions the tunnel needs. Plain function pointers, so it can
/// be used from the tunnel thread (the networking interfaces are thread safe).
#[derive(Clone, Copy)]
pub struct RelayApi {
    pub msgs: P,
    pub utils: P,
    pub send: unsafe extern "C" fn(P, *const Identity, *const c_void, u32, c_int, c_int) -> c_int,
    pub recv: unsafe extern "C" fn(P, c_int, *mut *mut NetMsg, c_int) -> c_int,
    pub accept: unsafe extern "C" fn(P, *const Identity) -> bool,
    pub close: unsafe extern "C" fn(P, *const Identity) -> bool,
    pub release: unsafe extern "C" fn(*mut NetMsg),
    pub init_relay: unsafe extern "C" fn(P),
}
unsafe impl Send for RelayApi {}
unsafe impl Sync for RelayApi {}

impl RelayApi {
    /// Sends over the relay; returns Steam's EResult (1 = OK).
    fn send_to(&self, user: u64, data: &[u8]) -> c_int {
        let id = Identity::steam(user);
        unsafe { (self.send)(self.msgs, &id, data.as_ptr() as *const c_void, data.len() as u32, SEND_FLAGS, CHANNEL) }
    }

    fn send_counted(&self, user: u64, data: &[u8], stats: &RelayStats) {
        let r = self.send_to(user, data);
        if r == 1 {
            stats.sent.fetch_add(1, Ordering::Relaxed);
        } else {
            stats.send_errors.fetch_add(1, Ordering::Relaxed);
            stats.last_send_error.store(r.max(0) as u64, Ordering::Relaxed);
        }
    }

    /// Calls `f(sender, payload)` for each waiting message.
    fn receive(&self, mut f: impl FnMut(u64, &[u8])) -> usize {
        let mut batch: [*mut NetMsg; 64] = [std::ptr::null_mut(); 64];
        let n = unsafe { (self.recv)(self.msgs, CHANNEL, batch.as_mut_ptr(), batch.len() as c_int) };
        let n = n.max(0) as usize;
        for &m in &batch[..n] {
            if m.is_null() {
                continue;
            }
            unsafe {
                let base = m as *const u8;
                let data = *(base as *const *const u8);
                let size = *(base.add(8) as *const c_int);
                // m_identityPeer starts at 16; its Steam ID is 8 bytes in.
                let kind = *(base.add(16) as *const i32);
                let sender = if kind == 16 { *(base.add(24) as *const u64) } else { 0 };
                if !data.is_null() && size > 0 && sender != 0 {
                    f(sender, std::slice::from_raw_parts(data, size as usize));
                }
                (self.release)(m);
            }
        }
        n
    }

    pub fn accept(&self, user: u64) {
        let id = Identity::steam(user);
        unsafe { (self.accept)(self.msgs, &id) };
    }

    pub fn close(&self, user: u64) {
        let id = Identity::steam(user);
        unsafe { (self.close)(self.msgs, &id) };
    }

    pub fn init_relay(&self) {
        unsafe { (self.init_relay)(self.utils) };
    }
}

/// Makes Sleep(1) last about 1 ms instead of ~15 ms for this process, so the tunnel adds
/// almost no delay.
fn fine_timer() {
    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(period: u32) -> u32;
    }
    unsafe { timeBeginPeriod(1) };
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---------------------------------------------------------------- the tunnel

/// Packet counts, so a failed relay connection says where packets stop.
#[derive(Default)]
pub struct RelayStats {
    /// UDP packets from the local game (member) or listen server (host).
    pub from_local: AtomicU64,
    /// Sent over the Steam relay.
    pub sent: AtomicU64,
    /// Received over the Steam relay.
    pub received: AtomicU64,
    /// Received from someone not allowed through (host side).
    pub refused: AtomicU64,
    /// Steam refused to send (non-OK result).
    pub send_errors: AtomicU64,
    pub last_send_error: AtomicU64,
}

impl RelayStats {
    pub fn summary(&self) -> String {
        let g = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let mut out = format!("local {} / relay out {} / relay in {}", g(&self.from_local), g(&self.sent), g(&self.received));
        if g(&self.refused) > 0 {
            out.push_str(&format!(" / refused {}", g(&self.refused)));
        }
        if g(&self.send_errors) > 0 {
            out.push_str(&format!(" / send errors {} (Steam result {})", g(&self.send_errors), g(&self.last_send_error)));
        }
        out
    }
}

/// The address the member's game connects to (see the note at the top).
pub const MEMBER_ADDR: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// This PC's own addresses (the LAN address the default route uses), for the member's filter.
fn own_addresses() -> Vec<IpAddr> {
    let mut out = vec![];
    if let Ok(s) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        if s.connect((Ipv4Addr::new(1, 1, 1, 1), 53)).is_ok() {
            if let Ok(a) = s.local_addr() {
                out.push(a.ip());
            }
        }
    }
    out
}

pub struct Tunnel {
    pub stats: Arc<RelayStats>,
    stop: Arc<AtomicBool>,
    /// Members allowed through (host side).
    allowed: Arc<Mutex<HashSet<u64>>>,
    /// Local UDP port the game connects to (member side).
    port: Arc<AtomicU16>,
    /// When a packet last came back from the other side (ms since epoch).
    last_reply: Arc<AtomicU64>,
    pub peer: u64, // the host's Steam ID (member side), 0 on the host
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Tunnel {
    /// Host side: hands each allowed member's packets to the listen server on 37015.
    pub fn host(api: RelayApi, allowed: HashSet<u64>) -> Tunnel {
        let stop = Arc::new(AtomicBool::new(false));
        let allowed = Arc::new(Mutex::new(allowed));
        let last_reply = Arc::new(AtomicU64::new(0));
        let stats = Arc::new(RelayStats::default());
        let (s, a, r, st) = (stop.clone(), allowed.clone(), last_reply.clone(), stats.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            let server = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), GAME_PORT);
            let mut peers: HashMap<u64, UdpSocket> = HashMap::new();
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let allowed_now = a.lock().map(|g| g.clone()).unwrap_or_default();
                let mut busy = api.receive(|from, data| {
                    if !allowed_now.contains(&from) {
                        st.refused.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                    st.received.fetch_add(1, Ordering::Relaxed);
                    let sock = peers.entry(from).or_insert_with(|| {
                        // From 127.0.0.2, so the listen server sees an ordinary remote client.
                        let sock = UdpSocket::bind((MEMBER_ADDR, 0))
                            .or_else(|_| UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)))
                            .expect("local UDP socket");
                        let _ = sock.connect(server);
                        let _ = sock.set_nonblocking(true);
                        sock
                    });
                    let _ = sock.send(data);
                    r.store(now_ms(), Ordering::Relaxed);
                }) > 0;
                for (user, sock) in &peers {
                    while let Ok(n) = sock.recv(&mut buf) {
                        st.from_local.fetch_add(1, Ordering::Relaxed);
                        api.send_counted(*user, &buf[..n], &st);
                        busy = true;
                    }
                }
                // Drop members who left the party.
                peers.retain(|user, _| {
                    let keep = allowed_now.contains(user);
                    if !keep {
                        api.close(*user);
                    }
                    keep
                });
                if !busy {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            for user in peers.keys() {
                api.close(*user);
            }
        });
        Tunnel { stats, stop, allowed, port: Arc::new(AtomicU16::new(GAME_PORT)), last_reply, peer: 0, thread: Some(thread) }
    }

    /// Member side: opens a local UDP port for the game and carries it to the host.
    pub fn member(api: RelayApi, host: u64) -> Result<Tunnel, String> {
        // Every local address, so the game can reach it as 127.0.0.2 or by this PC's LAN address
        // (a manual fallback). Packets from anywhere but this PC are dropped below.
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| format!("couldn't open a local port ({e})"))?;
        let own = own_addresses();
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = Arc::new(AtomicU16::new(sock.local_addr().map(|a| a.port()).unwrap_or(0)));
        let stop = Arc::new(AtomicBool::new(false));
        let last_reply = Arc::new(AtomicU64::new(0));
        let stats = Arc::new(RelayStats::default());
        let (s, r, st) = (stop.clone(), last_reply.clone(), stats.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            let mut game: Option<SocketAddr> = None;
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let mut busy = false;
                while let Ok((n, from)) = sock.recv_from(&mut buf) {
                    if !from.ip().is_loopback() && !own.contains(&from.ip()) {
                        continue;
                    }
                    game = Some(from);
                    st.from_local.fetch_add(1, Ordering::Relaxed);
                    api.send_counted(host, &buf[..n], &st);
                    busy = true;
                }
                busy |= api.receive(|from, data| {
                    if from != host {
                        st.refused.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                    st.received.fetch_add(1, Ordering::Relaxed);
                    r.store(now_ms(), Ordering::Relaxed);
                    if let Some(g) = game {
                        let _ = sock.send_to(data, g);
                    }
                }) > 0;
                if !busy {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            api.close(host);
        });
        Ok(Tunnel { stats, stop, allowed: Arc::new(Mutex::new(HashSet::new())), port, last_reply, peer: host, thread: Some(thread) })
    }

    pub fn set_allowed(&self, users: HashSet<u64>) {
        if let Ok(mut g) = self.allowed.lock() {
            *g = users;
        }
    }

    pub fn is_allowed(&self, user: u64) -> bool {
        self.allowed.lock().map(|g| g.contains(&user)).unwrap_or(false)
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    /// True if the other side answered in the last few seconds.
    pub fn alive(&self) -> bool {
        let last = self.last_reply.load(Ordering::Relaxed);
        last != 0 && now_ms().saturating_sub(last) < 5000
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// ---------------------------------------------------------------- UPnP

pub enum UpnpResult {
    Opened { external: String, local: Ipv4Addr },
    Failed(String),
}

/// Starts opening UDP 37015 on the router in the background (discovery takes a few seconds).
pub fn upnp_open() -> mpsc::Receiver<UpnpResult> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(upnp_open_now());
    });
    rx
}

fn upnp_open_now() -> UpnpResult {
    let Some(local) = local_ipv4() else { return UpnpResult::Failed("this PC isn't online".into()) };
    let gw = match igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(4)), ..Default::default() }) {
        Ok(gw) => gw,
        Err(_) => return UpnpResult::Failed("no UPnP router answered (UPnP is off or unsupported)".into()),
    };
    let external = match gw.get_external_ip() {
        Ok(IpAddr::V4(ip)) => {
            if is_private_or_cgnat(ip) {
                return UpnpResult::Failed(format!("your router's internet address is {ip}, so there's CGNAT or another router in front of it"));
            }
            ip.to_string()
        }
        Ok(ip) => ip.to_string(),
        Err(e) => return UpnpResult::Failed(format!("the router didn't give its address ({e})")),
    };
    let addr = SocketAddr::new(IpAddr::V4(local), GAME_PORT);
    // Some routers only take a lease time, others only "forever" (0).
    let mut last = String::new();
    for lease in [7200, 0] {
        match gw.add_port(igd_next::PortMappingProtocol::UDP, GAME_PORT, addr, lease, "PartyUp private match") {
            Ok(()) => return UpnpResult::Opened { external, local },
            Err(e) => last = e.to_string(),
        }
    }
    UpnpResult::Failed(format!("the router refused to open the port ({last})"))
}

/// Closes UDP 37015 again (best effort, in the background).
pub fn upnp_close() {
    std::thread::spawn(|| {
        if let Ok(gw) = igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(3)), ..Default::default() }) {
            let _ = gw.remove_port(igd_next::PortMappingProtocol::UDP, GAME_PORT);
        }
    });
}

fn local_ipv4() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

fn is_private_or_cgnat(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private() || ip.is_link_local() || (o[0] == 100 && (64..=127).contains(&o[1]))
}

// ---------------------------------------------------------------- network check (in-game HostTest)

/// Runs the "can I host?" checks in the background. `relay` says whether the Steam relay API is
/// available; `hosting_upnp` skips the port test while we already hold the port open.
pub fn network_check(relay: bool, hosting_upnp: bool) -> mpsc::Receiver<Vec<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(network_check_now(relay, hosting_upnp));
    });
    rx
}

fn http_text(url: &str) -> Option<String> {
    ureq::get(url).set("User-Agent", "PartyUp").timeout(Duration::from_secs(6)).call().ok()?.into_string().ok()
}

fn network_check_now(relay: bool, hosting_upnp: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let local = local_ipv4();
    lines.push(format!("This PC: {}", local.map(|i| i.to_string()).unwrap_or_else(|| "not found (are you online?)".into())));
    let public = http_text("https://api.ipify.org").and_then(|t| t.trim().parse::<Ipv4Addr>().ok());
    lines.push(format!("Public IPv4: {}", public.map(|i| i.to_string()).unwrap_or_else(|| "couldn't check".into())));

    let gw = igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(4)), ..Default::default() }).ok();
    let mut wan: Option<Ipv4Addr> = None;
    let mut mapped = false;
    match &gw {
        Some(gw) => {
            match gw.get_external_ip() {
                Ok(IpAddr::V4(ip)) => {
                    wan = Some(ip);
                    lines.push(format!("Router (UPnP): found, internet address {ip}"));
                }
                _ => lines.push("Router (UPnP): found, but it didn't give its address".into()),
            }
            if hosting_upnp {
                mapped = true;
                lines.push(format!("UPnP port test: UDP {GAME_PORT} is already open (you're hosting)"));
            } else if let Some(l) = local {
                let addr = SocketAddr::new(IpAddr::V4(l), GAME_PORT);
                match gw.add_port(igd_next::PortMappingProtocol::UDP, GAME_PORT, addr, 60, "PartyUp network check") {
                    Ok(()) => {
                        mapped = true;
                        let _ = gw.remove_port(igd_next::PortMappingProtocol::UDP, GAME_PORT);
                        lines.push(format!("UPnP port test: the router opened UDP {GAME_PORT} (closed it again)"));
                    }
                    Err(e) => lines.push(format!("UPnP port test: the router refused ({e})")),
                }
            }
        }
        None => lines.push("Router (UPnP): no answer (UPnP is off or unsupported)".into()),
    }
    let ipv6 = http_text("https://api6.ipify.org").map(|t| t.trim().to_string()).filter(|t| t.contains(':'));
    lines.push(format!("Public IPv6: {}", if ipv6.is_some() { "yes" } else { "no" }));
    lines.push(format!("Steam relay: {}", if relay { "available" } else { "not available with this Steam version" }));

    // Verdict
    let cgnat = wan.map(|w| { let o = w.octets(); o[0] == 100 && (64..=127).contains(&o[1]) }).unwrap_or(false);
    let double_nat = wan.map(|w| (w.is_private() || w.is_link_local()) && !cgnat).unwrap_or(false);
    lines.push(String::new());
    let host_with = if relay { "Host Private Match uses the Steam relay instead (no port forwarding, loadouts reset)." } else { "Use port forwarding, playit.gg or ZeroTier." };
    if public.is_none() && gw.is_none() {
        lines.push("RESULT: couldn't reach the internet, so nothing could be checked.".into());
    } else if cgnat {
        lines.push(format!("RESULT: CGNAT. Your provider shares one public address, so UPnP and port forwarding can't work. {host_with}"));
    } else if double_nat {
        lines.push(format!("RESULT: double NAT (another router in front of yours). Put the modem in bridge mode, or: {host_with}"));
    } else if mapped {
        lines.push("RESULT: GOOD. UPnP works: Host Private Match opens the port for you, with normal sign-in and saved loadouts.".into());
    } else if gw.is_some() {
        lines.push(format!("RESULT: UPnP is on but refused the port. Forward UDP {GAME_PORT} by hand, or: {host_with}"));
    } else {
        lines.push(format!("RESULT: no UPnP. Turn UPnP on in your router, or forward UDP {GAME_PORT} by hand. Otherwise: {host_with}"));
    }
    lines
}

#[allow(dead_code)]
pub fn since(t: Instant) -> u64 {
    t.elapsed().as_secs()
}
