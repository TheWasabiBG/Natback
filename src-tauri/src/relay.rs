//! Passes one server's ports on, UDP and TCP. Listens on the one address it is given, never on all.
use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use crate::rules::Target;

/// UDP has no goodbye, so a player who has been quiet this long has left.
const IDLE: Duration = Duration::from_secs(120);

pub struct Relay {
    /// Dropping these stops everything, players included.
    _tasks: JoinSet<()>,
    players: Arc<AtomicUsize>,
    pub blocked: Vec<String>,
}

impl Relay {
    pub async fn open(on: Ipv4Addr, target: &Target) -> Self {
        Self::open_with(on, target, IDLE).await
    }

    async fn open_with(on: Ipv4Addr, target: &Target, idle: Duration) -> Self {
        let mut tasks = JoinSet::new();
        let players = Arc::new(AtomicUsize::new(0));
        let mut blocked = Vec::new();
        for &port in &target.ports {
            let to = SocketAddrV4::new(target.address, port);
            match UdpSocket::bind((on, port)).await {
                Ok(front) => drop(tasks.spawn(udp(front, to, players.clone(), idle))),
                Err(_) => blocked.push(format!("UDP {port}")),
            }
            match TcpListener::bind((on, port)).await {
                Ok(front) => drop(tasks.spawn(tcp(front, to, players.clone()))),
                Err(_) => blocked.push(format!("TCP {port}")),
            }
        }
        Self { _tasks: tasks, players, blocked }
    }

    pub fn playing(&self) -> bool {
        self.players.load(Ordering::Relaxed) > 0
    }
}

