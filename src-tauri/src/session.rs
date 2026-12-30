//! One window's connection to the service. The address is only taken over while it lasts, so
//! quitting or crashing puts everything back.
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tokio::task::{spawn_blocking, JoinHandle};
use tokio::time::{interval, timeout, Instant};

use crate::relay::Relay;
use crate::rules::{Phase, Running, Status, Target, Want};

const TICK: Duration = Duration::from_secs(2);
const RECHECK: Duration = Duration::from_secs(300);
/// Only for when the internet is away. Every other problem waits for RECHECK, a switch or a new network.
const RETRY: Duration = Duration::from_secs(10);
const MAX_LINE: u64 = 64 * 1024;

/// What a session needs from Windows; tests bring their own.
#[derive(Clone, Copy)]
pub struct Host {
    /// This home's internet address.
    pub lookup: fn() -> Option<Ipv4Addr>,
    /// Makes the address this PC's own until the result is dropped.
    pub hold: fn(Ipv4Addr) -> Result<Box<dyn Send>, Phase>,
    /// Changes when the PC moves to another network.
    pub network: fn() -> String,
}

struct Active {
    /// First, so that the relays stop before the address goes.
    relays: HashMap<Target, Relay>,
    ip: Ipv4Addr,
    /// The internet still works with the address taken over.
    checked: bool,
    _held: Box<dyn Send>,
}

pub async fn run(stream: impl AsyncRead + AsyncWrite + Unpin, host: Host) {
    let (from, mut to) = tokio::io::split(stream);
    let (tx, mut wants) = mpsc::channel(4);
    let mut reader = std::pin::pin!(read(from, tx));

    let mut want = Want::default();
    let mut active: Option<Active> = None;
    let mut lookup: Option<JoinHandle<Option<Ipv4Addr>>> = None;
    let mut due = Instant::now();
    let mut problem = None;
    let mut refused = None;
    let mut fails = 0;
    let mut network = (host.network)();
    let mut sent = None;
    let mut tick = interval(TICK);

    loop {
        tokio::select! {
            got = wants.recv() => match got {
                Some(w) => {
                    if w.on && !want.on { (problem, refused, due) = (None, None, Instant::now()); }
                    want = w;
                }
                None => break,
            },
            () = &mut reader => break,
            got = async { lookup.as_mut().unwrap().await }, if lookup.is_some() => {
                lookup = None;
                due = Instant::now() + RECHECK;
                match got.ok().flatten() {
                    Some(ip) if refused == Some(ip) => problem = Some(Phase::Vpn),
                    Some(ip) => {
                        fails = 0;
                        match &mut active {
                            Some(a) if a.ip == ip => a.checked = true,
                            _ if !want.on => {}
                            _ => {
                                active = None;
                                match spawn_blocking(move || (host.hold)(ip)).await {
                                    Ok(Ok(held)) => {
                                        active = Some(Active { relays: HashMap::new(), ip, checked: false, _held: held });
                                        (problem, due) = (None, Instant::now());
                                    }
                                    Ok(Err(p)) => problem = Some(p),
                                    Err(_) => problem = Some(Phase::Failed),
                                }
                            }
                        }
                    }
                    None => match &active {
                        Some(a) if !a.checked => {
                            fails += 1;
                            due = Instant::now();
                            if fails > 1 {
                                (refused, problem, fails) = (Some(a.ip), Some(Phase::Vpn), 0);
                                active = None;
                                due += RECHECK;
                            }
                        }
                        // The internet is away for a moment; the game may well not notice.
                        Some(_) => due = Instant::now() + RETRY,
                        None => (problem, due) = (Some(Phase::NoInternet), Instant::now() + RETRY),
                    },
                }
            }
            _ = tick.tick() => {
                let now = (host.network)();
                if now != network {
                    network = now;
                    if let Some(l) = lookup.take() { l.abort(); }
                    (active, problem, refused, fails, due) = (None, None, None, 0, Instant::now());
                }
            }
        }

        if !want.on || want.targets.is_empty() {
            active = None;
        } else if lookup.is_none() && Instant::now() >= due {
            lookup = Some(spawn_blocking(host.lookup));
        }
        if let Some(a) = active.as_mut().filter(|a| a.checked) {
            // One with a taken port is opened again until the port is free, unless someone is playing.
            a.relays.retain(|t, r| want.targets.contains(t) && (r.blocked.is_empty() || r.playing()));
            for t in &want.targets {
                if !a.relays.contains_key(t) {
                    a.relays.insert(t.clone(), Relay::open(a.ip, t).await);
                }
            }
        }

        let phase = match &active {
            _ if !want.on || want.targets.is_empty() => Phase::Off,
            Some(a) if a.checked => Phase::On,
            _ => problem.unwrap_or(Phase::Starting),
        };
        let running = active.iter().flat_map(|a| &a.relays)
            .map(|(t, r)| Running { target: t.clone(), playing: r.playing(), blocked: r.blocked.clone() });
        let mut status = Status { phase, running: running.collect() };
        status.running.sort_by_key(|r| (r.target.address, r.target.ports.clone()));
        if sent.as_ref() != Some(&status) {
            let mut line = serde_json::to_vec(&status).expect("plain data");
            line.push(b'\n');
            // A window that stopped reading must not keep the address taken over.
            if !matches!(timeout(Duration::from_secs(5), to.write_all(&line)).await, Ok(Ok(()))) { break }
            sent = Some(status);
        }
    }
}

