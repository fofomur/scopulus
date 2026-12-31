// SPDX-License-Identifier: GPL-3.0-only

//! Starts from a small, valid home lab, breaks one thing, and expects exactly
//! that problem.

use std::net::Ipv4Addr;

use ipnet::{IpNet, Ipv4Net};
use scopulus_model::{
    Carries, Hardware, Interface, InterfaceId, Lab, Link, Listener, Network, NetworkId,
    NetworkStack, Node, NodeId, Place, Placement, Problem, Protocol, Router, Service, ServiceId,
    Switch, SwitchPort, validate,
};

const GATEWAY: NodeId = NodeId(1);
const SWITCH: NodeId = NodeId(2);
const SERVER: NodeId = NodeId(3);
const DOCKER_HOST: NodeId = NodeId(4);
const PROXY: NodeId = NodeId(5);
const VPN_CLIENT: NodeId = NodeId(6);
const DOWNLOADS: NodeId = NodeId(7);
const MISSING_NODE: NodeId = NodeId(99);

const WAN: InterfaceId = InterfaceId(1);
const LAN_PORT: InterfaceId = InterfaceId(2);
const IOT_VLAN: InterfaceId = InterfaceId(3);
const UPLINK: InterfaceId = InterfaceId(4);
const SWITCH_PORT: InterfaceId = InterfaceId(5);
const SERVER_PORT: InterfaceId = InterfaceId(6);
const DOCKER_HOST_PORT: InterfaceId = InterfaceId(7);
const VPN_CLIENT_PORT: InterfaceId = InterfaceId(8);
const MISSING_INTERFACE: InterfaceId = InterfaceId(99);

const LAN: NetworkId = NetworkId(1);
const IOT: NetworkId = NetworkId(2);
const DOCKER: NetworkId = NetworkId(3);
const MISSING_NETWORK: NetworkId = NetworkId(99);

const WEB: ServiceId = ServiceId(1);
const DOWNLOADS_PAGE: ServiceId = ServiceId(2);

/// A router with a LAN and a VLAN, a switch, and a server. The server runs a
/// virtual machine with Docker and three containers: a proxy that uses the
/// machine's network, a VPN client, and a download tool behind that client.
fn home_lab() -> Lab {
    Lab {
        nodes: vec![
            physical(GATEWAY, "gateway", Hardware::Router),
            physical(SWITCH, "switch", Hardware::Switch),
            physical(SERVER, "server", Hardware::Server),
            node(
                DOCKER_HOST,
                "docker-host",
                Placement::VirtualMachine { host: SERVER },
            ),
            container(PROXY, "proxy", NetworkStack::SharedWith(DOCKER_HOST)),
            container(VPN_CLIENT, "vpn-client", NetworkStack::Own),
            container(DOWNLOADS, "downloads", NetworkStack::SharedWith(VPN_CLIENT)),
        ],
        routers: vec![Router {
            node: GATEWAY,
            internet: Some(WAN),
            gateway_for: vec![LAN_PORT, IOT_VLAN],
        }],
        switches: vec![Switch {
            node: SWITCH,
            ports: vec![
                SwitchPort {
                    interface: UPLINK,
                    carries: Carries::Only {
                        untagged: Some(LAN),
                        tagged: vec![IOT],
                    },
                },
                SwitchPort {
                    interface: SWITCH_PORT,
                    carries: Carries::Everything,
                },
            ],
        }],
        interfaces: vec![
            interface(WAN, GATEWAY, "wan", None),
            interface(LAN_PORT, GATEWAY, "lan", Some(LAN)),
            Interface {
                on_port: Some(LAN_PORT),
                ..interface(IOT_VLAN, GATEWAY, "iot", Some(IOT))
            },
            interface(UPLINK, SWITCH, "port 1", None),
            interface(SWITCH_PORT, SWITCH, "port 2", None),
            interface(SERVER_PORT, SERVER, "eno1", Some(LAN)),
            interface(DOCKER_HOST_PORT, DOCKER_HOST, "eth0", Some(LAN)),
            interface(VPN_CLIENT_PORT, VPN_CLIENT, "eth0", Some(DOCKER)),
        ],
        networks: vec![
            network(LAN, "LAN", [192, 168, 1, 0], None),
            network(IOT, "IoT", [192, 168, 20, 0], Some(20)),
            network(DOCKER, "media_default", [172, 18, 0, 0], None),
        ],
        links: vec![
            Link {
                a: LAN_PORT,
                b: UPLINK,
            },
            Link {
                a: SWITCH_PORT,
                b: SERVER_PORT,
            },
        ],
        services: vec![
            service(WEB, PROXY, "web", DOCKER_HOST_PORT, 443),
            service(
                DOWNLOADS_PAGE,
                DOWNLOADS,
                "downloads",
                VPN_CLIENT_PORT,
                8080,
            ),
        ],
    }
}

