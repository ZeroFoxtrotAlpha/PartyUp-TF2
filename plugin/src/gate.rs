//! While your match is open to your party, nobody signs in to it and there's no password: the party comes in
//! over Steam, and Steam knows who that is. So nobody else may find another way in, also not from your own
//! network. The game only hears from this PC then: from you, from the couch, and from PartyUp's Steam helper,
//! which hands on what the party sends.
//!
//! The match's port is only open on this PC then, so nothing from outside gets that far. Should the game ever
//! open it again by itself, whatever arrives from somewhere else is thrown away unread.

use crate::log;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
use windows_sys::Win32::Networking::WinSock::*;

use crate::split::hook;

/// The game's network library, and recvfrom's number in it.
const NETWORK: &str = "WSOCK32.dll";
const RECVFROM: u16 = 17;
const BIND: u16 = 2;
/// So many in a row, and then the game goes on with something else.
const AT_ONCE: u32 = 256;

static SHUT: AtomicBool = AtomicBool::new(false);
static REAL: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static REAL_BIND: AtomicUsize = AtomicUsize::new(0);

type Receive = unsafe extern "system" fn(SOCKET, *mut u8, i32, i32, *mut SOCKADDR, *mut i32) -> i32;

/// Closes the match to everybody who isn't on this PC, or opens it again. False: that's not possible.
pub fn shut(on: bool) -> bool {
    if SHUT.load(SeqCst) == on {
        return true;
    }
    // For the test kit: what happens when it isn't possible.
    if on && std::env::var_os("PARTYUP_TEST_GATE").is_some() {
        return false;
    }
    let ours = receive as *const () as usize;
    let place = unsafe { hook::import_number(hook::module("engine.dll"), NETWORK, RECVFROM) };
    let Some(place) = place else {
        log::error!("[gate] the game's network functions aren't where they should be");
        return !on;
    };
    unsafe {
        if on && *place != ours {
            REAL.store(*place, SeqCst);
            if hook::write(place, ours).is_none() {
                log::error!("[gate] the game's network functions can't be changed");
                return false;
            }
        }
        SHUT.store(on, SeqCst);
        // Somebody else may have put their own there since. Then ours stays, and hands everything on.
        if !on && *place == ours {
            hook::write(place, REAL.load(SeqCst));
        }
    }
    let refused = REFUSED.swap(0, Relaxed);
    if let Err(e) = unsafe { reopen(on) } {
        log::warn!("[gate] the match's port stays the way it was: {e}");
    }
    if on {
        log::info!("[gate] only your party gets into your match now");
    } else {
        log::info!("[gate] open again. {refused} packets from somebody else were thrown away.");
    }
    true
}

unsafe extern "system" fn receive(socket: SOCKET, to: *mut u8, size: i32, flags: i32, from: *mut SOCKADDR, from_size: *mut i32) -> i32 {
    let real: Receive = std::mem::transmute(REAL.load(Relaxed));
    let room = if from_size.is_null() { 0 } else { *from_size };
    for _ in 0..AT_ONCE {
        let n = real(socket, to, size, flags, from, from_size);
        if n < 0 || !SHUT.load(Relaxed) || from.is_null() || from_size.is_null() || at_home(from, *from_size) || !is_match(socket) {
            return n;
        }
        if REFUSED.fetch_add(1, Relaxed) == 0 {
            log::info!("[gate] somebody who isn't in your party tried to get into your match");
        }
        *from_size = room;
    }
    WSASetLastError(WSAEWOULDBLOCK);
    -1
}

// ---------------------------------------------------------------- the match's port

/// One of the game's ports. The match's is the second one in its list.
#[repr(C)]
struct Port {
    number: i32,
    _listens: i32,
    udp: i32,
    _tcp: i32,
    _more: [i32; 2],
}
const MATCH: usize = 1;
const PORTS: usize = 4;
/// The place in engine.dll that reads where the list is.
const READS_LIST: usize = 0x21afb2;

/// The game's own list of its ports. None when it isn't where it should be, or not there yet.
unsafe fn ports() -> Option<*mut Port> {
    let engine = hook::module("engine.dll");
    let size = crate::image_size(engine).filter(|s| *s > READS_LIST + 7)?;
    let code = (engine + READS_LIST) as *const u8;
    // mov rax, [list]
    if std::slice::from_raw_parts(code, 3) != [0x48, 0x8B, 0x05] {
        return None;
    }
    let list = READS_LIST as i64 + 7 + std::ptr::read_unaligned(code.add(3) as *const i32) as i64;
    let list = usize::try_from(list).ok().filter(|l| l + 8 <= size)?;
    let first = *((engine + list) as *const *mut Port);
    (!first.is_null()).then_some(first)
}

