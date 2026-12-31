// SPDX-License-Identifier: GPL-3.0-only

//! What a home lab consists of.
//!
//! A lab is a set of plain lists. Entities refer to each other by id.
//! [`validate`] checks the rules that the types cannot express, and
//! [`warnings`] finds mistakes that a real lab can have.

mod validate;
mod warnings;

use std::net::IpAddr;

use ipnet::IpNet;

pub use validate::{Place, Problem, validate};
pub use warnings::warnings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterfaceId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NetworkId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ServiceId(pub u64);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lab {
    pub nodes: Vec<Node>,
    pub routers: Vec<Router>,
    pub switches: Vec<Switch>,
    pub interfaces: Vec<Interface>,
    pub networks: Vec<Network>,
    pub links: Vec<Link>,
    pub services: Vec<Service>,
}

/// A physical device, a virtual machine or a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub placement: Placement,
}

/// A virtual machine or container cannot exist without naming its host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    Physical {
        hardware: Hardware,
        model: Option<HardwareModel>,
    },
    VirtualMachine {
        host: NodeId,
    },
    Container {
        host: NodeId,
        image: String,
        network_stack: NetworkStack,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hardware {
    Router,
    Switch,
    AccessPoint,
    Server,
    Computer,
    Laptop,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareModel {
    pub manufacturer: String,
    pub name: String,
}

/// Whose interfaces, addresses and ports a container uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkStack {
    Own,
    /// Those of its host (Docker's `network_mode: host`) or of another
    /// container on the same host (`network_mode: service:...`).
    SharedWith(NodeId),
}

/// Makes a node pass traffic between its networks. The node can be a physical
/// router, a virtual machine running a firewall system, or a Docker host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Router {
    pub node: NodeId,
    /// The interface that faces the internet.
    pub internet: Option<InterfaceId>,
    /// One interface for each LAN or VLAN that uses this router as its gateway.
    pub gateway_for: Vec<InterfaceId>,
}

/// Joins devices on the same network. An access point is one too: each Wi-Fi
/// name it offers is a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub node: NodeId,
    pub ports: Vec<SwitchPort>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPort {
    pub interface: InterfaceId,
    pub carries: Carries,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carries {
    /// A port of an unmanaged switch, or one without VLAN settings.
    Everything,
    Only {
        untagged: Option<NetworkId>,
        tagged: Vec<NetworkId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub id: InterfaceId,
    pub node: NodeId,
    pub name: String,
    /// For a VLAN interface, the physical port that it uses.
    pub on_port: Option<InterfaceId>,
    pub network: Option<NetworkId>,
    pub address: Option<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub id: NetworkId,
    pub name: String,
    pub range: Option<IpNet>,
    pub vlan: Option<u16>,
}

/// A cable, or a device joined to a Wi-Fi network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub a: InterfaceId,
    pub b: InterfaceId,
}

/// A program that others can connect to, such as a web server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub id: ServiceId,
    pub node: NodeId,
    pub name: String,
    pub listens_on: Vec<Listener>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    /// Nothing means that the service listens on all interfaces.
    pub interface: Option<InterfaceId>,
    pub protocol: Protocol,
    pub port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Udp,
}