fn node(id: NodeId, name: &str, placement: Placement) -> Node {
    Node {
        id,
        name: name.to_owned(),
        placement,
    }
}

fn physical(id: NodeId, name: &str, hardware: Hardware) -> Node {
    let model = None;
    node(id, name, Placement::Physical { hardware, model })
}

fn container(id: NodeId, name: &str, network_stack: NetworkStack) -> Node {
    let placement = Placement::Container {
        host: DOCKER_HOST,
        image: format!("example/{name}"),
        network_stack,
    };
    node(id, name, placement)
}

fn interface(id: InterfaceId, node: NodeId, name: &str, network: Option<NetworkId>) -> Interface {
    Interface {
        id,
        node,
        name: name.to_owned(),
        on_port: None,
        network,
        address: None,
    }
}

fn network(id: NetworkId, name: &str, start: [u8; 4], vlan: Option<u16>) -> Network {
    Network {
        id,
        name: name.to_owned(),
        range: Some(range(start)),
        vlan,
    }
}

fn range(start: [u8; 4]) -> IpNet {
    Ipv4Net::new_assert(Ipv4Addr::from(start), 24).into()
}

fn service(id: ServiceId, node: NodeId, name: &str, on: InterfaceId, port: u16) -> Service {
    Service {
        id,
        node,
        name: name.to_owned(),
        listens_on: vec![Listener {
            interface: Some(on),
            protocol: Protocol::Tcp,
            port,
        }],
    }
}

