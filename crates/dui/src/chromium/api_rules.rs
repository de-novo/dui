//! Owns how a capture answers API requests: the mode, the live API and the mocked responses.

use super::{
    Result,
    request_policy::{ApiMode, PausedRequest},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dui_core::model::ResponseBodyDigest;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A response body as DevTools takes it, with the digest that proves which body it was.
#[derive(Clone)]
pub(super) struct MockBody {
    pub(super) mime: &'static str,
    pub(super) base64: String,
    pub(super) digest: ResponseBodyDigest,
}

impl MockBody {
    fn new(mime: &'static str, bytes: &[u8]) -> Self {
        Self {
            mime,
            base64: STANDARD.encode(bytes),
            digest: ResponseBodyDigest::from_bytes(bytes),
        }
    }
}

pub(super) struct ApiRules {
    /// The origin of the captured app. Everything outside it and the live API is blocked.
    pub(super) allowed_origin: String,
    pub(super) mode: ApiMode,
    pub(super) base_url: Option<String>,
    proxy_prefixes: Vec<String>,
    pub(super) headers: Vec<(String, String)>,
    allow_mutations: bool,
    /// Answers any method, by URL.
    mocks: BTreeMap<String, MockBody>,
    /// Answers `GET` from scripts, by URL.
    generated_get: BTreeMap<String, MockBody>,
}

impl ApiRules {
    pub(super) fn new(allowed_origin: String, mode: ApiMode, allow_mutations: bool) -> Self {
        Self {
            allowed_origin,
            mode,
            base_url: None,
            proxy_prefixes: Vec::new(),
            headers: Vec::new(),
            allow_mutations,
            mocks: BTreeMap::new(),
            generated_get: BTreeMap::new(),
        }
    }

    pub(super) fn from_spec(allowed_origin: String, spec: &Value) -> Result<Self> {
        let fields = |key: &str| spec[key].as_object().into_iter().flat_map(Map::iter);
        let url = |path: &String| format!("{allowed_origin}{path}");
        let mut generated_get = BTreeMap::new();
        for (path, body) in fields("generatedGetResponses") {
            generated_get.insert(url(path), json_body(body)?);
        }
        for (path, body) in fields("generatedCsvResponses") {
            let text = body.as_str().ok_or("invalid CSV mock")?;
            generated_get.insert(url(path), MockBody::new("text/csv", text.as_bytes()));
        }
        let mocks = fields("mockResponses")
            .map(|(path, body)| Ok((url(path), json_body(body)?)))
            .collect::<Result<_>>()?;
        let proxy_prefixes = spec["apiProxyPrefix"]
            .as_str()
            .into_iter()
            .chain(
                spec["apiProxyPrefixes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            )
            .filter(|prefix| prefix.starts_with('/'))
            .map(str::to_owned)
            .collect();
        let headers = fields("apiHeaderEnv")
            .filter_map(|(name, variable)| {
                let secret = std::env::var(variable.as_str()?).ok()?;
                (!secret.is_empty()).then(|| (name.clone(), secret))
            })
            .collect();
        Ok(Self {
            mode: ApiMode::from_spec(spec),
            base_url: api_base_url(spec),
            proxy_prefixes,
            headers,
            allow_mutations: spec["allowMutations"].as_bool().unwrap_or(false),
            mocks,
            generated_get,
            allowed_origin,
        })
    }

    /// Whether a mocked response exists for exactly this URL.
    #[cfg(test)]
    pub(super) fn mock_stylesheet(&mut self, url: &str, body: &[u8]) {
        self.mocks
            .insert(url.to_owned(), MockBody::new("text/css", body));
    }

    pub(super) fn mocks_url(&self, url: &str) -> bool {
        self.generated_get.contains_key(url) || self.mocks.contains_key(url)
    }

    pub(super) fn generated_get(&self, url: &str) -> Option<&MockBody> {
        with_or_without_query(&self.generated_get, url)
    }

    pub(super) fn mock(&self, url: &str) -> Option<&MockBody> {
        with_or_without_query(&self.mocks, url)
    }

    pub(super) fn paused_request<'a>(
        &'a self,
        url: &'a str,
        http_method: &'a str,
        resource_type: Option<&'a str>,
        in_html_snapshot: bool,
    ) -> PausedRequest<'a> {
        PausedRequest {
            url,
            http_method,
            resource_type,
            allowed_origin: &self.allowed_origin,
            api_mode: self.mode,
            api_base_url: self.base_url.as_deref(),
            api_proxy_prefixes: &self.proxy_prefixes,
            allow_mutations: self.allow_mutations,
            in_html_snapshot,
        }
    }

    /// The page's own request headers, with the configured API headers in their place.
    pub(super) fn upstream_headers(&self, request: &Value) -> Vec<(String, String)> {
        request["headers"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .filter(|(name, _)| {
                !self
                    .headers
                    .iter()
                    .any(|(configured, _)| configured.eq_ignore_ascii_case(name))
            })
            .chain(self.headers.iter().cloned())
            .collect()
    }
}

fn json_body(value: &Value) -> Result<MockBody> {
    Ok(MockBody::new(
        "application/json",
        &serde_json::to_vec(value)?,
    ))
}

fn api_base_url(spec: &Value) -> Option<String> {
    let raw = spec["apiBaseUrl"].as_str()?;
    let url = match raw.strip_prefix("env:") {
        Some(variable) => std::env::var(variable).ok()?,
        None => raw.to_owned(),
    };
    let url = url.trim_end_matches('/');
    (!url.is_empty()).then(|| url.to_owned())
}

fn with_or_without_query<'a>(
    bodies: &'a BTreeMap<String, MockBody>,
    url: &str,
) -> Option<&'a MockBody> {
    bodies
        .get(url)
        .or_else(|| bodies.get(url.split('?').next().unwrap_or(url)))
}
