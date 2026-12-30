//! What the person set, kept in their own part of the registry.
use std::io;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

use crate::rules::{home, parse_ports, Target, Want};

const KEY: &str = r"Software\Hairpin";
const VALUE: &str = "Settings";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The uninstaller removes the entry with the app's name.
const NAME: &str = "Hairpin";
/// Tells a start with Windows from one by hand.
pub const AUTOSTART: &str = "--autostart";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    pub address: String,
    pub ports: String,
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub on: bool,
    pub advanced: bool,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub servers: Vec<Server>,
}

/// What's wrong, and with which box.
#[derive(Debug, PartialEq, Serialize)]
pub struct Wrong {
    pub field: &'static str,
    pub message: String,
}
fn wrong<T>(field: &'static str, message: impl Into<String>) -> Result<T, Wrong> {
    Err(Wrong { field, message: message.into() })
}

impl Server {
    pub fn target(&self) -> Result<Target, Wrong> {
        let ports = parse_ports(&self.ports).or_else(|m| wrong("ports", m))?;
        match self.address.trim().parse::<Ipv4Addr>() {
            Ok(address) if home(address) => Ok(Target { address, ports }),
            Ok(_) => wrong("address", "That's not a home address. It usually starts with 192.168."),
            Err(_) => wrong("address", "Type the server's home address, such as 192.168.1.20."),
        }
    }
}

impl Settings {
    pub fn check(&self) -> Result<(), Wrong> {
        if self.servers.len() > 32 {
            return wrong("name", "Hairpin can hold up to 32 servers.");
        }
        let mut taken: Vec<(u16, &str)> = Vec::new();
        for s in &self.servers {
            if s.name.trim().is_empty() {
                return wrong("name", "Type a name.");
            }
            let target = s.target()?;
            if !s.on { continue }
            if let Some((port, other)) = taken.iter().find(|(p, _)| target.ports.contains(p)) {
                return wrong("ports", format!("{other} and {} both use port {port}. Only one of them can be on.", s.name.trim()));
            }
            taken.extend(target.ports.iter().map(|p| (*p, s.name.trim())));
        }
        Ok(())
    }

    pub fn want(&self) -> Want {
        let targets = self.servers.iter().filter(|s| s.on).filter_map(|s| s.target().ok()).collect();
        Want { on: self.on, targets }
    }

    pub fn load() -> Self {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let text = user.open_subkey(KEY).and_then(|k| k.get_value::<String, _>(VALUE)).unwrap_or_default();
        let mut s: Self = serde_json::from_str(&text).unwrap_or_default();
        s.start_with_windows = user.open_subkey(RUN).and_then(|k| k.get_value::<String, _>(NAME)).is_ok();
        s
    }

    pub fn save(&self) -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        user.create_subkey(KEY)?.0.set_value(VALUE, &serde_json::to_string(self)?)?;
        let run = user.open_subkey_with_flags(RUN, KEY_SET_VALUE)?;
        if self.start_with_windows {
            return run.set_value(NAME, &format!("\"{}\" {AUTOSTART}", std::env::current_exe()?.display()));
        }
        match run.delete_value(NAME) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, address: &str, ports: &str, on: bool) -> Server {
        Server { name: name.into(), address: address.into(), ports: ports.into(), on }
    }
    fn field(servers: Vec<Server>) -> Option<&'static str> {
        Settings { servers, ..Default::default() }.check().err().map(|w| w.field)
    }

    #[test]
    fn mistakes_name_their_box() {
        let ip = "192.168.1.20";
        assert_eq!(field(vec![server("A", ip, "1", true), server("B", ip, "2", true)]), None);
        assert_eq!(field(vec![server(" ", ip, "1", true)]), Some("name"));
        assert_eq!(field(vec![server("A", "8.8.8.8", "1", true)]), Some("address"));
        assert_eq!(field(vec![server("A", "home", "1", true)]), Some("address"));
        assert_eq!(field(vec![server("A", ip, "", true)]), Some("ports"));
    }

    #[test]
    fn two_that_are_on_cant_share_a_port() {
        let a = server("A", "192.168.1.20", "10-20", true);
        assert_eq!(field(vec![a.clone(), server("B", "192.168.1.21", "15", true)]), Some("ports"));
        assert_eq!(field(vec![a, server("B", "192.168.1.21", "15", false)]), None);
    }

    #[test]
    fn only_servers_that_are_on_are_asked_for() {
        let s = Settings { on: true, servers: vec![server("A", " 192.168.1.20 ", "1", true), server("B", "192.168.1.20", "2", false)], ..Default::default() };
        assert_eq!(s.want().targets.len(), 1);
        assert!(s.want().allowed());
    }
}