/// Changes the valid lab and expects exactly these problems.
fn expect<const N: usize>(change: impl Fn(&mut Lab), expected: [(Place, &'static str); N]) {
    let mut lab = home_lab();
    change(&mut lab);
    assert_eq!(
        validate(&lab),
        expected.map(|(place, message)| Problem { place, message })
    );
}

fn change_node(lab: &mut Lab, id: NodeId, change: impl Fn(&mut Node)) {
    lab.nodes.iter_mut().filter(|n| n.id == id).for_each(change);
}

fn change_interface(lab: &mut Lab, id: InterfaceId, change: impl Fn(&mut Interface)) {
    let found = lab.interfaces.iter_mut().filter(|i| i.id == id);
    found.for_each(change);
}

fn change_network(lab: &mut Lab, id: NetworkId, change: impl Fn(&mut Network)) {
    let found = lab.networks.iter_mut().filter(|n| n.id == id);
    found.for_each(change);
}

fn change_uplink(lab: &mut Lab, untagged: Option<NetworkId>, tagged: &[NetworkId]) {
    let ports = lab.switches.iter_mut().flat_map(|s| &mut s.ports);
    for port in ports.filter(|port| port.interface == UPLINK) {
        port.carries = Carries::Only {
            untagged,
            tagged: tagged.to_vec(),
        };
    }
}

#[test]
fn accepts_a_valid_lab() {
    expect(|_| {}, []);
    assert_eq!(validate(&Lab::default()), []);
}

#[test]
fn accepts_two_devices_with_the_same_address() {
    let same = |interface: &mut Interface| interface.address = Some([192, 168, 1, 10].into());
    expect(
        |lab| {
            change_interface(lab, SERVER_PORT, same);
            change_interface(lab, DOCKER_HOST_PORT, same);
        },
        [],
    );
}

#[test]
fn every_id_is_used_once() {
    expect(
        |lab| lab.nodes.push(physical(SERVER, "copy", Hardware::Server)),
        [(Place::Node(SERVER), "its id is used twice")],
    );
    expect(
        |lab| lab.interfaces.push(interface(WAN, GATEWAY, "copy", None)),
        [(Place::Interface(WAN), "its id is used twice")],
    );
    expect(
        |lab| {
            let copy = network(LAN, "copy", [10, 0, 0, 0], None);
            lab.networks.push(copy);
        },
        [(Place::Network(LAN), "its id is used twice")],
    );
    expect(
        |lab| {
            let copy = service(WEB, SERVER, "copy", SERVER_PORT, 80);
            lab.services.push(copy);
        },
        [(Place::Service(WEB), "its id is used twice")],
    );
}

#[test]
fn everything_has_a_name() {
    expect(
        |lab| {
            change_node(lab, SERVER, |node| node.name.clear());
            change_interface(lab, WAN, |interface| " ".clone_into(&mut interface.name));
            change_network(lab, LAN, |network| network.name.clear());
            for service in &mut lab.services {
                service.name.clear();
            }
        },
        [
            (Place::Node(SERVER), "it needs a name"),
            (Place::Interface(WAN), "it needs a name"),
            (Place::Network(LAN), "it needs a name"),
            (Place::Service(WEB), "it needs a name"),
            (Place::Service(DOWNLOADS_PAGE), "it needs a name"),
        ],
    );
}

#[test]
fn a_host_exists_and_nothing_runs_on_itself() {
    let runs_on = |host| move |node: &mut Node| node.placement = Placement::VirtualMachine { host };
    expect(
        |lab| change_node(lab, SERVER, runs_on(MISSING_NODE)),
        [(Place::Node(SERVER), "its host does not exist")],
    );
    // The server and the virtual machine host each other. The containers are
    // not part of the circle, so they are not reported.
    expect(
        |lab| change_node(lab, SERVER, runs_on(DOCKER_HOST)),
        [
            (Place::Node(SERVER), "it runs on itself"),
            (Place::Node(DOCKER_HOST), "it runs on itself"),
        ],
    );
}

#[test]
fn a_container_shares_the_network_only_on_its_own_host() {
    const MESSAGE: &str =
        "it can share the network only with its host or a container on the same host";
    for other in [GATEWAY, MISSING_NODE] {
        expect(
            |lab| {
                lab.nodes
                    .push(container(NodeId(8), "new", NetworkStack::SharedWith(other)));
            },
            [(Place::Node(NodeId(8)), MESSAGE)],
        );
    }
    expect(
        |lab| {
            let itself = NetworkStack::SharedWith(NodeId(8));
            lab.nodes.push(container(NodeId(8), "new", itself));
        },
        [(Place::Node(NodeId(8)), "it shares the network with itself")],
    );
}

#[test]
fn a_container_that_shares_a_network_has_no_interfaces() {
    expect(
        |lab| {
            let extra = interface(InterfaceId(9), PROXY, "eth0", None);
            lab.interfaces.push(extra);
        },
        [(
            Place::Interface(InterfaceId(9)),
            "its container uses the network of another node",
        )],
    );
}

#[test]
fn an_interface_belongs_to_a_node_and_a_network() {
    expect(
        |lab| {
            let extra = interface(InterfaceId(9), MISSING_NODE, "eth0", Some(MISSING_NETWORK));
            lab.interfaces.push(extra);
        },
        [
            (Place::Interface(InterfaceId(9)), "its node does not exist"),
            (Place::Interface(InterfaceId(9)), "a network does not exist"),
        ],
    );
}

#[test]
fn a_vlan_interface_uses_a_physical_port_of_its_node() {
    let place = Place::Interface(IOT_VLAN);
    for (port, message) in [
        (MISSING_INTERFACE, "an interface does not exist"),
        (SERVER_PORT, "an interface belongs to another node"),
        (IOT_VLAN, "its port must be a physical one"),
    ] {
        expect(
            |lab| change_interface(lab, IOT_VLAN, |i| i.on_port = Some(port)),
            [(place, message)],
        );
    }
}

#[test]
fn a_network_has_a_valid_range_and_vlan() {
    expect(
        |lab| change_network(lab, LAN, |n| n.range = Some(range([192, 168, 1, 7]))),
        [(
            Place::Network(LAN),
            "its range must start at the network address",
        )],
    );
    for vlan in [0, 4095] {
        expect(
            |lab| change_network(lab, IOT, |network| network.vlan = Some(vlan)),
            [(
                Place::Network(IOT),
                "its VLAN number must be between 1 and 4094",
            )],
        );
    }
}

#[test]
fn a_router_uses_its_own_interfaces() {
    let place = Place::Router(GATEWAY);
    for (interface, message) in [
        (MISSING_INTERFACE, "an interface does not exist"),
        (SERVER_PORT, "an interface belongs to another node"),
        (WAN, "the internet interface cannot be a gateway too"),
    ] {
        expect(
            |lab| {
                for router in &mut lab.routers {
                    router.gateway_for.push(interface);
                }
            },
            [(place, message)],
        );
    }
}

#[test]
fn a_node_is_a_router_or_switch_only_once() {
    let router = |node| Router {
        node,
        internet: None,
        gateway_for: vec![],
    };
    let switch = |node| Switch {
        node,
        ports: vec![],
    };
    expect(
        |lab| {
            lab.routers.push(router(GATEWAY));
            lab.routers.push(router(MISSING_NODE));
            lab.switches.push(switch(SWITCH));
            lab.switches.push(switch(MISSING_NODE));
        },
        [
            (Place::Router(GATEWAY), "the node is already a router"),
            (Place::Router(MISSING_NODE), "its node does not exist"),
            (Place::Switch(SWITCH), "the node is already a switch"),
            (Place::Switch(MISSING_NODE), "its node does not exist"),
        ],
    );
    // A home router with built-in ports is both.
    expect(|lab| lab.switches.push(switch(GATEWAY)), []);
}

#[test]
fn a_switch_uses_its_own_ports_once() {
    let place = Place::Switch(SWITCH);
    for (interface, message) in [
        (MISSING_INTERFACE, "an interface does not exist"),
        (SERVER_PORT, "an interface belongs to another node"),
        (UPLINK, "a port is listed twice"),
    ] {
        expect(
            |lab| {
                for switch in &mut lab.switches {
                    let carries = Carries::Everything;
                    switch.ports.push(SwitchPort { interface, carries });
                }
            },
            [(place, message)],
        );
    }
}

#[test]
fn a_switch_port_carries_networks_that_make_sense() {
    let place = Place::Switch(SWITCH);
    expect(
        |lab| change_uplink(lab, Some(MISSING_NETWORK), &[IOT]),
        [(place, "a network does not exist")],
    );
    expect(
        |lab| change_uplink(lab, Some(IOT), &[IOT]),
        [(place, "a port carries the same network twice")],
    );
    expect(
        |lab| change_uplink(lab, None, &[LAN]),
        [(place, "a tagged network needs a VLAN number")],
    );
}

#[test]
fn a_link_connects_two_physical_ports_once() {
    for (a, b, message) in [
        (WAN, MISSING_INTERFACE, "an interface does not exist"),
        (
            IOT_VLAN,
            SWITCH_PORT,
            "it must end at the physical port, not at a VLAN",
        ),
        (WAN, WAN, "it connects an interface to itself"),
        (LAN_PORT, UPLINK, "the same link is listed twice"),
        (UPLINK, LAN_PORT, "the same link is listed twice"),
    ] {
        expect(
            |lab| lab.links.push(Link { a, b }),
            [(Place::Link(a, b), message)],
        );
    }
}

#[test]
fn a_service_listens_on_the_network_it_uses() {
    let place = Place::Service(ServiceId(3));
    for (node, on, port, message) in [
        (SERVER, SERVER_PORT, 0, "port 0 cannot be used"),
        (SERVER, MISSING_INTERFACE, 80, "an interface does not exist"),
        // The proxy uses the virtual machine's interfaces, not the server's.
        (
            PROXY,
            SERVER_PORT,
            80,
            "an interface belongs to another node",
        ),
    ] {
        expect(
            |lab| {
                let extra = service(ServiceId(3), node, "new", on, port);
                lab.services.push(extra);
            },
            [(place, message)],
        );
    }
    expect(
        |lab| {
            let mut extra = service(ServiceId(3), MISSING_NODE, "new", WAN, 80);
            extra.listens_on.clear();
            lab.services.push(extra);
        },
        [(place, "its node does not exist")],
    );
}
