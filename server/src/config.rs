// SPDX-License-Identifier: GPL-3.0-only

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// Only this machine can connect unless the user chooses otherwise.
const DEFAULT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

pub fn listen_address(setting: Option<&str>) -> Result<SocketAddr, String> {
    let Some(text) = setting else {
        return Ok(DEFAULT);
    };
    text.parse().map_err(|_| {
        format!(
            "SCOPULUS_LISTEN is \"{text}\", but must be an address and a port, such as {DEFAULT}"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_local_only_by_default() {
        assert_eq!(listen_address(None), Ok(DEFAULT));
        assert!(DEFAULT.ip().is_loopback());
    }

    #[test]
    fn uses_the_given_address() {
        let expected = SocketAddr::from(([0, 0, 0, 0], 9000));
        assert_eq!(listen_address(Some("0.0.0.0:9000")), Ok(expected));
    }

    #[test]
    fn refuses_an_invalid_address() {
        assert!(listen_address(Some("everywhere")).is_err());
        assert!(listen_address(Some("")).is_err());
    }
}
