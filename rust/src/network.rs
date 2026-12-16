//! Local interface metadata, obtained from the OS rather than adapter names.
use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceKind {
    Ethernet,
    Wifi,
    Other,
}

#[derive(Clone, Debug)]
pub struct NetworkInterface {
    pub name: String,
    pub address: Ipv4Addr,
    pub netmask: Ipv4Addr,
    pub kind: InterfaceKind,
    pub speed_bps: Option<u64>,
}

/// Choose the fastest interface with a known negotiated speed. Unknown-speed
/// interfaces remain eligible when no adapter reports its speed.
/// The chosen connection only limits traffic while it exists; an unplugged cable or
/// switched-off Wi-Fi must not stop all sending.
pub fn effective_mode(mode: &str) -> String {
    effective(mode, &interfaces()).into()
}

fn effective<'a>(mode: &'a str, interfaces: &[NetworkInterface]) -> &'a str {
    let present = match mode {
        "ethernet" => interfaces.iter().any(|i| i.kind == InterfaceKind::Ethernet),
        "wifi" => interfaces.iter().any(|i| i.kind == InterfaceKind::Wifi),
        _ => false,
    };
    if present { mode } else { "auto" }
}

pub fn preferred_address(interfaces: &[NetworkInterface]) -> Option<Ipv4Addr> {
    interfaces.iter().max_by_key(|interface| (interface.kind != InterfaceKind::Other, interface.speed_bps.unwrap_or(0), interface.kind == InterfaceKind::Ethernet)).map(|interface| interface.address)
}

fn usable_address(ip: Ipv4Addr) -> bool {
    !ip.is_unspecified() && !ip.is_loopback() && !ip.is_multicast() && !ip.is_broadcast()
}

#[cfg(any(windows, test))]
fn windows_kind(if_type: u32) -> InterfaceKind {
    match if_type {
        6 => InterfaceKind::Ethernet,
        71 => InterfaceKind::Wifi,
        _ => InterfaceKind::Other,
    }
}

pub fn interfaces() -> Vec<NetworkInterface> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| {
            if !interface.is_oper_up() || interface.is_loopback() {
                return None;
            }
            let if_addrs::IfAddr::V4(ref addr) = interface.addr else {
                return None;
            };
            if !usable_address(addr.ip) {
                return None;
            }
            let (kind, speed_bps) = metadata(&interface);
            Some(NetworkInterface {
                name: interface.name.clone(),
                address: addr.ip,
                netmask: addr.netmask,
                kind,
                speed_bps,
            })
        })
        .collect()
}

#[cfg(windows)]
fn metadata(interface: &if_addrs::Interface) -> (InterfaceKind, Option<u64>) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};
    let Some(index) = interface.index else {
        return (InterfaceKind::Other, None);
    };
    let mut row = MIB_IF_ROW2::default();
    row.InterfaceIndex = index;
    if unsafe { GetIfEntry2(&mut row) } != 0 {
        return (InterfaceKind::Other, None);
    }
    // IANA ifType: ethernetCsmacd (6), ieee80211 (71). VirtualBox, VMware and Hyper-V adapters
    // claim to be Ethernet too; only a real network card (bit 0, HardwareInterface) counts.
    let hardware = row.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
    let kind = if hardware { windows_kind(row.Type) } else { InterfaceKind::Other };
    let speed = row.TransmitLinkSpeed.min(row.ReceiveLinkSpeed);
    (kind, (speed > 0 && speed != u64::MAX).then_some(speed))
}

#[cfg(target_os = "linux")]
fn metadata(interface: &if_addrs::Interface) -> (InterfaceKind, Option<u64>) {
    use std::path::Path;
    let base = Path::new("/sys/class/net").join(&interface.name);
    let kind = if base.join("wireless").exists() || base.join("phy80211").exists() {
        InterfaceKind::Wifi
    } else if base.join("device").exists() && std::fs::read_to_string(base.join("type"))
        .ok()
        .as_deref()
        .map(str::trim)
        == Some("1")
    {
        InterfaceKind::Ethernet
    } else {
        InterfaceKind::Other
    };
    let speed = std::fs::read_to_string(base.join("speed"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|s| *s > 0)
        .and_then(|s| s.checked_mul(1_000_000));
    (kind, speed)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn metadata(_: &if_addrs::Interface) -> (InterfaceKind, Option<u64>) {
    (InterfaceKind::Other, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_private_link_local_and_public_interface_addresses() {
        for address in ["192.168.77.1", "169.254.2.3", "8.8.8.8"] {
            assert!(usable_address(address.parse().unwrap()), "{address}");
        }
        for address in ["0.0.0.0", "127.0.0.1", "224.0.0.1", "255.255.255.255"] {
            assert!(!usable_address(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn windows_interface_types_are_not_inferred_from_names() {
        assert_eq!(windows_kind(6), InterfaceKind::Ethernet);
        assert_eq!(windows_kind(71), InterfaceKind::Wifi);
        assert_eq!(windows_kind(24), InterfaceKind::Other);
    }

    #[test]
    fn a_missing_connection_falls_back_to_automatic() {
        let wifi = [NetworkInterface {
            name: "wlan".into(),
            address: Ipv4Addr::new(192, 168, 1, 2),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            kind: InterfaceKind::Wifi,
            speed_bps: None,
        }];
        assert_eq!(effective("ethernet", &wifi), "auto");
        assert_eq!(effective("wifi", &wifi), "wifi");
        assert_eq!(effective("auto", &wifi), "auto");
    }

    #[test]
    fn preferred_address_uses_link_speed_and_handles_unknown_speed() {
        let make = |address, kind, speed_bps| NetworkInterface { name: String::new(), address, netmask: Ipv4Addr::new(255,255,255,0), kind, speed_bps };
        let wifi = make(Ipv4Addr::new(192,168,1,2), InterfaceKind::Wifi, Some(100_000_000));
        let ethernet = make(Ipv4Addr::new(192,168,77,2), InterfaceKind::Ethernet, Some(1_000_000_000));
        assert_eq!(preferred_address(&[wifi.clone(), ethernet.clone()]), Some(ethernet.address));
        let other = make(Ipv4Addr::new(10,0,0,1), InterfaceKind::Other, Some(100_000_000_000));
        assert_eq!(preferred_address(&[wifi.clone(), other.clone()]), Some(wifi.address));
        assert_eq!(preferred_address(&[other.clone()]), Some(other.address));
        assert_eq!(preferred_address(&[make(wifi.address, InterfaceKind::Wifi, None)]), Some(wifi.address));
        assert_eq!(preferred_address(&[]), None);
    }
}
