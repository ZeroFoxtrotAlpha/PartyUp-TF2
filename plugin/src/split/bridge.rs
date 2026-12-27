//! Between a hidden copy and the match, on this PC only: yours, or the helper's port for a friend's.
//!
//! The game takes 127.0.0.1 for its own server and never sends packets there, and it only accepts answers
//! from the exact address it connected to. So the copy connects to a port on 127.0.0.2, and this hands
//! everything on to the match and back, the way PartyUp's Steam helper does it for friends (net.rs).
//! It's part of the hidden copy, so it's gone when that is.

use parking_lot::Mutex;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::Arc;
use std::time::Duration;

/// Where player one's match listens.
pub fn your_match() -> SocketAddr {
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), crate::game_port())
}
const HERE: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

struct Bridge {
    over: Arc<AtomicBool>,
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.over.store(true, Relaxed);
    }
}

static NOW: Mutex<Option<Bridge>> = Mutex::new(None);
/// Packets to the match and back, since this copy started.
static COUNT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Where to connect to: a new way for every try, because the match ignores somebody who comes back from an
/// address it has just let go.
pub fn new(to: SocketAddr) -> io::Result<String> {
    if !to.ip().is_loopback() {
        return Err(io::Error::other("a hidden copy only connects to this PC"));
    }
    let (at, bridge) = build(to)?;
    *NOW.lock() = Some(bridge);
    Ok(at.to_string())
}

pub fn counts() -> (u64, u64) {
    (COUNT[0].load(Relaxed), COUNT[1].load(Relaxed))
}

fn build(to: SocketAddr) -> io::Result<(SocketAddr, Bridge)> {
    let (near, far) = (UdpSocket::bind((HERE, 0))?, UdpSocket::bind((HERE, 0))?);
    far.connect(to)?;
    let at = near.local_addr()?;
    let over = Arc::new(AtomicBool::new(false));
    // The copy's own address, from its first packet.
    let who: Arc<Mutex<Option<SocketAddr>>> = Arc::default();
    for s in [&near, &far] {
        s.set_read_timeout(Some(Duration::from_millis(300)))?;
    }
    let (near2, far2, who2) = (near.try_clone()?, far.try_clone()?, who.clone());
    carry(over.clone(), 0, move |buf| {
        let (n, from) = near.recv_from(buf)?;
        if from.ip().is_loopback() {
            *who.lock() = Some(from);
            far.send(&buf[..n])?;
        }
        Ok(())
    });
    carry(over.clone(), 1, move |buf| {
        let n = far2.recv(buf)?;
        let to = *who2.lock();
        if let Some(to) = to {
            near2.send_to(&buf[..n], to)?;
        }
        Ok(())
    });
    Ok((at, Bridge { over }))
}

/// One direction. It waits in Windows for the next packet, so it adds next to nothing.
fn carry(over: Arc<AtomicBool>, way: usize, mut one: impl FnMut(&mut [u8]) -> io::Result<()> + Send + 'static) {
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        while !over.load(Relaxed) {
            match one(&mut buf) {
                Ok(()) => {
                    COUNT[way].fetch_add(1, Relaxed);
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
                // Nobody listens there for a moment, while a map loads. Windows says so on the next try.
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back_from_the_same_address() {
        let server = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let game = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        for s in [&server, &game] {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        }
        let (at, bridge) = build(server.local_addr().unwrap()).unwrap();
        assert_eq!(at.ip(), HERE);
        let mut buf = [0u8; 1500];
        let mut seen = None;
        for i in 0..3u8 {
            game.send_to(&[i; 1200], at).unwrap();
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!((n, buf[0], from.ip()), (1200, i, HERE.into()), "not from 127.0.0.1: that's the match's own player");
            assert!(seen.is_none_or(|s| s == from), "always the same one");
            seen = Some(from);
            server.send_to(&[i + 10; 700], from).unwrap();
            let (n, from) = game.recv_from(&mut buf).unwrap();
            assert_eq!((n, buf[0], from), (700, i + 10, at));
        }
        let (other, _second) = build(server.local_addr().unwrap()).unwrap();
        assert_ne!(at, other);
        drop(bridge);
    }
}