/// The match's port in it.
unsafe fn match_port() -> Option<*mut Port> {
    let port = ports()?.add(MATCH);
    let (number, _) = opened((*port).udp as SOCKET)?;
    (number == (*port).number as u16 && number == crate::game_port()).then_some(port)
}

/// Before another program is started from the game: Windows would give it the game's open ports, too, and then
/// closing one here wouldn't close it.
pub fn keep_ports() {
    unsafe {
        let Some(first) = ports() else { return };
        for port in (0..PORTS).map(|i| &*first.add(i)).filter(|p| opened(p.udp as SOCKET).is_some()) {
            SetHandleInformation(port.udp as usize as _, HANDLE_FLAG_INHERIT, 0);
        }
    }
}

/// Which port that is, and whether only this PC reaches it.
unsafe fn opened(socket: SOCKET) -> Option<(u16, bool)> {
    let mut at: SOCKADDR_INET = std::mem::zeroed();
    let mut size = std::mem::size_of::<SOCKADDR_INET>() as i32;
    (getsockname(socket, &mut at as *mut _ as *mut SOCKADDR, &mut size) == 0).then(|| (u16::from_be(at.Ipv4.sin_port), at_home(&at as *const _ as _, size)))
}

/// Opens the match's port again, for this PC only or the way the game had it, and puts it in the old one's
/// place. The game reads and writes there between two pictures, on the thread that this runs on, too.
unsafe fn reopen(home: bool) -> Result<(), String> {
    let port = match_port().ok_or("it isn't where it should be")?;
    let (number, old) = ((*port).number as u16, (*port).udp as SOCKET);
    if opened(old).is_some_and(|o| o.1 == home) {
        return Ok(());
    }
    let new = match open(number, home) {
        // Linux only gives a port out once.
        Err(WSAEADDRINUSE | WSAEACCES) => {
            closesocket(old);
            open(number, home).or_else(|e| open(number, !home).map_err(|_| e))
        }
        Ok(new) => {
            closesocket(old);
            Ok(new)
        }
        // The old one is still there.
        Err(e) => return Err(format!("error {e}")),
    };
    (*port).udp = new.unwrap_or(0) as i32;
    let now = new.map_err(|e| format!("error {e}, and now it's closed"))?;
    opened(now).filter(|o| o.1 == home).map(|_| ()).ok_or_else(|| "somebody else has it".into())
}

/// The way the game does it.
unsafe fn open(number: u16, home: bool) -> Result<SOCKET, i32> {
    let s = socket(AF_INET6 as i32, SOCK_DGRAM, IPPROTO_UDP);
    if s == INVALID_SOCKET {
        return Err(WSAGetLastError());
    }
    SetHandleInformation(s as _, HANDLE_FLAG_INHERIT, 0);
    let set = |level: i32, name: i32, value: i32| setsockopt(s, level, name, &value as *const i32 as _, 4) == 0;
    let mut at: SOCKADDR_INET = std::mem::zeroed();
    at.Ipv6.sin6_family = AF_INET6;
    at.Ipv6.sin6_port = number.to_be();
    if home {
        at.Ipv6.sin6_addr.u.Byte = HERE;
    }
    let fine = ioctlsocket(s, FIONBIO, &mut 1) == 0
        && set(SOL_SOCKET, SO_SNDBUF, 0x20000)
        && set(SOL_SOCKET, SO_RCVBUF, 0x20000)
        && set(IPPROTO_IPV6, IPV6_V6ONLY, 0)
        && bind(s, &at as *const _ as _, std::mem::size_of::<SOCKADDR_IN6>() as i32) == 0;
    if fine {
        return Ok(s);
    }
    let e = WSAGetLastError();
    closesocket(s);
    Err(e)
}

/// 127.0.0.1, the way a port for both kinds of address has it.
const HERE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 127, 0, 0, 1];

/// In a hidden copy: it only ever talks to this PC, so none of its game ports are open to anybody else.
pub fn stay_home(engine: usize) {
    unsafe {
        let Some(place) = hook::import_number(engine, NETWORK, BIND) else { return log::error!("[gate] this copy's ports can't be kept on this PC") };
        REAL_BIND.store(*place, SeqCst);
        hook::write(place, bind_home as *const () as usize);
    }
}

