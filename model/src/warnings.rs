// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

use crate::{Lab, Place, Problem};

/// Finds mistakes that can exist in a real lab, but keep it from working well.
///
/// They never stop a lab from being saved: the user has to be able to record
/// them, see them and fix them. [`validate`](crate::validate) finds the
/// problems that do.
#[must_use]
pub fn warnings(lab: &Lab) -> Vec<Problem> {
    let ranges: HashMap<_, _> = lab.networks.iter().map(|n| (n.id, n.range)).collect();

    // The same address on two separate networks is normal. Docker uses
    // 172.17.0.2 on every host, for example.
    let mut uses = HashMap::new();
    for interface in &lab.interfaces {
        if let (Some(network), Some(address)) = (interface.network, interface.address) {
            *uses.entry((network, address)).or_insert(0) += 1;
        }
    }

    let mut found = Vec::new();
    for interface in &lab.interfaces {
        let (Some(network), Some(address)) = (interface.network, interface.address) else {
            continue;
        };
        let mut warn = |message| {
            let place = Place::Interface(interface.id);
            found.push(Problem { place, message });
        };
        if uses
            .get(&(network, address))
            .is_some_and(|count| *count > 1)
        {
            warn("another interface on the same network has the same address");
        }
        if let Some(Some(range)) = ranges.get(&network)
            && !range.contains(&address)
        {
            warn("its address is outside the range of its network");
        }
    }
    found
}
