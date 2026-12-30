//! Address comparisons use canonical URL hostnames. Only the literal
//! localhost name takes the pinned address of the document.
use std::net::IpAddr;

fn address<'a>(hostname: &'a str, pin: Option<&'a str>) -> &'a str {
    if hostname == "localhost" {
        return pin.unwrap_or(hostname);
    }
    let host = hostname.strip_prefix('[').unwrap_or(hostname);
    host.strip_suffix(']').unwrap_or(host)
}

pub fn same_address(one: &str, other: &str, pin: Option<&str>) -> bool {
    address(one, pin) == address(other, pin)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lookup {
    pub address: IpAddr,
    pub family: u8,
    pub all: bool,
}

/// None leaves resolution with the host. The caller owns callback dispatch.
pub fn lookup(host: &str, pin: Option<IpAddr>, all: bool) -> Option<Lookup> {
    if host != "localhost" {
        return None;
    }
    let address = pin?;
    Some(Lookup {
        address,
        family: if address.is_ipv6() { 6 } else { 4 },
        all,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localhost_tracks_only_the_selected_address() {
        for (pin, other, family) in [("::1", "127.0.0.1", 6), ("127.0.0.1", "[::1]", 4)] {
            let ip = pin.parse().expect("loopback");
            assert!(same_address("localhost", pin, Some(pin)));
            assert!(!same_address("localhost", other, Some(pin)));
            for all in [false, true] {
                assert_eq!(
                    lookup("localhost", Some(ip), all),
                    Some(Lookup {
                        address: ip,
                        family,
                        all
                    })
                );
                assert_eq!(lookup(other, Some(ip), all), None);
            }
        }
        assert!(same_address("[::1]", "::1", None));
        assert!(!same_address("localhost", "::1", None));
        assert_eq!(lookup("localhost", None, true), None);
    }
}
