//! The Windows side: finding the internet address and making it this PC's own for a while.
use std::net::Ipv4Addr;
use std::thread::sleep;
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::{IpDadStatePreferred, AF_INET, SOCKADDR_INET};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use crate::rules::{public, Phase};

/// Only administrators can write here. It holds the address taken over, for tidying up after a crash.
const KEY: &str = r"SOFTWARE\Natback";
const VALUE: &str = "Address";

pub fn lookup() -> Option<Ipv4Addr> {
    // Windows' own list of trusted certificates: with ureq's built-in one, Windows refuses the site.
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).tls_config(tls).build().into();
    let text = agent.get("https://api.ipify.org").call().ok()?.body_mut().with_config().limit(64).read_to_string().ok()?;
    text.trim().parse().ok().filter(|ip| public(*ip))
}

fn ip_of(a: &SOCKADDR_INET) -> Ipv4Addr {
    // Every table here is asked for IPv4 only.
    Ipv4Addr::from(unsafe { a.Ipv4.sin_addr.S_un.S_addr }.to_ne_bytes())
}

fn addresses() -> Vec<MIB_UNICASTIPADDRESS_ROW> {
    let mut table = std::ptr::null_mut();
    unsafe {
        if GetUnicastIpAddressTable(AF_INET, &mut table) != ERROR_SUCCESS { return Vec::new() }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize).to_vec();
        FreeMibTable(table.cast());
        rows
    }
}

/// The ways out to the internet and this PC's address on each. Other adapters, such as virtual
/// ones that come and go, don't count.
pub fn network() -> String {
    let all = addresses();
    let mut table = std::ptr::null_mut();
    let mut out = Vec::new();
    unsafe {
        if GetIpForwardTable2(AF_INET, &mut table) != ERROR_SUCCESS { return String::new() }
        for r in std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) {
            if r.DestinationPrefix.PrefixLength != 0 { continue }
            let mine: Vec<_> = all.iter().filter(|a| a.InterfaceIndex == r.InterfaceIndex).map(|a| ip_of(&a.Address)).collect();
            out.push(format!("{} {} {mine:?}", r.InterfaceIndex, ip_of(&r.NextHop)));
        }
        FreeMibTable(table.cast());
    }
    out.sort();
    out.join("|")
}

fn row(ip: Ipv4Addr) -> Option<MIB_UNICASTIPADDRESS_ROW> {
    let loopback = addresses().into_iter().find(|a| ip_of(&a.Address) == Ipv4Addr::LOCALHOST)?;
    let mut row = MIB_UNICASTIPADDRESS_ROW::default();
    unsafe { InitializeUnicastIpAddressEntry(&mut row) };
    row.InterfaceLuid = loopback.InterfaceLuid;
    row.InterfaceIndex = loopback.InterfaceIndex;
    row.Address.Ipv4.sin_family = AF_INET;
    row.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    row.OnLinkPrefixLength = 32;
    row.SkipAsSource = true;
    row.DadState = IpDadStatePreferred;
    Some(row)
}

struct Held(Ipv4Addr);
impl Drop for Held {
    fn drop(&mut self) {
        remove(self.0);
    }
}

fn remove(ip: Ipv4Addr) {
    let Some(row) = row(ip) else { return };
    let _ = unsafe { DeleteUnicastIpAddressEntry(&row) };
    // The note stays if the address does, so the next start tries again.
    if !addresses().iter().any(|a| ip_of(&a.Address) == ip) {
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(KEY) {
            let _ = key.0.delete_value(VALUE);
        }
    }
}

/// Windows forgets an address added this way at the next restart.
pub fn hold(ip: Ipv4Addr) -> Result<Box<dyn Send>, Phase> {
    if addresses().iter().any(|a| ip_of(&a.Address) == ip) {
        return Err(Phase::Direct);
    }
    let row = row(ip).ok_or(Phase::Failed)?;
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(KEY).map_err(|_| Phase::Failed)?;
    key.set_value(VALUE, &ip.to_string()).map_err(|_| Phase::Failed)?;
    let held = Held(ip);
    if unsafe { CreateUnicastIpAddressEntry(&row) } != ERROR_SUCCESS {
        return Err(Phase::Failed);
    }
    for _ in 0..50 {
        if addresses().iter().any(|a| ip_of(&a.Address) == ip && a.DadState == IpDadStatePreferred) {
            return Ok(Box::new(held));
        }
        sleep(Duration::from_millis(100));
    }
    Err(Phase::Failed)
}

/// Removes the address a crash left behind: the noted one, and only from the loopback.
pub fn tidy() {
    let noted = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(KEY).and_then(|k| k.get_value::<String, _>(VALUE));
    if let Some(ip) = noted.ok().and_then(|t| t.parse().ok()).filter(|ip| public(*ip)) {
        remove(ip);
    }
}

pub fn forget() {
    let _ = RegKey::predef(HKEY_LOCAL_MACHINE).delete_subkey(KEY);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_this_pc() {
        assert!(addresses().iter().any(|a| ip_of(&a.Address) == Ipv4Addr::LOCALHOST));
        let r = row("192.0.2.1".parse().unwrap()).unwrap();
        assert_eq!((ip_of(&r.Address), r.OnLinkPrefixLength), ("192.0.2.1".parse().unwrap(), 32));
        assert_eq!(network(), network());
    }

    /// Needs the internet: cargo test -- --ignored
    #[test]
    #[ignore]
    fn finds_the_real_address() {
        assert!(lookup().is_some());
    }
}
