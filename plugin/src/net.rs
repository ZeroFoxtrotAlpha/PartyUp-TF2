//! Hosting a private match without port forwarding (helper only), through the Steam relay.
//!
//! Game traffic is carried over Steam's relay network (Steam Datagram Relay) with
//! ISteamNetworkingMessages, so nothing needs to be reachable from the internet and nobody
//! sees anyone's IP. Each member's helper opens a local UDP port on 127.0.0.2; their game
//! connects to 127.0.0.2:<port>, and the host's helper hands the packets to the listen server
//! on 127.0.0.1:37015 (from 127.0.0.2, so the server sees an ordinary remote client).
//!
//! Why 127.0.0.2: the engine treats 127.0.0.1 as its own local server and never sends real
//! packets there, and it only accepts answers from the exact address it connected to.
//! 127.0.0.2 is still this PC (Windows loops back all of 127/8).
//! Members connect without master-server sign-in (ns_auth_allow_insecure 1); the scripts bring
//! their loadouts along (ui/partyup_loadouts.nut).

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
const SEND_FLAGS: c_int = 1 | 32;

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
    /// (messages, user, SteamNetConnectionInfo_t* or null, SteamNetConnectionRealTimeStatus_t*)
    pub session_info: Option<unsafe extern "C" fn(P, *const Identity, *mut c_void, *mut c_void) -> c_int>,
}
unsafe impl Send for RelayApi {}
unsafe impl Sync for RelayApi {}

impl RelayApi {
    /// Sends over the relay; returns Steam's EResult (1 = OK).
    fn send_to(&self, user: u64, data: &[u8]) -> c_int {
        self.send_on(user, data, CHANNEL, SEND_FLAGS)
    }

