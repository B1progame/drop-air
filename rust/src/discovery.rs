//! mDNS discovery, compatible with the Python edition. No keys or codes are announced.

use crate::state::{clean_device_name, lock, Peer, Store};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

const SERVICE: &str = "_dropair._tcp.local.";
static NEXT_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static ACTIVE_PROBES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// Prefer directly connected subnets over addresses that depend on a gateway.
// A subnet match is only a routing hint, not proof that the peer is reachable.
fn select_address(
    addresses: impl Iterator<Item = Ipv4Addr>,
    local: &[(Ipv4Addr, Ipv4Addr)],
) -> Option<Ipv4Addr> {
    let mut candidates: Vec<_> = addresses
        .filter(|ip| {
            !ip.is_unspecified()
                && !ip.is_loopback()
                && !ip.is_multicast()
                && !ip.is_broadcast()
                && !local.iter().any(|(own, _)| own == ip)
                && (ip.is_private()
                    || ip.is_link_local()
                    || local.iter().any(|(own, mask)| {
                        let mask = u32::from(*mask);
                        mask != 0 && (u32::from(*own) & mask) == (u32::from(*ip) & mask)
                    }))
        })
        .collect();
    candidates.sort_by_key(|ip| {
        let best_prefix = local
            .iter()
            .filter_map(|(own, mask)| {
                let mask = u32::from(*mask);
                ((u32::from(*own) & mask) == (u32::from(*ip) & mask)).then_some(mask.count_ones())
            })
            .max()
            .unwrap_or(0);
        (std::cmp::Reverse(best_prefix), *ip)
    });
    candidates.first().copied()
}

fn allowed_interface(interface: &crate::network::NetworkInterface, mode: &str) -> bool {
    match mode {
        "ethernet" => interface.kind == crate::network::InterfaceKind::Ethernet,
        "wifi" => interface.kind == crate::network::InterfaceKind::Wifi,
        "auto" => true,
        _ => false,
    }
}

// Connecting a UDP socket selects a route without sending a datagram. This is
// a snapshot only: policy routing may differ for TCP, and routes can change.
fn routed_source(ip: Ipv4Addr, port: u16) -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((ip, port)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

fn route_allowed(
    source: Option<Ipv4Addr>,
    interfaces: &[crate::network::NetworkInterface],
    mode: &str,
) -> bool {
    mode == "auto"
        || source.is_some_and(|source| {
            interfaces
                .iter()
                .any(|interface| interface.address == source && allowed_interface(interface, mode))
        })
}

pub(crate) fn destination_allowed(ip: Ipv4Addr, port: u16, mode: &str) -> bool {
    route_allowed(routed_source(ip, port), &crate::network::interfaces(), mode)
}

fn addresses(mode: &str) -> Vec<IpAddr> {
    let mut addresses: Vec<_> = crate::network::interfaces()
        .into_iter()
        .filter(|interface| allowed_interface(interface, mode))
        .map(|interface| IpAddr::V4(interface.address))
        .collect();
    addresses.sort();
    addresses.dedup();
    addresses
}

fn is_local_address(ip: Ipv4Addr, interfaces: &[crate::network::NetworkInterface]) -> bool {
    interfaces.iter().any(|interface| interface.address == ip)
}

// Re-evaluate peer selection when an address or subnet changes. Link speed is left out:
// Wi-Fi changes it all the time and every restart drops the list of nearby PCs.
fn interface_snapshot(mode: &str) -> Vec<(String, Ipv4Addr, Ipv4Addr, String)> {
    let mut snapshot: Vec<_> = crate::network::interfaces()
        .into_iter()
        .filter(|interface| allowed_interface(interface, mode))
        .map(|interface| (interface.name, interface.address, interface.netmask, format!("{:?}", interface.kind)))
        .collect();
    snapshot.sort();
    snapshot
}

fn transport_for(ip: Ipv4Addr, interfaces: &[crate::network::NetworkInterface]) -> &'static str {
    use crate::network::InterfaceKind;
    let matched = interfaces
        .iter()
        .filter(|interface| {
            let mask = u32::from(interface.netmask);
            mask != 0 && (u32::from(interface.address) & mask) == (u32::from(ip) & mask)
        })
        .max_by_key(|interface| u32::from(interface.netmask).count_ones());
    match matched.map(|interface| interface.kind) {
        Some(InterfaceKind::Ethernet) => "Ethernet",
        Some(InterfaceKind::Wifi) => "Wi-Fi",
        _ => "LAN",
    }
}

