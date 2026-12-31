// SPDX-License-Identifier: GPL-3.0-only

use ipnet::Ipv4Net;
use scopulus_model::{
    Hardware, Interface, InterfaceId, Lab, Network, NetworkId, Node, NodeId, Place, Placement,
    Problem, validate, warnings,
};

const LAN: NetworkId = NetworkId(1);
const IOT: NetworkId = NetworkId(2);
const NO_RANGE: NetworkId = NetworkId(3);

const SAME_ADDRESS: &str = "another interface on the same network has the same address";
const OUTSIDE_RANGE: &str = "its address is outside the range of its network";

/// Builds a lab with one interface for each address, numbered from 1, and
/// expects exactly these warnings. The lab can always be saved.
fn expect<const N: usize>(addresses: &[(NetworkId, [u8; 4])], expected: [(u64, &'static str); N]) {
    let node = NodeId(1);
    let network = |id, name: &str, start: Option<[u8; 4]>| Network {
        id,
        name: name.to_owned(),
        range: start.map(|start| Ipv4Net::new_assert(start.into(), 24).into()),
        vlan: None,
    };
    let interface = |(id, (network, address)): (u64, &(NetworkId, [u8; 4]))| Interface {
        id: InterfaceId(id),
        node,
        name: format!("eth{id}"),
        on_port: None,
        network: Some(*network),
        address: Some((*address).into()),
    };
    let lab = Lab {
        nodes: vec![Node {
            id: node,
            name: "server".to_owned(),
            placement: Placement::Physical {
                hardware: Hardware::Server,
                model: None,
            },
        }],
        networks: vec![
            network(LAN, "LAN", Some([192, 168, 1, 0])),
            network(IOT, "IoT", Some([192, 168, 1, 0])),
            network(NO_RANGE, "unknown range", None),
        ],
        interfaces: (1..).zip(addresses).map(interface).collect(),
        ..Lab::default()
    };

    assert_eq!(validate(&lab), []);
    let expected = expected.map(|(id, message)| Problem {
        place: Place::Interface(InterfaceId(id)),
        message,
    });
    assert_eq!(warnings(&lab), expected);
}

#[test]
fn a_good_lab_has_no_warnings() {
    expect(&[(LAN, [192, 168, 1, 10]), (LAN, [192, 168, 1, 11])], []);
}

#[test]
fn warns_on_every_device_with_the_same_address() {
    expect(
        &[
            (LAN, [192, 168, 1, 10]),
            (LAN, [192, 168, 1, 11]),
            (LAN, [192, 168, 1, 10]),
        ],
        [(1, SAME_ADDRESS), (3, SAME_ADDRESS)],
    );
}

#[test]
fn separate_networks_can_use_the_same_address() {
    expect(&[(LAN, [192, 168, 1, 10]), (IOT, [192, 168, 1, 10])], []);
}

#[test]
fn warns_when_an_address_is_outside_its_network() {
    expect(&[(LAN, [192, 168, 2, 10])], [(1, OUTSIDE_RANGE)]);
}

#[test]
fn an_unknown_range_gives_no_warning() {
    expect(&[(NO_RANGE, [192, 168, 2, 10])], []);
}