unsafe extern "system" fn bind_home(socket: SOCKET, at: *const SOCKADDR, size: i32) -> i32 {
    let real: unsafe extern "system" fn(SOCKET, *const SOCKADDR, i32) -> i32 = std::mem::transmute(REAL_BIND.load(Relaxed));
    let (mut kind, mut four) = (0i32, 4i32);
    getsockopt(socket, SOL_SOCKET, SO_TYPE, &mut kind as *mut i32 as _, &mut four);
    let mut own: SOCKADDR_INET = std::mem::zeroed();
    if at.is_null() || size < 0 || size as usize > std::mem::size_of::<SOCKADDR_INET>() || kind != SOCK_DGRAM {
        return real(socket, at, size);
    }
    std::ptr::copy_nonoverlapping(at as *const u8, &mut own as *mut _ as *mut u8, size as usize);
    match own.si_family {
        AF_INET if own.Ipv4.sin_addr.S_un.S_addr == 0 => own.Ipv4.sin_addr.S_un.S_un_b = IN_ADDR_0_0 { s_b1: 127, s_b2: 0, s_b3: 0, s_b4: 1 },
        AF_INET6 if own.Ipv6.sin6_addr.u.Byte == [0; 16] => own.Ipv6.sin6_addr.u.Byte = HERE,
        _ => {}
    }
    // The port it plays on others' servers with is the same number in every copy. Player one has it open to every
    // address, and Windows still gives it out for this one, and then hands everything that a friend's match sends to
    // player one to this copy. So this copy takes any free one. Its match's port is its own number already.
    if u16::from_be(own.Ipv4.sin_port) != crate::game_port() {
        own.Ipv4.sin_port = 0;
    }
    real(socket, &own as *const _ as _, size)
}

// ---------------------------------------------------------------- who it's from

/// From this PC itself.
unsafe fn at_home(from: *const SOCKADDR, size: i32) -> bool {
    let from = &*(from as *const SOCKADDR_INET);
    match from.si_family {
        AF_INET if size >= 16 => from.Ipv4.sin_addr.S_un.S_un_b.s_b1 == 127,
        AF_INET6 if size >= 28 => {
            let ip = std::net::Ipv6Addr::from(from.Ipv6.sin6_addr.u.Byte);
            ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
        }
        _ => false,
    }
}