// TCP probes send no application data or credentials. They establish reachability,
// not peer identity or measured throughput. Restrict probes to directly connected
// subnets, cap their number, and run them in parallel off the discovery loop.
fn fastest_reachable(mut addresses: Vec<Ipv4Addr>, port: u16, mode: &str) -> Option<Ipv4Addr> {
    let all_interfaces = crate::network::interfaces();
    addresses.retain(|ip| !is_local_address(*ip, &all_interfaces));
    let interfaces: Vec<_> = all_interfaces
        .into_iter()
        .filter(|interface| allowed_interface(interface, mode))
        .collect();
    addresses.sort();
    addresses.dedup();
    let candidates: Vec<_> = addresses
        .into_iter()
        .filter_map(|ip| {
            if !destination_allowed(ip, port, mode) {
                return None;
            }
            let speed = interfaces
                .iter()
                .filter(|interface| {
                    let mask = u32::from(interface.netmask);
                    mask != 0
                        && ip != interface.address
                        && !ip.is_unspecified()
                        && !ip.is_loopback()
                        && !ip.is_multicast()
                        && !ip.is_broadcast()
                        && (u32::from(interface.address) & mask) == (u32::from(ip) & mask)
                })
                .map(|interface| interface.speed_bps.unwrap_or(0))
                .max()?;
            Some((ip, speed))
        })
        .take(8)
        .collect();
    let mut reachable = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .into_iter()
            .map(|(ip, speed)| {
                scope.spawn(move || {
                    let address = std::net::SocketAddr::from((ip, port));
                    std::net::TcpStream::connect_timeout(&address, Duration::from_millis(400))
                        .is_ok()
                        .then_some((ip, speed))
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect::<Vec<_>>()
    });
    reachable.sort_by_key(|(ip, speed)| (std::cmp::Reverse(*speed), *ip));
    reachable.first().map(|(ip, _)| *ip)
}

pub fn start(store: Arc<Store>) {
    std::thread::spawn(move || loop {
        if let Err(error) = run(&store) {
            *lock(&store.discovery_status) = format!("Network discovery unavailable: {error}");
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

/// Browses and advertises until a rediscover is requested or the network changes.
fn run(store: &Arc<Store>) -> Result<(), mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    let events = daemon.browse(SERVICE)?;
    let mode = crate::network::effective_mode(&store.settings().network_mode);
    let address = addresses(&mode);
    let interface_state = interface_snapshot(&mode);
    let mut registered: Option<(String, String)> = None;
    *lock(&store.discovery_status) = "Searching local network".into();
    lock(&store.peers).clear();
    let mut ticks = 0u32;
    loop {
        while let Ok(event) = events.try_recv() {
            handle(store, event);
        }
        let settings = store.settings();
        let wanted = settings
            .discoverable
            .then(|| clean_device_name(&settings.device_name));
        if wanted.as_deref() != registered.as_ref().map(|r| r.0.as_str()) {
            if let Some((_, fullname)) = registered.take() {
                let _ = daemon.unregister(&fullname);
            }
            if let Some(name) = wanted.filter(|_| !address.is_empty()) {
                let properties = [
                    ("protocol", "1"),
                    ("id", store.device_id.as_str()),
                    ("name", name.as_str()),
                ];
                let host = format!("dropair-{}.local.", &store.device_id[..8]);
                let info = ServiceInfo::new(
                    SERVICE,
                    &store.device_id,
                    &host,
                    address
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                    store.port(),
                    &properties[..],
                )?;
                let fullname = info.get_fullname().to_string();
                daemon.register(info)?;
                registered = Some((name, fullname));
            }
        }
        std::thread::sleep(Duration::from_secs(1));
        ticks += 1;
        let changed = ticks % 2 == 0 && interface_snapshot(&mode) != interface_state;
        if std::mem::take(&mut *lock(&store.rediscover)) || changed {
            if let Some((_, fullname)) = registered {
                let _ = daemon.unregister(&fullname);
            }
            let _ = daemon.shutdown();
            return Ok(());
        }
    }
}

fn handle(store: &Arc<Store>, event: ServiceEvent) {
    match event {
        ServiceEvent::ServiceResolved(info) => {
            let property = |key| info.get_property_val_str(key).unwrap_or("");
            let device_id = property("id").to_lowercase();
            let valid = property("protocol") == "1"
                && (16..=32).contains(&device_id.len())
                && device_id.bytes().all(|b| b.is_ascii_hexdigit())
                && device_id != store.device_id
                && info.get_port() >= 1024;
            let mode = crate::network::effective_mode(&store.settings().network_mode);
            let all_interfaces = crate::network::interfaces();
            let local: Vec<_> = all_interfaces.iter()
                .filter(|interface| allowed_interface(interface, &mode))
                .map(|interface| (interface.address, interface.netmask))
                .collect();
            let address = select_address(
                info.get_addresses().iter().filter_map(|ip| match ip {
                    IpAddr::V4(ip) if !is_local_address(*ip, &all_interfaces) && destination_allowed(*ip, info.get_port(), &mode) => Some(*ip),
                    _ => None,
                }),
                &local,
            );
            let address = address.filter(|ip| {
                mode == "auto"
                    || local.iter().any(|(own, mask)| {
                        let mask = u32::from(*mask);
                        mask != 0 && (u32::from(*own) & mask) == (u32::from(*ip) & mask)
                    })
            });
            if let (true, Some(address)) = (valid, address) {
                let generation = NEXT_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let peer = Peer {
                    device_id: device_id.clone(),
                    device_name: clean_device_name(property("name")),
                    address: address.to_string(),
                    port: info.get_port(),
                    transports: vec![transport_for(
                        address,
                        &crate::network::interfaces()
                            .into_iter()
                            .filter(|interface| allowed_interface(interface, &mode))
                            .collect::<Vec<_>>(),
                    )],
                    fullname: info.get_fullname().to_string(),
                    discovery_generation: generation,
                };
                lock(&store.peers).insert(device_id.clone(), peer);
                let candidates: Vec<_> = info
                    .get_addresses()
                    .iter()
                    .filter_map(|ip| match ip {
                        IpAddr::V4(ip) => Some(*ip),
                        _ => None,
                    })
                    .collect();
                let store = Arc::clone(store);
                let fullname = info.get_fullname().to_string();
                let port = info.get_port();
                if ACTIVE_PROBES
                    .fetch_update(
                        std::sync::atomic::Ordering::Relaxed,
                        std::sync::atomic::Ordering::Relaxed,
                        |count| (count < 4).then_some(count + 1),
                    )
                    .is_ok()
                {
                    std::thread::spawn(move || {
                        if let Some(address) = fastest_reachable(candidates, port, &mode)
                            .filter(|ip| destination_allowed(*ip, port, &mode))
                        {
                            if let Some(peer) = lock(&store.peers).get_mut(&device_id) {
                                if peer.fullname == fullname
                                    && peer.port == port
                                    && peer.discovery_generation == generation
                                    && crate::network::effective_mode(&store.settings().network_mode) == mode
                                {
                                    peer.address = address.to_string();
                                    peer.transports = vec![transport_for(
                                        address,
                                        &crate::network::interfaces()
                                            .into_iter()
                                            .filter(|interface| allowed_interface(interface, &mode))
                                            .collect::<Vec<_>>(),
                                    )];
                                }
                            }
                        }
                        ACTIVE_PROBES.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                    });
                }
            } else if valid {
                // A refreshed service with no eligible address must not keep an
                // earlier endpoint that may now route over a disallowed network.
                let fullname = info.get_fullname();
                lock(&store.peers).retain(|id, peer| id != &device_id || peer.fullname != fullname);
            }
        }
        ServiceEvent::ServiceRemoved(_, fullname) => {
            lock(&store.peers).retain(|_, p| p.fullname != fullname)
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_longest_direct_subnet_and_is_deterministic() {
        let local = [(
            Ipv4Addr::new(192, 168, 77, 1),
            Ipv4Addr::new(255, 255, 255, 0),
        )];
        let remote = [
            Ipv4Addr::new(192, 168, 188, 2),
            Ipv4Addr::new(192, 168, 77, 2),
        ];
        assert_eq!(select_address(remote.into_iter(), &local), Some(remote[1]));
        assert_eq!(
            select_address(remote.into_iter().rev(), &local),
            Some(remote[1])
        );
    }
    #[test]
    fn accepts_direct_public_addresses_but_not_remote_public_addresses() {
        let local = [(Ipv4Addr::new(8, 8, 8, 1), Ipv4Addr::new(255, 255, 255, 0))];
        let direct = Ipv4Addr::new(8, 8, 8, 2);
        let remote = Ipv4Addr::new(1, 1, 1, 1);
        assert_eq!(
            select_address([remote, direct].into_iter(), &local),
            Some(direct)
        );
        assert_eq!(select_address([remote].into_iter(), &local), None);
    }

    #[test]
    fn labels_matched_interface_without_assuming_wifi() {
        use crate::network::{InterfaceKind, NetworkInterface};
        let interface = NetworkInterface {
            name: "ethernet".into(),
            address: Ipv4Addr::new(192, 168, 77, 1),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            kind: InterfaceKind::Ethernet,
            speed_bps: Some(1_000_000_000),
        };
        assert_eq!(
            transport_for(Ipv4Addr::new(192, 168, 77, 2), &[interface.clone()]),
            "Ethernet"
        );
        assert_eq!(
            transport_for(Ipv4Addr::new(192, 168, 78, 2), &[interface]),
            "LAN"
        );
    }
    #[test]
    fn mode_filters_interfaces_without_fallback() {
        use crate::network::{InterfaceKind, NetworkInterface};
        let interface = NetworkInterface {
            name: "wifi".into(),
            address: Ipv4Addr::new(192, 168, 1, 1),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            kind: InterfaceKind::Wifi,
            speed_bps: None,
        };
        assert!(!allowed_interface(&interface, "ethernet"));
        assert!(allowed_interface(&interface, "wifi"));
        assert!(!allowed_interface(&interface, "invalid"));
        // Even when Ethernet is selected, the Wi-Fi address belongs to this
        // machine and must never be treated as a remote peer.
        assert!(is_local_address(Ipv4Addr::new(192, 168, 1, 1), &[interface]));
    }
    #[test]
    fn mode_rejects_route_through_other_interface_or_unknown_source() {
        use crate::network::{InterfaceKind, NetworkInterface};
        let ethernet = NetworkInterface {
            name: "eth".into(),
            address: Ipv4Addr::new(192, 168, 1, 1),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            kind: InterfaceKind::Ethernet,
            speed_bps: None,
        };
        let wifi = NetworkInterface {
            name: "wifi".into(),
            address: Ipv4Addr::new(192, 168, 1, 2),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            kind: InterfaceKind::Wifi,
            speed_bps: None,
        };
        let interfaces = [ethernet, wifi];
        assert!(route_allowed(
            Some(interfaces[0].address),
            &interfaces,
            "ethernet"
        ));
        assert!(!route_allowed(
            Some(interfaces[1].address),
            &interfaces,
            "ethernet"
        ));
        assert!(!route_allowed(None, &interfaces, "ethernet"));
        assert!(route_allowed(
            Some(interfaces[1].address),
            &interfaces,
            "wifi"
        ));
    }
}
