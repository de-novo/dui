//! Which hosts a resource may come from.

/// Whether an address is publicly routable. Private, loopback, link-local, documentation,
/// benchmarking, multicast and reserved ranges are not.
pub fn public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => {
            let o = ip.octets();
            !(o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 192 && o[1] == 0)
                || (o[0] == 198 && (o[1] == 51 || o[1] == 18 || o[1] == 19))
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || o[0] >= 224)
        }
        std::net::IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return public_ip(std::net::IpAddr::V4(mapped));
            }
            let s = ip.segments();
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x2001 && s[1] == 0x0db8))
        }
    }
}

/// Refuses a URL that carries credentials or names a private or local host.
pub fn check_url_policy(url: &url::Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https resources are fetched".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("resource URLs must not carry credentials".into());
    }
    match url.host() {
        None => Err("resource URL has no host".into()),
        Some(url::Host::Ipv4(ip)) if !public_ip(ip.into()) => {
            Err("private or reserved resource addresses are not fetched".into())
        }
        Some(url::Host::Ipv6(ip)) if !public_ip(ip.into()) => {
            Err("private or reserved resource addresses are not fetched".into())
        }
        Some(url::Host::Domain(host)) => {
            let host = host.trim_end_matches('.').to_ascii_lowercase();
            if host == "localhost"
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || host.ends_with(".internal")
                || !host.contains('.')
            {
                return Err("local resource hosts are not fetched".into());
            }
            Ok(())
        }
        Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)) => Ok(()),
    }
}
