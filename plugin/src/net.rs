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
//!
//! A member can have others next to them on the couch, each with a hidden copy of the game (split/). They
//! all come through the member's connection, each on a channel of their own, so the host's match sees a
//! player for each of them. A host with an older PartyUp doesn't listen there and never answers.

use std::collections::{HashMap, HashSet};
use std::ffi::{c_int, c_void};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn game_port() -> u16 {
    static PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *PORT.get_or_init(|| std::env::var("PARTYUP_GAME_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(37015))
}
/// How many can play on one couch.
pub const SEATS: usize = 4;
/// Steam networking-messages channels for game traffic: the member's own, then the others on their couch.
/// 8 is voice and 9 is loadouts.
const CHANNELS: [c_int; SEATS] = [7, 10, 11, 12];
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
    pub fn send_on(&self, user: u64, data: &[u8], channel: c_int, flags: c_int) -> c_int {
        let id = Identity::steam(user);
        unsafe { (self.send)(self.msgs, &id, data.as_ptr() as *const c_void, data.len() as u32, flags, channel) }
    }

    fn send_counted(&self, user: u64, seat: usize, data: &[u8], stats: &RelayStats) {
        let r = self.send_on(user, data, CHANNELS[seat], SEND_FLAGS);
        if r == 1 {
            stats.sent.fetch_add(1, Ordering::Relaxed);
        } else {
            stats.send_errors.fetch_add(1, Ordering::Relaxed);
            stats.last_send_error.store(r.max(0) as u64, Ordering::Relaxed);
        }
    }

    /// Calls `f(sender, payload)` for each waiting message.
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

/// The host's answer. Somebody on a couch comes back through the same port, so there it also says which
/// hello it's for: a late answer to the last one doesn't count.
fn ack(seat: usize, id: &[u8]) -> Vec<u8> {
    if seat == 0 { ACK.to_vec() } else { [ACK, id].concat() }
}

/// The address the member's game connects to (see the note at the top).
pub const MEMBER_ADDR: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// How a member's helper says hello for one player's new way in.
fn hello(n: u64) -> Vec<u8> {
    let mut h = HELLO.to_vec();
    h.extend_from_slice(&(now_ms().wrapping_add(n) ^ ((std::process::id() as u64) << 40)).to_le_bytes());
    h
}

/// One player's way to the host: a port on this PC for their copy of the game.
struct Way {
    sock: UdpSocket,
    port: u16,
    hello: Vec<u8>,
    acked: bool,
    asked: Option<Instant>,
    game: Option<SocketAddr>,
}

impl Way {
    fn open() -> std::io::Result<Way> {
        // Bound to 127.0.0.2 itself, not every address: the game only accepts answers from the
        // exact address it connected to, and an any-address socket answers from 127.0.0.1.
        let sock = UdpSocket::bind((MEMBER_ADDR, 0))?;
        sock.set_nonblocking(true)?;
        let port = sock.local_addr()?.port();
        Ok(Way { sock, port, hello: hello(0), acked: false, asked: None, game: None })
    }

    /// Somebody on the couch connects again: their hidden copy comes from a new address then, and the
    /// host's match needs one, too. Until the host knows, nothing goes through.
    fn from(&mut self, game: SocketAddr) {
        if self.game.is_some_and(|g| g != game) {
            self.hello = hello(game.port() as u64);
            (self.acked, self.asked) = (false, None);
        }
        self.game = Some(game);
    }
}

pub struct Tunnel {
    pub stats: Arc<RelayStats>,
    stop: Arc<AtomicBool>,
    /// Members allowed through (host side).
    allowed: Arc<Mutex<HashSet<u64>>>,
    /// Local UDP port the game connects to (member side).
    port: u16,
    /// Who else sits on the couch, one bit for each (member side), or whether any member has somebody
    /// there (host side).
    couch: Arc<AtomicU8>,
    /// The others' ports. 0 until the host has answered.
    ways: Arc<[AtomicU16; SEATS]>,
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
        Tunnel::host_at(api, allowed, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), game_port()))
    }

    fn host_at(api: RelayApi, allowed: HashSet<u64>, server: SocketAddr) -> Tunnel {
        let stop = Arc::new(AtomicBool::new(false));
        let allowed = Arc::new(Mutex::new(allowed));
        let last_reply = Arc::new(AtomicU64::new(0));
        let stats = Arc::new(RelayStats::default());
        let joined = Arc::new(Mutex::new(Vec::new()));
        let couch = Arc::new(AtomicU8::new(0));
        let (s, a, r, st, j, c) = (stop.clone(), allowed.clone(), last_reply.clone(), stats.clone(), joined.clone(), couch.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            // Each player gets their own local socket, so the listen server sees one address per
            // player. When a member opens a fresh tunnel (to rejoin after a kick or crash) it
            // says so with NEW_TUNNEL, and gets a fresh socket too: the game ignores a
            // reconnect from an address it just dropped.
            let mut peers: HashMap<(u64, usize), UdpSocket> = HashMap::new();
            let mut tunnel_ids: HashMap<(u64, usize), Vec<u8>> = HashMap::new();
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let allowed_now = a.lock().map(|g| g.clone()).unwrap_or_default();
                let mut busy = false;
                let channels = if c.load(Ordering::Relaxed) != 0 { SEATS } else { 1 };
                for seat in 0..channels {
                    busy |= api.receive_on(CHANNELS[seat], |from, data| {
                        if !allowed_now.contains(&from) {
                            st.refused.fetch_add(1, Ordering::Relaxed);
                            return;
                        }
                        let who = (from, seat);
                        st.received.fetch_add(1, Ordering::Relaxed);
                        if let Some(id) = data.strip_prefix(HELLO) {
                            if tunnel_ids.get(&who).map(|old| old.as_slice() != id).unwrap_or(true) {
                                peers.remove(&who);
                                tunnel_ids.insert(who, id.to_vec());
                                if let Some(mut g) = j.lock().ok().filter(|_| seat == 0) {
                                    g.push(from);
                                }
                            }
                            api.send_on(from, &ack(seat, id), CHANNELS[seat], SEND_FLAGS);
                            return;
                        }
                        if !peers.contains_key(&who) {
                            // From 127.0.0.2, so the listen server sees an ordinary remote client. If
                            // Windows has no port to give right now, their next packet tries again.
                            let Ok(sock) = UdpSocket::bind((MEMBER_ADDR, 0)).or_else(|_| UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))) else { return };
                            if sock.connect(server).and_then(|_| sock.set_nonblocking(true)).is_err() {
                                return;
                            }
                            peers.insert(who, sock);
                        }
                        let _ = peers[&who].send(data);
                        r.store(now_ms(), Ordering::Relaxed);
                    }) > 0;
                }
                for ((user, seat), sock) in &peers {
                    while let Ok(n) = sock.recv(&mut buf) {
                        st.from_local.fetch_add(1, Ordering::Relaxed);
                        api.send_counted(*user, *seat, &buf[..n], &st);
                        busy = true;
                    }
                }
                // Drop members who left the party, with everybody on their couch.
                peers.retain(|(user, _), _| {
                    let keep = allowed_now.contains(user);
                    if !keep {
                        api.close(*user);
                    }
                    keep
                });
                tunnel_ids.retain(|(user, _), _| allowed_now.contains(user));
                if !busy {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            for (user, _) in peers.keys() {
                api.close(*user);
            }
        });
        Tunnel { stats, stop, allowed, port: game_port(), couch, ways: Arc::default(), last_reply, joined, peer: 0, thread: Some(thread) }
    }

    /// Member side: opens a local UDP port for the game and carries it to the host. Everybody else on the
    /// couch gets one for their copy as soon as they're there.
    pub fn member(api: RelayApi, host: u64) -> Result<Tunnel, String> {
        let own = Way::open().map_err(|e| t!("net.couldnt_open_a_local_port", e))?;
        let port = own.port;
        let stop = Arc::new(AtomicBool::new(false));
        let last_reply = Arc::new(AtomicU64::new(0));
        let stats = Arc::new(RelayStats::default());
        let couch = Arc::new(AtomicU8::new(0));
        let ports: Arc<[AtomicU16; SEATS]> = Arc::default();
        let (s, r, st, c, p) = (stop.clone(), last_reply.clone(), stats.clone(), couch.clone(), ports.clone());
        let thread = std::thread::spawn(move || {
            fine_timer();
            api.init_relay();
            let mut ways: [Option<Way>; SEATS] = [Some(own), None, None, None];
            let mut buf = vec![0u8; 65536];
            while !s.load(Ordering::Relaxed) {
                let mut busy = false;
                let here = c.load(Ordering::Relaxed);
                for (seat, place) in ways.iter_mut().enumerate() {
                    if seat > 0 && (here >> seat & 1 == 1) != place.is_some() {
                        *place = if place.is_none() { Way::open().ok() } else { None };
                        p[seat].store(0, Ordering::Relaxed);
                    }
                    let Some(w) = place else { continue };
                    if !w.acked && w.asked.map(|t| t.elapsed() >= Duration::from_millis(250)).unwrap_or(true) {
                        api.send_on(host, &w.hello, CHANNELS[seat], SEND_FLAGS);
                        w.asked = Some(Instant::now());
                    }
                    while let Ok((n, from)) = w.sock.recv_from(&mut buf) {
                        if seat == 0 {
                            w.game = Some(from);
                        } else {
                            w.from(from);
                        }
                        busy = true;
                        st.from_local.fetch_add(1, Ordering::Relaxed);
                        if seat == 0 || w.acked {
                            api.send_counted(host, seat, &buf[..n], &st);
                        }
                    }
                    busy |= api.receive_on(CHANNELS[seat], |from, data| {
                        if from != host {
                            st.refused.fetch_add(1, Ordering::Relaxed);
                            return;
                        }
                        r.store(now_ms(), Ordering::Relaxed);
                        if data.starts_with(ACK) {
                            if data == ack(seat, &w.hello[HELLO.len()..]) {
                                w.acked = true;
                                p[seat].store(w.port, Ordering::Relaxed);
                            }
                            return;
                        }
                        st.received.fetch_add(1, Ordering::Relaxed);
                        if let Some(g) = w.game {
                            let _ = w.sock.send_to(data, g);
                        }
                    }) > 0;
                }
                if !busy {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            api.close(host);
        });
        Ok(Tunnel { stats, stop, allowed: Arc::new(Mutex::new(HashSet::new())), port, couch, ways: ports, last_reply, joined: Arc::default(), peer: host, thread: Some(thread) })
    }

    /// Who else is on this couch, one bit for each seat (member side), or whether a member has somebody
    /// there (host side).
    pub fn set_couch(&self, seats: u8) {
        self.couch.store(seats, Ordering::Relaxed);
    }

    /// Where the hidden copy of somebody on this couch connects. 0: the host hasn't answered yet.
    pub fn way(&self, seat: usize) -> u16 {
        self.ways[seat].load(Ordering::Relaxed)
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
        self.port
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
/// know is whether this PC is online and the relay is there. The last line says what that means.
pub fn network_check(relay: bool) -> mpsc::Receiver<Vec<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(network_check_now(relay));
    });
    rx
}