    pub fn send_on(&self, user: u64, data: &[u8], channel: c_int, flags: c_int) -> c_int {
        let id = Identity::steam(user);
        unsafe { (self.send)(self.msgs, &id, data.as_ptr() as *const c_void, data.len() as u32, flags, channel) }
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
    fn receive(&self, f: impl FnMut(u64, &[u8])) -> usize {
        self.receive_on(CHANNEL, f)
    }

    pub fn receive_on(&self, channel: c_int, mut f: impl FnMut(u64, &[u8])) -> usize {
        let mut batch: [*mut NetMsg; 64] = [std::ptr::null_mut(); 64];
        let n = unsafe { (self.recv)(self.msgs, channel, batch.as_mut_ptr(), batch.len() as c_int) };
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

    /// Round-trip time to a member over the relay in ms, or -1 if there's no open connection.
    pub fn ping(&self, user: u64) -> i32 {
        const CONNECTED: c_int = 3;
        let Some(info) = self.session_info else { return -1 };
        let id = Identity::steam(user);
        // SteamNetConnectionRealTimeStatus_t is about 120 bytes: state, then ping, as ints.
        let mut status = [0i32; 128];
        let state = unsafe { info(self.msgs, &id, std::ptr::null_mut(), status.as_mut_ptr() as *mut c_void) };
        if state == CONNECTED && (0..10_000).contains(&status[1]) { status[1] } else { -1 }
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

/// Member -> host when a tunnel opens: HELLO + an 8-byte tunnel id, resent until the host
/// answers with ACK. A new id gets that member a fresh socket on the host (the game ignores a
/// reconnect from an address it just dropped), and the ACK tells the member the relay is up
/// before its game tries to connect (a cold relay made the first connect time out).
/// Game packets never start with these.
const HELLO: &[u8] = b"\xffPARTYUP_HELLO\xff";
const ACK: &[u8] = b"\xffPARTYUP_ACK\xff";

/// The address the member's game connects to (see the note at the top).
pub const MEMBER_ADDR: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

pub struct Tunnel {
    pub stats: Arc<RelayStats>,
    stop: Arc<AtomicBool>,
    /// Members allowed through (host side).
    allowed: Arc<Mutex<HashSet<u64>>>,
    /// Local UDP port the game connects to (member side).
    port: Arc<AtomicU16>,
    /// When a packet last came back from the other side (ms since epoch).
    last_reply: Arc<AtomicU64>,
    /// Members whose game just opened a tunnel to us (host side), for the notice.
    joined: Arc<Mutex<Vec<u64>>>,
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
        let joined = Arc::new(Mutex::new(Vec::new()));
        let (s, a, r, st, j) = (stop.clone(), allowed.clone(), last_reply.clone(), stats.clone(), joined.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            let server = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), GAME_PORT);
            // Each member gets its own local socket, so the listen server sees one address per
            // member. When a member opens a fresh tunnel (to rejoin after a kick or crash) it
            // says so with NEW_TUNNEL, and gets a fresh socket too: the game ignores a
            // reconnect from an address it just dropped.
            let mut peers: HashMap<u64, UdpSocket> = HashMap::new();
            let mut tunnel_ids: HashMap<u64, Vec<u8>> = HashMap::new();
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let allowed_now = a.lock().map(|g| g.clone()).unwrap_or_default();
                let mut busy = api.receive(|from, data| {
                    if !allowed_now.contains(&from) {
                        st.refused.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                    st.received.fetch_add(1, Ordering::Relaxed);
                    if let Some(id) = data.strip_prefix(HELLO) {
                        if tunnel_ids.get(&from).map(|old| old.as_slice() != id).unwrap_or(true) {
                            peers.remove(&from);
                            tunnel_ids.insert(from, id.to_vec());
                            if let Ok(mut g) = j.lock() {
                                g.push(from);
                            }
                        }
                        api.send_to(from, ACK);
                        return;
                    }
                    if !peers.contains_key(&from) {
                        // From 127.0.0.2, so the listen server sees an ordinary remote client. If
                        // Windows has no port to give right now, their next packet tries again.
                        let Ok(sock) = UdpSocket::bind((MEMBER_ADDR, 0)).or_else(|_| UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))) else { return };
                        if sock.connect(server).and_then(|_| sock.set_nonblocking(true)).is_err() {
                            return;
                        }
                        peers.insert(from, sock);
                    }
                    let _ = peers[&from].send(data);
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
                tunnel_ids.retain(|user, _| allowed_now.contains(user));
                if !busy {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            for user in peers.keys() {
                api.close(*user);
            }
        });
        Tunnel { stats, stop, allowed, port: Arc::new(AtomicU16::new(GAME_PORT)), last_reply, joined, peer: 0, thread: Some(thread) }
    }

    /// Member side: opens a local UDP port for the game and carries it to the host.
    pub fn member(api: RelayApi, host: u64) -> Result<Tunnel, String> {
        // Bound to 127.0.0.2 itself, not every address: the game only accepts answers from the
        // exact address it connected to, and an any-address socket answers from 127.0.0.1.
        let sock = UdpSocket::bind((MEMBER_ADDR, 0)).map_err(|e| format!("couldn't open a local port ({e})"))?;
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = Arc::new(AtomicU16::new(sock.local_addr().map(|a| a.port()).unwrap_or(0)));
        let stop = Arc::new(AtomicBool::new(false));
        let last_reply = Arc::new(AtomicU64::new(0));
        let stats = Arc::new(RelayStats::default());
        let (s, r, st) = (stop.clone(), last_reply.clone(), stats.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            let mut hello = HELLO.to_vec();
            hello.extend_from_slice(&(now_ms() ^ ((std::process::id() as u64) << 40)).to_le_bytes());
            let mut acked = false;
            let mut last_hello: Option<Instant> = None;
            let mut game: Option<SocketAddr> = None;
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let mut busy = false;
                if !acked && last_hello.map(|t| t.elapsed() >= Duration::from_millis(250)).unwrap_or(true) {
                    api.send_to(host, &hello);
                    last_hello = Some(Instant::now());
                }
                while let Ok((n, from)) = sock.recv_from(&mut buf) {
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
                    r.store(now_ms(), Ordering::Relaxed);
                    if data == ACK {
                        acked = true;
                        return;
                    }
                    st.received.fetch_add(1, Ordering::Relaxed);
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
        Ok(Tunnel { stats, stop, allowed: Arc::new(Mutex::new(HashSet::new())), port, last_reply, joined: Arc::default(), peer: host, thread: Some(thread) })
    }

    pub fn set_allowed(&self, users: HashSet<u64>) {
        if let Ok(mut g) = self.allowed.lock() {
            *g = users;
        }
    }

    pub fn is_allowed(&self, user: u64) -> bool {
        self.allowed.lock().map(|g| g.contains(&user)).unwrap_or(false)
    }

    /// Members who opened a tunnel since the last call.
    pub fn take_joined(&self) -> Vec<u64> {
        self.joined.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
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

// ---------------------------------------------------------------- network check

/// The in-game "Check My Network": hosting only uses the Steam relay now, so all it needs to
/// know is whether this PC is online and the relay is there.
pub fn network_check(relay: bool) -> mpsc::Receiver<Vec<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(network_check_now(relay));
    });
    rx
}

fn network_check_now(relay: bool) -> Vec<String> {
    let online = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("1.1.1.1:53").map(|_| s)).is_ok();
    let mut lines = vec![
        format!("This PC: {}", if online { "online" } else { "no network route (are you online?)" }),
        format!("Steam relay: {}", if relay { "available" } else { "not available with this Steam version" }),
        String::new(),
    ];
    lines.push(
        if !online {
            "RESULT: you don't seem to be online, so nobody can join you."
        } else if relay {
            "RESULT: GOOD. Host Private Match runs through the Steam relay: no port forwarding, no router settings. Party members join automatically."
        } else {
            "RESULT: the Steam relay isn't available with this Steam version, so you can't host. Update Steam and restart the game."
        }
        .into(),
    );
    lines
}