/// The match's own socket. The other one is for playing on somebody else's server, and nothing is wrong there.
unsafe fn is_match(socket: SOCKET) -> bool {
    opened(socket).is_some_and(|o| o.0 == crate::game_port())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddr, UdpSocket};
    use std::os::windows::io::AsRawSocket;

    fn raw(a: &str) -> (SOCKADDR_INET, i32) {
        let a: SocketAddr = a.parse().unwrap();
        let mut raw: SOCKADDR_INET = unsafe { std::mem::zeroed() };
        let size = match a {
            SocketAddr::V4(a) => {
                raw.Ipv4.sin_family = AF_INET;
                raw.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(a.ip().octets());
                16
            }
            SocketAddr::V6(a) => {
                raw.Ipv6.sin6_family = AF_INET6;
                raw.Ipv6.sin6_addr.u.Byte = a.ip().octets();
                28
            }
        };
        (raw, size)
    }

    fn address(a: &str) -> bool {
        let (raw, size) = raw(a);
        unsafe { at_home(&raw as *const _ as _, size) }
    }

    #[test]
    fn only_this_pc_is_at_home() {
        for a in ["127.0.0.1:5", "127.0.0.2:5", "127.9.9.9:5", "[::1]:5", "[::ffff:127.0.0.2]:5"] {
            assert!(address(a), "{a}");
        }
        for a in ["192.168.1.20:5", "10.0.0.1:5", "0.0.0.0:5", "[::ffff:192.168.1.20]:5", "[fe80::1]:5", "[::]:5", "[2001:db8::127]:5"] {
            assert!(!address(a), "{a}");
        }
    }

    /// The match's port on this PC only: it hears this PC, and answers it. Nothing here is open to the network, or
    /// Windows would ask about this test.
    #[test]
    fn the_port_is_only_open_here() {
        let me = UdpSocket::bind("127.0.0.2:0").unwrap();
        let free = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        unsafe {
            let s = open(free, true).unwrap();
            assert_eq!(opened(s), Some((free, true)));
            me.send_to(b"hello", ("127.0.0.1", free)).unwrap();
            let (mut buf, mut from, mut size) = ([0u8; 16], std::mem::zeroed::<SOCKADDR_INET>(), 28);
            let n = (0..100).find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                Some(recvfrom(s, buf.as_mut_ptr(), 16, 0, &mut from as *mut _ as _, &mut size)).filter(|n| *n > 0)
            });
            assert_eq!((n, at_home(&from as *const _ as _, size)), (Some(5), true));
            assert_eq!(sendto(s, b"yes".as_ptr(), 3, 0, &from as *const _ as _, size), 3);
            assert_eq!(me.recv_from(&mut buf).unwrap(), (3, SocketAddr::from(([127, 0, 0, 1], free))));
            assert!(match open(free, true) { Err(e) => e == WSAEADDRINUSE || e == WSAEACCES, Ok(_) => false }, "one at a time");
            closesocket(s);
        }
    }

    #[test]
    fn a_hidden_copy_stays_home() {
        REAL_BIND.store(bind as *const () as usize, SeqCst);
        let mut buf = [0u8; 16];
        let me = UdpSocket::bind("127.0.0.1:0").unwrap();
        let taken = me.local_addr().unwrap().port();
        unsafe {
            // With any port, and with one that player one has.
            for text in ["0.0.0.0:0".into(), "[::]:0".into(), format!("0.0.0.0:{taken}"), format!("[::]:{taken}")] {
                let text = text.as_str();
                let (at, size) = raw(text);
                let s = socket(at.si_family as i32, SOCK_DGRAM, IPPROTO_UDP);
                setsockopt(s, IPPROTO_IPV6, IPV6_V6ONLY, &0i32 as *const i32 as _, 4);
                assert_eq!(bind_home(s, &at as *const _ as _, size), 0, "{text}");
                let (port, home) = opened(s).unwrap();
                assert!(home && port != 0 && port != taken, "{text}");
                me.send_to(b"x", ("127.0.0.1", port)).unwrap();
                assert_eq!(recvfrom(s, buf.as_mut_ptr(), 16, 0, std::ptr::null_mut(), std::ptr::null_mut()), 1);
                closesocket(s);
            }
        }
    }

    /// What arrives in the test: from where, and one byte. Nothing goes over a real network for this.
    static MAIL: parking_lot::Mutex<Vec<(&str, u8)>> = parking_lot::Mutex::new(Vec::new());

    unsafe extern "system" fn arrives(_: SOCKET, to: *mut u8, _: i32, _: i32, from: *mut SOCKADDR, size: *mut i32) -> i32 {
        assert!(*size >= 28, "there has to be room for the next address every time");
        let mut mail = MAIL.lock();
        if mail.is_empty() {
            return -1;
        }
        let (who, what) = mail.remove(0);
        let (raw, n) = raw(who);
        *(from as *mut SOCKADDR_INET) = raw;
        (*size, *to) = (n, what);
        1
    }

    #[test]
    fn others_are_not_heard() {
        // The match's port, and any other one.
        let Ok(server) = UdpSocket::bind(("127.0.0.1", crate::game_port())) else { return };
        let other = UdpSocket::bind("127.0.0.1:0").unwrap();
        REAL.store(arrives as *const () as usize, SeqCst);
        let hear = |at: &UdpSocket| unsafe {
            let (mut buf, mut from, mut size) = ([0u8; 64], std::mem::zeroed::<SOCKADDR_INET>(), 28);
            (receive(at.as_raw_socket() as SOCKET, buf.as_mut_ptr(), 64, 0, &mut from as *mut _ as _, &mut size) > 0).then_some(buf[0])
        };
        let mail = || *MAIL.lock() = vec![("192.168.1.20:5", 1), ("[::ffff:192.168.1.20]:5", 2), ("127.0.0.2:5", 3), ("8.8.8.8:5", 4)];
        mail();
        assert_eq!([(); 5].map(|_| hear(&server)), [Some(1), Some(2), Some(3), Some(4), None], "open: everybody");
        SHUT.store(true, SeqCst);
        mail();
        assert_eq!([(); 3].map(|_| hear(&server)), [Some(3), None, None], "shut: only from this PC");
        assert_eq!(REFUSED.swap(0, SeqCst), 3);
        mail();
        assert_eq!([(); 5].map(|_| hear(&other)), [Some(1), Some(2), Some(3), Some(4), None], "somebody else's server is none of its business");
        SHUT.store(false, SeqCst);
        mail();
        assert_eq!(hear(&server), Some(1));
    }
}
