// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::{
    Carries, Interface, InterfaceId, Lab, Link, Network, NetworkId, NetworkStack, Node, NodeId,
    Placement, Router, Service, ServiceId, Switch,
};

/// Something that makes a lab invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub place: Place,
    pub message: &'static str,
}

/// The entity to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Node(NodeId),
    Router(NodeId),
    Switch(NodeId),
    Interface(InterfaceId),
    Network(NetworkId),
    Link(InterfaceId, InterfaceId),
    Service(ServiceId),
}

/// Checks that a lab makes sense. An empty list means that it does.
///
/// A lab can be valid and still be set up wrongly, for example when two devices
/// have the same address. Such a lab is accepted, because real labs have these
/// mistakes too.
#[must_use]
pub fn validate(lab: &Lab) -> Vec<Problem> {
    let mut check = Check {
        nodes: lab.nodes.iter().map(|node| (node.id, node)).collect(),
        interfaces: lab.interfaces.iter().map(|i| (i.id, i)).collect(),
        networks: lab.networks.iter().map(|n| (n.id, n)).collect(),
        problems: Vec::new(),
    };
    check.nodes(&lab.nodes);
    check.interfaces(&lab.interfaces);
    check.networks(&lab.networks);
    check.routers(&lab.routers);
    check.switches(&lab.switches);
    check.links(&lab.links);
    check.services(&lab.services);
    check.problems
}

struct Check<'lab> {
    nodes: HashMap<NodeId, &'lab Node>,
    interfaces: HashMap<InterfaceId, &'lab Interface>,
    networks: HashMap<NetworkId, &'lab Network>,
    problems: Vec<Problem>,
}

