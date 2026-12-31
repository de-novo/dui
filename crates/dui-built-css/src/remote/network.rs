//! Owns the one shape of request that is sent, and which hosts it may be sent to.

use super::{
    AskAs, DOCUMENT_ORIGIN, MAX_AT_ONCE, MAX_AT_ONCE_PER_HOST, RemoteResource, RequestMode,
    check_url_policy, public_ip, sha256_hex,
};
use std::{
    net::ToSocketAddrs,
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_REDIRECTS: usize = 3;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);

fn check_public_dns(url: &url::Url) -> Result<(), String> {
    let Some(url::Host::Domain(host)) = url.host() else {
        return Ok(());
    };
    let port = url.port_or_known_default().unwrap_or(443);
    let addresses: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|error| format!("host cannot be resolved: {error}"))?
        .collect();
    if addresses.is_empty() || addresses.iter().any(|address| !public_ip(address.ip())) {
        return Err("host does not resolve only to public addresses".into());
    }
    Ok(())
}

/// RFC 3339 UTC timestamp for a Unix time in seconds.
pub(super) fn rfc3339(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Civil date from days since 1970-01-01 (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// One GET request under the fixed agent shape with the name and the mode's header applied: a
/// CORS-mode request carries `Origin: <DOCUMENT_ORIGIN>` exactly like a browser's font
/// fetch, a `no-cors` request carries no `Origin` header exactly like a browser's
/// stylesheet or image fetch. Factored out so tests can inspect and observe the exact
/// request shape without weakening the fetch policy.
pub(super) fn get_request(
    agent: &ureq::Agent,
    url: &str,
    mode: RequestMode,
    name: AskAs,
) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let request = agent.get(url).header("User-Agent", name.user_agent());
    match mode {
        RequestMode::Cors => request.header("Origin", DOCUMENT_ORIGIN),
        RequestMode::NoCors => request,
    }
}

/// The one client of this process. Opening a connection takes longer than most answers, so the
/// connections to a host stay open for its next resource.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .https_only(false)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(REQUEST_TIMEOUT))
            .accept_encoding("")
            .proxy(None)
            .max_idle_connections(MAX_AT_ONCE)
            .max_idle_connections_per_host(MAX_AT_ONCE_PER_HOST)
            .build()
            .into()
    })
}

pub(super) fn fetch_network(
    url: &str,
    max_bytes: u64,
    mode: RequestMode,
    name: AskAs,
) -> Result<RemoteResource, String> {
    follow(url, max_bytes, mode, name, &|url| {
        check_url_policy(url)?;
        check_public_dns(url)
    })
}

/// Asks `url` and where it leads to. `allowed` decides about every address before it is asked, so
/// that a test can allow a server of its own.
pub(super) fn follow(
    url: &str,
    max_bytes: u64,
    mode: RequestMode,
    name: AskAs,
    allowed: &dyn Fn(&url::Url) -> Result<(), String>,
) -> Result<RemoteResource, String> {
    let mut current = url::Url::parse(url).map_err(|error| error.to_string())?;
    let agent = agent();
    for redirects in 0..=MAX_REDIRECTS {
        allowed(&current)?;
        let mut response = get_request(agent, current.as_str(), mode, name)
            .call()
            .map_err(|error| format!("request failed: {error}"))?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            if redirects == MAX_REDIRECTS {
                return Err("redirects exceed the bound".into());
            }
            let location =
                header(&response, "location").ok_or("redirect response has no location")?;
            current = current
                .join(&location)
                .map_err(|error| format!("redirect location is invalid: {error}"))?;
            current.set_fragment(None);
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        let content_type = header(&response, "content-type");
        let access_control_allow_origin = header(&response, "access-control-allow-origin");
        let bytes = response
            .body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_vec()
            .map_err(|error| format!("bounded download failed: {error}"))?;
        if bytes.len() as u64 > max_bytes {
            return Err("response exceeds its byte bound".into());
        }
        let fetched_at = rfc3339(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or_default(),
        );
        return Ok(RemoteResource {
            url: url.to_owned(),
            final_url: current.to_string(),
            status,
            content_type,
            access_control_allow_origin,
            request_origin: match mode {
                RequestMode::Cors => Some(DOCUMENT_ORIGIN.to_owned()),
                RequestMode::NoCors => None,
            },
            sha256: sha256_hex(&bytes),
            bytes,
            fetched_at,
            replayed: false,
        });
    }
    Err("redirects exceed the bound".into())
}