/// Does this PC have a way to the internet? Windows knows that by itself. Opening a port to find out could make its
/// firewall ask the player about PartyUp.
fn online() -> bool {
    use windows_sys::Win32::NetworkManagement::IpHelper::GetBestInterfaceEx;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};
    let way = |to: IpAddr| unsafe {
        let mut at: SOCKADDR_INET = std::mem::zeroed();
        match to {
            IpAddr::V4(ip) => {
                at.Ipv4.sin_family = AF_INET;
                at.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
            }
            IpAddr::V6(ip) => {
                at.Ipv6.sin6_family = AF_INET6;
                at.Ipv6.sin6_addr.u.Byte = ip.octets();
            }
        }
        GetBestInterfaceEx(&at as *const _ as _, &mut 0) == 0
    };
    way(Ipv4Addr::new(1, 1, 1, 1).into()) || way(std::net::Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111).into())
}

fn network_check_now(relay: bool) -> Vec<String> {
    let online = online();
    let mut lines = vec![
        if online { t!("net.this_pc_online") } else { t!("net.this_pc_no_network_route") }.to_string(),
        if relay { t!("net.steam_relay_available") } else { t!("net.steam_relay_not_available_with") }.to_string(),
        String::new(),
    ];
    lines.push(
        if !online {
            t!("net.result_you_dont_seem_to")
        } else if relay {
            t!("net.result_good_host_private_match")
        } else {
            t!("net.result_the_steam_relay_isnt")
        }
        .into(),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for Steam's relay: letters in a list. "msgs" is the Steam ID of whoever asks.
    static POST: Mutex<Vec<(u64, c_int, u64, Vec<u8>)>> = Mutex::new(Vec::new());

    #[repr(C)]
    struct Letter {
        data: *const u8,
        size: c_int,
        _gap: c_int,
        kind: i32,
        _len: i32,
        from: u64,
        text: Vec<u8>,
    }

    unsafe extern "C" fn send(me: P, to: *const Identity, data: *const c_void, len: u32, _flags: c_int, channel: c_int) -> c_int {
        let to = u64::from_le_bytes((&(*to).0)[8..16].try_into().unwrap());
        let text = std::slice::from_raw_parts(data as *const u8, len as usize).to_vec();
        POST.lock().unwrap().push((to, channel, me as u64, text));
        1
    }

    unsafe extern "C" fn recv(me: P, channel: c_int, out: *mut *mut NetMsg, max: c_int) -> c_int {
        let (mut post, mut n) = (POST.lock().unwrap(), 0);
        while n < max {
            let Some(at) = post.iter().position(|(to, ch, ..)| *to == me as u64 && *ch == channel) else { break };
            let (.., from, text) = post.remove(at);
            let mut l = Box::new(Letter { data: std::ptr::null(), size: text.len() as c_int, _gap: 0, kind: 16, _len: 8, from, text });
            l.data = l.text.as_ptr();
            *out.add(n as usize) = Box::into_raw(l) as *mut NetMsg;
            n += 1;
        }
        n
    }

    unsafe extern "C" fn release(m: *mut NetMsg) {
        drop(Box::from_raw(m as *mut Letter));
    }

    unsafe extern "C" fn yes(_: P, _: *const Identity) -> bool {
        true
    }

    unsafe extern "C" fn nothing(_: P) {}

    fn relay(me: u64) -> RelayApi {
        RelayApi { msgs: me as P, utils: std::ptr::null_mut(), send, recv, accept: yes, close: yes, release, init_relay: nothing, session_info: None }
    }

    fn socket() -> UdpSocket {
        let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        s
    }

    fn wait(mut test: impl FnMut() -> bool) -> bool {
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            test()
        })
    }

    /// Says this until the match has it, the way the game does. Returns where the match sees it come from.
    fn get_in(game: &UdpSocket, port: u16, server: &UdpSocket, text: &[u8]) -> SocketAddr {
        let mut buf = [0u8; 100];
        for _ in 0..50 {
            game.send_to(text, (MEMBER_ADDR, port)).unwrap();
            while let Ok((n, from)) = server.recv_from(&mut buf) {
                if &buf[..n] == text {
                    return from;
                }
            }
        }
        panic!("{} never got through", String::from_utf8_lossy(text));
    }

    #[test]
    fn a_whole_couch_comes_through_one_connection() {
        let server = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        server.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let (host, friend) = (7001, 7002);
        let h = Tunnel::host_at(relay(host), HashSet::from([friend]), server.local_addr().unwrap());
        let m = Tunnel::member(relay(friend), host).unwrap();
        assert!(wait(|| !h.take_joined().is_empty()), "the member's own way");
        assert!((1..SEATS).all(|i| m.way(i) == 0), "nobody else is there yet");

        // Two more sit down. The host only listens for them once it knows about them.
        m.set_couch(0b0110);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(m.way(1), 0, "an older host never answers");
        h.set_couch(1);
        assert!(wait(|| m.way(1) != 0 && m.way(2) != 0));
        assert_eq!(m.way(3), 0);

        // The match sees three players, and each one only hears what's meant for them.
        let games = [socket(), socket(), socket()];
        let ports = [m.port(), m.way(1), m.way(2)];
        let seen: Vec<SocketAddr> = (0..3).map(|i| get_in(&games[i], ports[i], &server, &[b'a' + i as u8; 40])).collect();
        assert!(seen[0] != seen[1] && seen[1] != seen[2] && seen[0] != seen[2], "{seen:?}");
        assert!(seen.iter().all(|a| a.ip() == IpAddr::V4(MEMBER_ADDR)));
        let mut buf = [0u8; 100];
        for i in 0..3 {
            server.send_to(&[i as u8; 30], seen[i]).unwrap();
            assert!(wait(|| games[i].recv_from(&mut buf).is_ok_and(|(n, from)| n == 30 && from.port() == ports[i])));
            assert_eq!(buf[0], i as u8);
        }

        // Player two connects again: a new address for the match, and the others don't notice.
        let again = get_in(&socket(), ports[1], &server, b"back again");
        assert!(!seen.contains(&again));
        assert_eq!(get_in(&games[2], ports[2], &server, b"still here"), seen[2]);

        // Player two leaves the couch, and then the member leaves the party.
        m.set_couch(0b0100);
        assert!(wait(|| m.way(1) == 0) && m.way(2) == ports[2]);
        h.set_allowed(HashSet::new());
        std::thread::sleep(Duration::from_millis(50));
        while server.recv_from(&mut buf).is_ok() {}
        for i in [0, 2] {
            games[i].send_to(b"nobody", (MEMBER_ADDR, ports[i])).unwrap();
        }
        assert!(server.recv_from(&mut buf).is_err(), "nobody outside the party gets through");
    }
}
