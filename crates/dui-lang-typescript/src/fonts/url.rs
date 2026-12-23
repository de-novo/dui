//! A small RFC 3986 resolver and the check for public HTTPS addresses.

use dui_built_css::remote;

fn public_ip(ip: std::net::IpAddr) -> bool {
    remote::public_ip(ip)
}

/// Small RFC 3986 resolver for the HTTPS font URLs accepted by intake. It deliberately rejects
/// non-ASCII authorities rather than invoking a large IDNA dependency; such URLs remain evidence.
#[derive(Clone, Debug)]
pub(super) struct Url {
    pub(super) text: String,
}

impl Url {
    pub(super) fn parse(raw: &str) -> Result<Self, String> {
        let text = raw.split('#').next().unwrap_or(raw).to_owned();
        let Some(scheme_end) = text.find("://") else {
            return Err("font URL must be absolute or resolvable against a stylesheet URL".into());
        };
        let scheme = &text[..scheme_end];
        if scheme.is_empty()
            || !scheme.bytes().enumerate().all(|(i, b)| {
                b.is_ascii_alphabetic()
                    || (i > 0 && (b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.')))
            })
        {
            return Err("font URL has an invalid scheme".into());
        }
        let authority_start = scheme_end + 3;
        let authority_end = text[authority_start..]
            .find(['/', '?'])
            .map(|i| authority_start + i)
            .unwrap_or(text.len());
        let authority = &text[authority_start..authority_end];
        if authority.is_empty() {
            return Err("font URL has no authority".into());
        }
        let hostport = authority.rsplit('@').next().unwrap_or(authority);
        if hostport.is_empty() || !hostport.is_ascii() {
            return Err("non-ASCII font hosts are not materialized".into());
        }
        let host = if let Some(rest) = hostport.strip_prefix('[') {
            let Some(end) = rest.find(']') else {
                return Err("font URL has an invalid IPv6 authority".into());
            };
            &rest[..end]
        } else {
            hostport.split(':').next().unwrap_or("")
        };
        if host.is_empty() {
            return Err("font URL has no host".into());
        }
        if let Some(port) = port_text(hostport)
            && (port.is_empty()
                || !port.bytes().all(|b| b.is_ascii_digit())
                || port.parse::<u16>().is_err())
        {
            return Err("font URL has an invalid port".into());
        }
        Ok(Self { text })
    }

    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    pub(super) fn scheme(&self) -> &str {
        &self.text[..self.text.find("://").unwrap_or(0)]
    }

    fn authority(&self) -> &str {
        let start = self.text.find("://").map(|i| i + 3).unwrap_or(0);
        let end = self.text[start..]
            .find(['/', '?'])
            .map(|i| start + i)
            .unwrap_or(self.text.len());
        &self.text[start..end]
    }

    fn userinfo(&self) -> Option<&str> {
        let authority = self.authority();
        authority.rsplit_once('@').map(|(userinfo, _)| userinfo)
    }

    fn username(&self) -> &str {
        self.userinfo()
            .map(|u| u.split(':').next().unwrap_or(""))
            .unwrap_or("")
    }

    fn password(&self) -> Option<&str> {
        self.userinfo()
            .and_then(|u| u.split_once(':'))
            .map(|(_, password)| password)
    }

    fn host_str(&self) -> Option<&str> {
        let hostport = self.authority().rsplit('@').next()?;
        if let Some(rest) = hostport.strip_prefix('[') {
            return rest.find(']').map(|end| &rest[..end]);
        }
        Some(hostport.split(':').next().unwrap_or(""))
    }

    pub(super) fn origin(&self) -> String {
        let start = self.text.find("://").map(|i| i + 3).unwrap_or(0);
        let end = self.text[start..]
            .find(['/', '?'])
            .map(|i| start + i)
            .unwrap_or(self.text.len());
        self.text[..end].to_owned()
    }

    fn path_query(&self) -> &str {
        let start = self.text.find("://").map(|i| i + 3).unwrap_or(0);
        let Some(offset) = self.text[start..].find(['/', '?']) else {
            return "/";
        };
        &self.text[start + offset..]
    }

    pub(super) fn path(&self) -> &str {
        self.path_query().split('?').next().unwrap_or("/")
    }

    pub(super) fn join(&self, reference: &str) -> Result<Self, String> {
        let reference = reference.split('#').next().unwrap_or(reference);
        if reference
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic())
            && reference[..reference.len().min(32)]
                .find(':')
                .is_some_and(|colon| {
                    reference[..colon]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
                })
        {
            return Self::parse(reference);
        }
        if let Some(rest) = reference.strip_prefix("//") {
            return Self::parse(&format!("{}://{rest}", self.scheme()));
        }
        if reference.starts_with('/') {
            return Self::parse(&format!(
                "{}{}",
                self.origin(),
                normalize_path_query(reference)
            ));
        }
        if reference.starts_with('?') {
            let path = self.path_query().split('?').next().unwrap_or("/");
            return Self::parse(&format!("{}{}{}", self.origin(), path, reference));
        }
        let path = self.path_query().split('?').next().unwrap_or("/");
        let directory = path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        let merged = if reference.starts_with('?') {
            format!("{path}{reference}")
        } else {
            format!("{directory}/{reference}")
        };
        Self::parse(&format!(
            "{}{}",
            self.origin(),
            normalize_path_query(&merged)
        ))
    }
}

fn port_text(hostport: &str) -> Option<&str> {
    if hostport.starts_with('[') {
        let end = hostport.find(']')?;
        return hostport[end + 1..].strip_prefix(':');
    }
    hostport.split_once(':').map(|(_, port)| port)
}

fn normalize_path_query(input: &str) -> String {
    let (path, query) = input.split_once('?').map_or((input, ""), |(p, q)| (p, q));
    let trailing = path.ends_with('/');
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    let mut normalized = format!("/{}", segments.join("/"));
    if trailing && normalized != "/" {
        normalized.push('/');
    }
    if !query.is_empty() {
        normalized.push('?');
        normalized.push_str(query);
    }
    normalized
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

pub(super) fn public_https_url(raw: &str, base: Option<&Url>) -> Result<Url, String> {
    let url = if let Some(rest) = raw.strip_prefix("//") {
        let scheme = base.map(|u| u.scheme()).unwrap_or("https");
        Url::parse(&format!("{scheme}://{rest}")).map_err(|e| e.to_string())?
    } else if let Some(base) = base {
        base.join(raw).map_err(|e| e.to_string())?
    } else {
        Url::parse(raw).map_err(|e| e.to_string())?
    };
    if url.scheme() != "https" {
        return Err("only public HTTPS font resources are materialized".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("font URLs must not carry credentials".into());
    }
    let Some(host) = url.host_str() else {
        return Err("font URL has no host".into());
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err("local font hosts are not public".into());
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>()
        && !public_ip(ip)
    {
        return Err("private or reserved font IP addresses are not public".into());
    }
    Ok(url)
}