impl Check<'_> {
    fn nodes(&mut self, nodes: &[Node]) {
        let mut ids = HashSet::new();
        for node in nodes {
            let place = Place::Node(node.id);
            self.unique(&mut ids, node.id, place);
            self.named(&node.name, place);

            let Some(host) = self.host(node.id) else {
                continue;
            };
            if !self.nodes.contains_key(&host) {
                self.report(place, "its host does not exist");
            }
            if self.leads_back(node.id, Self::host) {
                self.report(place, "it runs on itself");
            }
            if let Some(other) = self.shares_network_with(node.id) {
                if other != host && self.container_host(other) != Some(host) {
                    self.report(
                        place,
                        "it can share the network only with its host or a container on the same host",
                    );
                }
                if self.leads_back(node.id, Self::shares_network_with) {
                    self.report(place, "it shares the network with itself");
                }
            }
        }
    }

    fn interfaces(&mut self, interfaces: &[Interface]) {
        let mut ids = HashSet::new();
        for interface in interfaces {
            let place = Place::Interface(interface.id);
            self.unique(&mut ids, interface.id, place);
            self.named(&interface.name, place);
            self.node_exists(interface.node, place);
            if self.shares_network_with(interface.node).is_some() {
                self.report(place, "its container uses the network of another node");
            }
            if let Some(network) = interface.network {
                self.network_exists(network, place);
            }
            if let Some(port) = interface.on_port {
                self.belongs_to(port, interface.node, place);
                if self.is_on_port(port) {
                    self.report(place, "its port must be a physical one");
                }
            }
        }
    }

    fn networks(&mut self, networks: &[Network]) {
        let mut ids = HashSet::new();
        for network in networks {
            let place = Place::Network(network.id);
            self.unique(&mut ids, network.id, place);
            self.named(&network.name, place);
            if network.range.is_some_and(|range| range != range.trunc()) {
                self.report(place, "its range must start at the network address");
            }
            if network.vlan.is_some_and(|vlan| !(1..=4094).contains(&vlan)) {
                self.report(place, "its VLAN number must be between 1 and 4094");
            }
        }
    }

    fn routers(&mut self, routers: &[Router]) {
        let mut nodes = HashSet::new();
        for router in routers {
            let place = Place::Router(router.node);
            self.node_exists(router.node, place);
            if !nodes.insert(router.node) {
                self.report(place, "the node is already a router");
            }
            for interface in router.internet.iter().chain(&router.gateway_for) {
                self.belongs_to(*interface, router.node, place);
            }
            if router
                .internet
                .is_some_and(|i| router.gateway_for.contains(&i))
            {
                self.report(place, "the internet interface cannot be a gateway too");
            }
        }
    }

    fn switches(&mut self, switches: &[Switch]) {
        let mut nodes = HashSet::new();
        for switch in switches {
            let place = Place::Switch(switch.node);
            self.node_exists(switch.node, place);
            if !nodes.insert(switch.node) {
                self.report(place, "the node is already a switch");
            }
            let mut ports = HashSet::new();
            for port in &switch.ports {
                self.belongs_to(port.interface, switch.node, place);
                if !ports.insert(port.interface) {
                    self.report(place, "a port is listed twice");
                }
                if let Carries::Only { untagged, tagged } = &port.carries {
                    self.port_networks(*untagged, tagged, place);
                }
            }
        }
    }

    fn port_networks(&mut self, untagged: Option<NetworkId>, tagged: &[NetworkId], place: Place) {
        let mut seen = HashSet::new();
        for network in untagged.iter().chain(tagged) {
            self.network_exists(*network, place);
            if !seen.insert(*network) {
                self.report(place, "a port carries the same network twice");
            }
        }
        for network in tagged {
            if self.networks.get(network).is_some_and(|n| n.vlan.is_none()) {
                self.report(place, "a tagged network needs a VLAN number");
            }
        }
    }

    fn links(&mut self, links: &[Link]) {
        let mut seen = HashSet::new();
        for link in links {
            let place = Place::Link(link.a, link.b);
            for end in [link.a, link.b] {
                if !self.interfaces.contains_key(&end) {
                    self.report(place, "an interface does not exist");
                }
                if self.is_on_port(end) {
                    self.report(place, "it must end at the physical port, not at a VLAN");
                }
            }
            if link.a == link.b {
                self.report(place, "it connects an interface to itself");
            }
            if seen.contains(&(link.b, link.a)) || !seen.insert((link.a, link.b)) {
                self.report(place, "the same link is listed twice");
            }
        }
    }

    fn services(&mut self, services: &[Service]) {
        let mut ids = HashSet::new();
        for service in services {
            let place = Place::Service(service.id);
            self.unique(&mut ids, service.id, place);
            self.named(&service.name, place);
            self.node_exists(service.node, place);
            for listener in &service.listens_on {
                if listener.port == 0 {
                    self.report(place, "port 0 cannot be used");
                }
                if let Some(interface) = listener.interface {
                    self.belongs_to(interface, self.network_owner(service.node), place);
                }
            }
        }
    }

    fn report(&mut self, place: Place, message: &'static str) {
        self.problems.push(Problem { place, message });
    }

    fn unique<Id: Eq + Hash>(&mut self, seen: &mut HashSet<Id>, id: Id, place: Place) {
        if !seen.insert(id) {
            self.report(place, "its id is used twice");
        }
    }

    fn named(&mut self, name: &str, place: Place) {
        if name.trim().is_empty() {
            self.report(place, "it needs a name");
        }
    }

    fn node_exists(&mut self, node: NodeId, place: Place) {
        if !self.nodes.contains_key(&node) {
            self.report(place, "its node does not exist");
        }
    }

    fn network_exists(&mut self, network: NetworkId, place: Place) {
        if !self.networks.contains_key(&network) {
            self.report(place, "a network does not exist");
        }
    }

    fn belongs_to(&mut self, interface: InterfaceId, node: NodeId, place: Place) {
        match self.interfaces.get(&interface) {
            None => self.report(place, "an interface does not exist"),
            Some(found) if found.node != node => {
                self.report(place, "an interface belongs to another node");
            }
            Some(_) => {}
        }
    }

    fn is_on_port(&self, interface: InterfaceId) -> bool {
        self.interfaces
            .get(&interface)
            .is_some_and(|found| found.on_port.is_some())
    }

    fn host(&self, node: NodeId) -> Option<NodeId> {
        match self.nodes.get(&node)?.placement {
            Placement::Physical { .. } => None,
            Placement::VirtualMachine { host } | Placement::Container { host, .. } => Some(host),
        }
    }

    fn container_host(&self, node: NodeId) -> Option<NodeId> {
        match self.nodes.get(&node)?.placement {
            Placement::Container { host, .. } => Some(host),
            _ => None,
        }
    }

    fn shares_network_with(&self, node: NodeId) -> Option<NodeId> {
        match self.nodes.get(&node)?.placement {
            Placement::Container {
                network_stack: NetworkStack::SharedWith(other),
                ..
            } => Some(other),
            _ => None,
        }
    }

    /// The node whose interfaces this one uses, which is usually itself.
    fn network_owner(&self, node: NodeId) -> NodeId {
        self.follow(node, Self::shares_network_with)
            .last()
            .unwrap_or(node)
    }

    fn leads_back(&self, node: NodeId, next: fn(&Self, NodeId) -> Option<NodeId>) -> bool {
        self.follow(node, next).any(|reached| reached == node)
    }

    /// The nodes reached from this one. It stops even if they form a circle.
    fn follow(
        &self,
        node: NodeId,
        next: fn(&Self, NodeId) -> Option<NodeId>,
    ) -> impl Iterator<Item = NodeId> {
        std::iter::successors(next(self, node), move |reached| next(self, *reached))
            .take(self.nodes.len())
    }
}
