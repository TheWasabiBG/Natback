//! What the window asks for and what the service answers, one line of JSON each.
use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

pub const PIPE: &str = r"\\.\pipe\natback";
/// Every port costs two sockets, and no game needs anywhere near this many.
const MAX_PORTS: usize = 64;
const MAX_TARGETS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Target {
    pub address: Ipv4Addr,
    pub ports: Vec<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Want {
    pub on: bool,
    pub targets: Vec<Target>,
}

impl Want {
    /// The service can't trust the window: any program on this PC could be asking.
    pub fn allowed(&self) -> bool {
        self.targets.len() <= MAX_TARGETS
            && self.targets.iter().all(|t| {
                home(t.address) && !t.ports.is_empty() && t.ports.len() <= MAX_PORTS && !t.ports.contains(&0)
            })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Off,
    Starting,
    On,
    NoInternet,
    /// The internet stopped working once the address was taken over, as it does with a VPN.
    Vpn,
    /// This PC has the internet address itself, so there's no router to work around.
    Direct,
    Failed,
    /// The window's own: the service doesn't answer, or serves someone else on this PC.
    NoService,
    InUse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Running {
    pub target: Target,
    pub playing: bool,
    /// Ports another program on this PC holds, such as "UDP 8777".
    pub blocked: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub phase: Phase,
    pub running: Vec<Running>,
}

pub fn home(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback()
}

pub fn public(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let shared = a == 100 && (64..128).contains(&b);
    !(home(ip) || shared || ip.is_link_local() || ip.is_documentation() || a == 0 || a >= 224)
}

/// "2456-2457, 27015" as single ports, in order and without repeats.
pub fn parse_ports(text: &str) -> Result<Vec<u16>, String> {
    let port = |s: &str| s.trim().parse::<u16>().ok().filter(|p| *p > 0);
    let mut all = BTreeSet::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let (Some(first), Some(last)) = (port(first), port(last)) else {
            return Err("Ports are numbers from 1 to 65535, such as 8777 or 2456-2457.".into());
        };
        if first > last {
            return Err(format!("Write the smaller port first: {last}-{first}."));
        }
        all.extend(first..=last);
    }
    match all.len() {
        0 => Err("Type the server's port.".into()),
        n if n > MAX_PORTS => Err(format!("That's {n} ports. A server can have up to {MAX_PORTS}.")),
        _ => Ok(all.into_iter().collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports() {
        assert_eq!(parse_ports("8777"), Ok(vec![8777]));
        assert_eq!(parse_ports(" 27015, 2456 - 2457,2456, "), Ok(vec![2456, 2457, 27015]));
        for bad in ["", " , ", "0", "65536", "-5", "5-", "a", "9-3", "1-65535", "8777 8778"] {
            assert!(parse_ports(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn addresses() {
        for ip in ["10.0.0.1", "172.16.0.1", "192.168.1.20", "127.0.0.1"] {
            assert!(home(ip.parse().unwrap()) && !public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["0.0.0.0", "100.64.0.1", "169.254.1.1", "192.0.2.1", "224.0.0.1", "255.255.255.255"] {
            assert!(!home(ip.parse().unwrap()) && !public(ip.parse().unwrap()), "{ip}");
        }
        assert!(public("8.8.8.8".parse().unwrap()) && public("100.128.0.1".parse().unwrap()));
    }

    #[test]
    fn the_service_refuses_other_places() {
        let want = |ip: &str, ports: Vec<u16>| Want { on: true, targets: vec![Target { address: ip.parse().unwrap(), ports }] };
        assert!(want("192.168.1.20", vec![8777]).allowed());
        assert!(!want("8.8.8.8", vec![53]).allowed());
        assert!(!want("192.168.1.20", vec![]).allowed());
        assert!(!want("192.168.1.20", vec![0]).allowed());
        assert!(!want("192.168.1.20", (1..=65).collect()).allowed());
    }
}