/// Counts a player for as long as it lives, however the task ends.
struct Player(Arc<AtomicUsize>);
impl Player {
    fn new(all: &Arc<AtomicUsize>) -> Self {
        all.fetch_add(1, Ordering::Relaxed);
        Self(all.clone())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct Flow {
    up: Arc<UdpSocket>,
    seen: Arc<Mutex<Instant>>,
}

async fn udp(front: UdpSocket, to: SocketAddrV4, players: Arc<AtomicUsize>, idle: Duration) {
    let front = Arc::new(front);
    let mut flows: HashMap<SocketAddr, Flow> = HashMap::new();
    let mut jobs = JoinSet::new();
    let mut buf = vec![0; 65536];
    loop {
        tokio::select! {
            got = front.recv_from(&mut buf) => {
                let (n, from) = match got {
                    Ok(got) => got,
                    Err(e) => { after_error(&e).await; continue }
                };
                if !flows.contains_key(&from) {
                    let Ok(up) = upstream(to).await else { continue };
                    let flow = Flow { up: Arc::new(up), seen: Arc::new(Mutex::new(Instant::now())) };
                    jobs.spawn(answers(front.clone(), from, flow.up.clone(), flow.seen.clone(), Player::new(&players), idle));
                    flows.insert(from, flow);
                }
                let flow = &flows[&from];
                *flow.seen.lock().unwrap() = Instant::now();
                // A lost packet is normal for UDP; the game copes.
                let _ = flow.up.send(&buf[..n]).await;
            }
            Some(gone) = jobs.join_next() => {
                if let Ok(from) = gone { flows.remove(&from); }
            }
        }
    }
}

/// One socket per player, so the server's answers go back to the right one. Being connected, it
/// takes answers from the server only.
async fn upstream(to: SocketAddrV4) -> io::Result<UdpSocket> {
    let from = if to.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let up = UdpSocket::bind((from, 0)).await?;
    up.connect(to).await?;
    Ok(up)
}

async fn answers(
    front: Arc<UdpSocket>, player: SocketAddr, up: Arc<UdpSocket>, seen: Arc<Mutex<Instant>>, _count: Player, idle: Duration,
) -> SocketAddr {
    let mut buf = vec![0; 65536];
    loop {
        match timeout(idle, up.recv(&mut buf)).await {
            Ok(Ok(n)) => {
                *seen.lock().unwrap() = Instant::now();
                let _ = front.send_to(&buf[..n], player).await;
            }
            Ok(Err(e)) => after_error(&e).await,
            Err(_) => {}
        }
        if seen.lock().unwrap().elapsed() >= idle {
            return player;
        }
    }
}

/// Windows reports "nobody listens there" on the next read. That one is harmless; any other error
/// waits a little so it can't spin.
async fn after_error(e: &io::Error) {
    if e.kind() != io::ErrorKind::ConnectionReset {
        sleep(Duration::from_millis(100)).await;
    }
}

async fn tcp(front: TcpListener, to: SocketAddrV4, players: Arc<AtomicUsize>) {
    let mut jobs = JoinSet::new();
    loop {
        tokio::select! {
            got = front.accept() => match got {
                Ok((mut client, _)) => {
                    let players = players.clone();
                    jobs.spawn(async move {
                        let Ok(Ok(mut server)) = timeout(Duration::from_secs(5), TcpStream::connect(to)).await else { return };
                        let _count = Player::new(&players);
                        let _ = (client.set_nodelay(true), server.set_nodelay(true));
                        let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                    });
                }
                Err(e) => after_error(&e).await,
            },
            Some(_) = jobs.join_next() => {}
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const FRONT: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
    const SERVER: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 3);

    fn target(port: u16) -> Target {
        Target { address: SERVER, ports: vec![port] }
    }

    /// Its port is free for the relay too, for UDP and TCP: Windows keeps some for itself, different ones for each.
    pub async fn udp_server(front: Ipv4Addr, server: Ipv4Addr) -> UdpSocket {
        loop {
            let s = UdpSocket::bind((server, 0)).await.unwrap();
            let front = (front, s.local_addr().unwrap().port());
            if UdpSocket::bind(front).await.is_ok() && TcpListener::bind(front).await.is_ok() { return s }
        }
    }

    async fn udp_echo() -> u16 {
        let s = udp_server(FRONT, SERVER).await;
        let port = s.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut b = vec![0; 65536];
            loop {
                // A client that left makes the next read fail on Windows.
                let Ok((n, from)) = s.recv_from(&mut b).await else { continue };
                let _ = s.send_to(&b[..n], from).await;
            }
        });
        port
    }

    async fn client(port: u16) -> UdpSocket {
        let c = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        c.connect((FRONT, port)).await.unwrap();
        c
    }

    async fn ask(c: &UdpSocket, data: &[u8]) -> Vec<u8> {
        c.send(data).await.unwrap();
        let mut b = vec![0; 65536];
        let n = timeout(Duration::from_secs(2), c.recv(&mut b)).await.expect("no answer").unwrap();
        b.truncate(n);
        b
    }

    #[tokio::test]
    async fn udp_answers_reach_the_right_player() {
        let port = udp_echo().await;
        let relay = Relay::open(FRONT, &target(port)).await;
        assert!(relay.blocked.is_empty() && !relay.playing());
        let (a, b) = (client(port).await, client(port).await);
        a.send(b"from a").await.unwrap();
        assert_eq!(ask(&b, b"from b").await, b"from b");
        assert_eq!(ask(&a, b"").await, b"from a");
        assert_eq!(ask(&b, &[7; 9000]).await, [7; 9000]);
        assert!(relay.playing());
        drop(relay);
        // The port is free again once the relay is gone.
        for _ in 0..50 {
            if UdpSocket::bind((FRONT, port)).await.is_ok() { return }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("still listening");
    }

    #[tokio::test]
    async fn quiet_players_are_dropped_and_can_return() {
        let port = udp_echo().await;
        let relay = Relay::open_with(FRONT, &target(port), Duration::from_millis(300)).await;
        let c = client(port).await;
        ask(&c, b"1").await;
        assert!(relay.playing());
        sleep(Duration::from_millis(900)).await;
        assert!(!relay.playing());
        assert_eq!(ask(&c, b"2").await, b"2");
    }

    #[tokio::test]
    async fn a_server_that_starts_late_still_works() {
        let spare = UdpSocket::bind((SERVER, 0)).await.unwrap();
        let port = spare.local_addr().unwrap().port();
        drop(spare);
        let _relay = Relay::open(FRONT, &target(port)).await;
        let c = client(port).await;
        for _ in 0..3 {
            c.send(b"anyone?").await.unwrap();
            sleep(Duration::from_millis(30)).await;
        }
        let s = UdpSocket::bind((SERVER, port)).await.unwrap();
        c.send(b"now").await.unwrap();
        let mut b = [0; 16];
        let (n, from) = timeout(Duration::from_secs(2), s.recv_from(&mut b)).await.unwrap().unwrap();
        assert_eq!(&b[..n], b"now");
        s.send_to(b"yes", from).await.unwrap();
        let n = timeout(Duration::from_secs(2), c.recv(&mut b)).await.unwrap().unwrap();
        assert_eq!(&b[..n], b"yes");
    }

    #[tokio::test]
    async fn tcp_goes_both_ways_and_ends() {
        let s = TcpListener::bind((SERVER, 0)).await.unwrap();
        let port = s.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut c, _) = s.accept().await.unwrap();
            let (mut r, mut w) = c.split();
            let _ = tokio::io::copy(&mut r, &mut w).await;
        });
        let relay = Relay::open(FRONT, &target(port)).await;
        let mut c = TcpStream::connect((FRONT, port)).await.unwrap();
        let sent = vec![5; 200_000];
        let (mut r, mut w) = c.split();
        let mut got = Vec::new();
        let (_, n) = tokio::join!(
            async { w.write_all(&sent).await.unwrap(); w.shutdown().await.unwrap() },
            timeout(Duration::from_secs(5), r.read_to_end(&mut got)),
        );
        n.unwrap().unwrap();
        assert_eq!(got, sent);
        for _ in 0..50 {
            if !relay.playing() { return }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("the player is still counted");
    }

    #[tokio::test]
    async fn a_taken_port_is_named_and_the_other_kind_still_works() {
        let port = udp_echo().await;
        let _taken = TcpListener::bind((FRONT, port)).await.unwrap();
        let relay = Relay::open(FRONT, &target(port)).await;
        assert_eq!(relay.blocked, [format!("TCP {port}")]);
        assert_eq!(ask(&client(port).await, b"hi").await, b"hi");
    }

    #[tokio::test]
    async fn it_listens_on_its_own_address_only() {
        let port = udp_echo().await;
        let _relay = Relay::open(FRONT, &target(port)).await;
        assert!(TcpStream::connect((Ipv4Addr::new(127, 0, 0, 4), port)).await.is_err());
        let other = Ipv4Addr::new(127, 0, 0, 4);
        let c = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        c.send_to(b"x", (other, port)).await.unwrap();
        assert!(!matches!(timeout(Duration::from_millis(300), c.recv(&mut [0; 8])).await, Ok(Ok(_))));
    }
}