async fn read(from: impl AsyncRead + Unpin, tx: mpsc::Sender<Want>) {
    let mut from = BufReader::new(from).take(0);
    let mut line = Vec::new();
    loop {
        line.clear();
        from.set_limit(MAX_LINE);
        match from.read_until(b'\n', &mut line).await {
            Ok(n) if n > 0 => {}
            _ => return,
        }
        let Ok(want) = serde_json::from_slice::<Want>(&line) else { return };
        if !want.allowed() || tx.send(want).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use tokio::io::{DuplexStream, Lines, ReadHalf, WriteHalf};
    use tokio::net::UdpSocket;

    const FRONT: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 12);
    const SERVER: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 13);

    struct Window(Lines<BufReader<ReadHalf<DuplexStream>>>, WriteHalf<DuplexStream>);
    impl Window {
        fn open(host: Host) -> Self {
            let (a, b) = tokio::io::duplex(4096);
            tokio::spawn(run(b, host));
            let (r, w) = tokio::io::split(a);
            Self(BufReader::new(r).lines(), w)
        }
        async fn ask(&mut self, on: bool, port: u16) {
            let want = Want { on, targets: vec![Target { address: SERVER, ports: vec![port] }] };
            self.1.write_all(format!("{}\n", serde_json::to_string(&want).unwrap()).as_bytes()).await.unwrap();
        }
        async fn until(&mut self, phase: Phase) -> Status {
            timeout(Duration::from_secs(8), async {
                loop {
                    let line = self.0.next_line().await.unwrap().expect("the session ended");
                    let s: Status = serde_json::from_str(&line).unwrap();
                    if s.phase == phase { return s }
                }
            }).await.unwrap_or_else(|_| panic!("never got to {phase:?}"))
        }
    }

    struct Flag(&'static AtomicUsize);
    impl Drop for Flag {
        fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); }
    }
    async fn let_go(held: &AtomicUsize) {
        for _ in 0..100 {
            if held.load(Ordering::SeqCst) == 0 { return }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the address was kept");
    }

    #[tokio::test]
    async fn on_plays_and_off_or_quitting_lets_go() {
        static HELD: AtomicUsize = AtomicUsize::new(0);
        let host = Host {
            lookup: || Some(FRONT),
            hold: |_| { HELD.fetch_add(1, Ordering::SeqCst); Ok(Box::new(Flag(&HELD))) },
            network: String::new,
        };
        let server = crate::relay::tests::udp_server(FRONT, SERVER).await;
        let port = server.local_addr().unwrap().port();
        let mut w = Window::open(host);
        w.until(Phase::Off).await;
        w.ask(true, port).await;
        assert!(w.until(Phase::On).await.running[0].blocked.is_empty());
        let c = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        c.send_to(b"hi", (FRONT, port)).await.unwrap();
        let mut b = [0; 8];
        let (n, _) = timeout(Duration::from_secs(2), server.recv_from(&mut b)).await.unwrap().unwrap();
        assert_eq!(&b[..n], b"hi");
        assert!(w.until(Phase::On).await.running[0].playing);

        w.ask(false, port).await;
        w.until(Phase::Off).await;
        let_go(&HELD).await;

        w.ask(true, port).await;
        w.until(Phase::On).await;
        assert_eq!(HELD.load(Ordering::SeqCst), 1);
        drop(w);
        let_go(&HELD).await;
    }

    #[tokio::test]
    async fn a_new_network_lets_go_and_looks_again() {
        static MOVED: AtomicBool = AtomicBool::new(false);
        static HELD: AtomicUsize = AtomicUsize::new(0);
        let host = Host {
            lookup: || (!MOVED.load(Ordering::SeqCst)).then_some(FRONT),
            hold: |_| { HELD.fetch_add(1, Ordering::SeqCst); Ok(Box::new(Flag(&HELD))) },
            network: || MOVED.load(Ordering::SeqCst).to_string(),
        };
        let mut w = Window::open(host);
        w.ask(true, 45991).await;
        w.until(Phase::On).await;
        MOVED.store(true, Ordering::SeqCst);
        w.until(Phase::NoInternet).await;
        let_go(&HELD).await;
    }

    #[tokio::test]
    async fn it_backs_off_when_the_internet_breaks() {
        static HELD: AtomicUsize = AtomicUsize::new(0);
        let host = Host {
            lookup: || (HELD.load(Ordering::SeqCst) == 0).then_some(FRONT),
            hold: |_| { HELD.fetch_add(1, Ordering::SeqCst); Ok(Box::new(Flag(&HELD))) },
            network: String::new,
        };
        let mut w = Window::open(host);
        w.ask(true, 45992).await;
        assert!(w.until(Phase::Vpn).await.running.is_empty());
        let_go(&HELD).await;
    }

    #[tokio::test]
    async fn nonsense_ends_the_session() {
        let host = Host { lookup: || None, hold: |_| Err(Phase::Failed), network: String::new };
        for bad in ["nonsense\n".to_string(), "x".repeat(70_000),
            r#"{"on":true,"targets":[{"address":"8.8.8.8","ports":[53]}]}"#.to_string() + "\n"] {
            let mut w = Window::open(host);
            w.until(Phase::Off).await;
            let _ = w.1.write_all(bad.as_bytes()).await;
            let end = timeout(Duration::from_secs(5), w.0.next_line()).await.expect("still going");
            assert!(matches!(end, Ok(None) | Err(_)));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_lasting_problem_doesnt_keep_asking() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let host = Host {
            lookup: || { ASKED.fetch_add(1, Ordering::SeqCst); Some(FRONT) },
            hold: |_| Err(Phase::Direct),
            network: String::new,
        };
        let mut w = Window::open(host);
        w.ask(true, 45993).await;
        w.until(Phase::Direct).await;
        tokio::time::sleep(Duration::from_secs(240)).await;
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);
    }
}
