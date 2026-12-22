//! Owns deciding whether a page request is answered, proxied, continued or blocked.

use serde_json::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ApiMode {
    Mock,
    Hybrid,
    Live,
}

impl ApiMode {
    pub(super) fn from_spec(spec: &Value) -> Self {
        match spec["apiMode"].as_str().unwrap_or("mock") {
            "live" => Self::Live,
            "hybrid" => Self::Hybrid,
            _ => Self::Mock,
        }
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Mock => "mock",
            Self::Hybrid => "hybrid",
            Self::Live => "live",
        }
    }
}

pub(super) fn is_api_resource_type(resource_type: Option<&str>) -> bool {
    matches!(resource_type, Some("Fetch" | "XHR"))
}

pub(super) fn is_static_asset_path(path: &str) -> bool {
    let path_only = path.split(['?', '#']).next().unwrap_or(path);
    let last_segment = path_only.rsplit('/').next().unwrap_or("");
    let Some((_, ext)) = last_segment.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "html"
            | "htm"
            | "css"
            | "js"
            | "mjs"
            | "cjs"
            | "map"
            | "wasm"
            | "ico"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "bmp"
            | "svg"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "eot"
            | "mp4"
            | "webm"
            | "ogv"
            | "mov"
            | "mp3"
            | "wav"
            | "ogg"
            | "m4a"
            | "flac"
            | "vtt"
            | "webmanifest"
    )
}

pub(super) struct PausedRequest<'a> {
    pub(super) url: &'a str,
    pub(super) http_method: &'a str,
    pub(super) resource_type: Option<&'a str>,
    pub(super) allowed_origin: &'a str,
    pub(super) api_mode: ApiMode,
    pub(super) api_base_url: Option<&'a str>,
    pub(super) api_proxy_prefixes: &'a [String],
    pub(super) allow_mutations: bool,
    pub(super) in_html_snapshot: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum PausedRequestAction {
    Proxy {
        target_url: String,
        live_api_label: Option<String>,
        record_evidence: bool,
    },
    Continue {
        attach_api_headers: bool,
        live_api_label: Option<String>,
        record_evidence: bool,
    },
    BlockMutation {
        label: String,
    },
    BlockCrossOrigin,
}

impl PausedRequest<'_> {
    fn same_origin_path(&self) -> Option<&str> {
        self.url
            .strip_prefix(self.allowed_origin)
            .filter(|rest| rest.starts_with('/'))
    }

    /// The path below the live API's base URL.
    fn live_api_path(&self) -> Option<&str> {
        if self.api_mode == ApiMode::Mock {
            return None;
        }
        self.url
            .strip_prefix(self.api_base_url?)
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    fn matches_proxy_prefix(&self) -> bool {
        self.same_origin_path().is_some_and(|path| {
            self.api_proxy_prefixes
                .iter()
                .any(|prefix| path.starts_with(prefix.as_str()))
        })
    }

    /// The live API URL behind a same-origin path that the app's own server would proxy.
    fn proxy_target(&self) -> Option<String> {
        if self.api_mode == ApiMode::Mock || !self.matches_proxy_prefix() {
            return None;
        }
        Some(format!(
            "{}{}",
            self.api_base_url?,
            self.same_origin_path()?
        ))
    }

    fn api_shares_origin(&self) -> bool {
        self.api_base_url == Some(self.allowed_origin)
    }

    /// Names the request if a script of the page sent it to the live API.
    fn live_api_label(&self) -> Option<String> {
        let sent_by_script =
            |path: &str| is_api_resource_type(self.resource_type) && !is_static_asset_path(path);
        let live_path = self.live_api_path();
        let path = match self.same_origin_path() {
            Some(path) => {
                let proxied = self.matches_proxy_prefix();
                let is_api = self.api_proxy_prefixes.is_empty() || proxied;
                let is_live = match self.api_mode {
                    ApiMode::Mock => false,
                    ApiMode::Live => true,
                    ApiMode::Hybrid => proxied || live_path.is_some(),
                };
                (is_api && is_live).then_some(path)?
            }
            None => live_path?,
        };
        sent_by_script(path).then(|| if path.is_empty() { "/" } else { path }.to_owned())
    }

    /// An HTML snapshot reads the page's own resources again; that is no evidence of the screen.
    fn action_in_html_snapshot(&self) -> PausedRequestAction {
        if let Some(target_url) = self.proxy_target()
            && !self.api_shares_origin()
        {
            return PausedRequestAction::Proxy {
                target_url,
                live_api_label: None,
                record_evidence: false,
            };
        }
        if self.same_origin_path().is_some() || self.live_api_path().is_some() {
            return PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: false,
            };
        }
        PausedRequestAction::BlockCrossOrigin
    }
}

pub(super) fn classify_paused_request(request: &PausedRequest<'_>) -> PausedRequestAction {
    if request.in_html_snapshot {
        return request.action_in_html_snapshot();
    }
    let live_api_label = request.live_api_label();
    let is_safe_method = matches!(request.http_method, "GET" | "HEAD" | "OPTIONS");
    if let Some(label) = &live_api_label
        && !request.allow_mutations
        && !is_safe_method
    {
        return PausedRequestAction::BlockMutation {
            label: label.clone(),
        };
    }
    if let Some(target_url) = request.proxy_target()
        && (!request.api_shares_origin() || live_api_label.is_some())
    {
        return PausedRequestAction::Proxy {
            target_url,
            live_api_label,
            record_evidence: true,
        };
    }
    let to_live_api = request.live_api_path().is_some();
    if to_live_api || request.same_origin_path().is_some() {
        return PausedRequestAction::Continue {
            attach_api_headers: to_live_api && live_api_label.is_some(),
            live_api_label,
            record_evidence: true,
        };
    }
    PausedRequestAction::BlockCrossOrigin
}

#[cfg(test)]
mod tests {
    use crate::chromium::request_policy::{
        ApiMode, PausedRequest, PausedRequestAction, classify_paused_request, is_static_asset_path,
    };

    #[test]
    fn same_origin_api_base_does_not_label_documents_or_static_assets_as_live_api() {
        let origin = "http://127.0.0.1:4321";
        let no_prefixes: Vec<String> = Vec::new();
        for (path, resource_type) in [
            ("/", Some("Document")),
            ("/dashboard", Some("Document")),
            ("/_next/static/chunks/app.js", Some("Script")),
            ("/_next/static/chunks/app.js?dpl=1", Some("Fetch")),
            ("/_next/static/css/app.css", Some("Stylesheet")),
            ("/fonts/inter.woff2", Some("Font")),
            ("/fonts/Inter.WOFF2?v=2", Some("Fetch")),
            ("/images/hero.png", Some("Image")),
            ("/images/hero.png?w=640", Some("Fetch")),
            ("/media/clip.mp4", Some("Media")),
            ("/favicon.ico", Some("Other")),
            ("/favicon.ico", Some("Image")),
            ("/favicon.ico", Some("Fetch")),
            ("/site.webmanifest", Some("Manifest")),
        ] {
            let url = format!("{origin}{path}");
            let action = classify_paused_request(&PausedRequest {
                url: &url,
                http_method: "GET",
                resource_type,
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &no_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            });
            assert_eq!(
                action,
                PausedRequestAction::Continue {
                    attach_api_headers: false,
                    live_api_label: None,
                    record_evidence: true,
                },
                "expected non-API classification for {path} ({resource_type:?})"
            );
        }

        for (path, resource_type) in [
            ("/api/ping", Some("Fetch")),
            ("/api/status", Some("XHR")),
            ("/api/users?format=png", Some("Fetch")),
            ("/api/config.json", Some("Fetch")),
            ("/api/v1.0/users", Some("Fetch")),
            ("/trpc/user.getProfile", Some("Fetch")),
            ("/graphql", Some("Fetch")),
        ] {
            let url = format!("{origin}{path}");
            let action = classify_paused_request(&PausedRequest {
                url: &url,
                http_method: "GET",
                resource_type,
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &no_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            });
            assert_eq!(
                action,
                PausedRequestAction::Continue {
                    attach_api_headers: true,
                    live_api_label: Some(path.to_owned()),
                    record_evidence: true,
                },
                "expected live-api classification for {path} ({resource_type:?})"
            );
        }

        let blocked = classify_paused_request(&PausedRequest {
            url: &format!("{origin}/api/mutate"),
            http_method: "POST",
            resource_type: Some("Fetch"),
            allowed_origin: origin,
            api_mode: ApiMode::Live,
            api_base_url: Some(origin),
            api_proxy_prefixes: &no_prefixes,
            allow_mutations: false,
            in_html_snapshot: false,
        });
        assert_eq!(
            blocked,
            PausedRequestAction::BlockMutation {
                label: "/api/mutate".to_owned(),
            }
        );

        let allowed = classify_paused_request(&PausedRequest {
            url: &format!("{origin}/api/mutate"),
            http_method: "POST",
            resource_type: Some("Fetch"),
            allowed_origin: origin,
            api_mode: ApiMode::Live,
            api_base_url: Some(origin),
            api_proxy_prefixes: &no_prefixes,
            allow_mutations: true,
            in_html_snapshot: false,
        });
        assert_eq!(
            allowed,
            PausedRequestAction::Continue {
                attach_api_headers: true,
                live_api_label: Some("/api/mutate".to_owned()),
                record_evidence: true,
            }
        );
    }

    #[test]
    fn proxy_prefixes_and_broad_root_prefix_preserve_non_api_classification() {
        let origin = "http://127.0.0.1:4321";
        let api_prefixes = vec!["/api/".to_owned()];

        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/api/ping"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Proxy {
                target_url: format!("{origin}/api/ping"),
                live_api_label: Some("/api/ping".to_owned()),
                record_evidence: true,
            }
        );

        // With an explicit prefix configured, non-prefixed same-origin fetches (e.g. route
        // prefetches) are not labeled as live-api.
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/dashboard?_rsc=abc"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: true,
            }
        );

        // Even with an overly broad "/" prefix on same-origin apiBaseUrl, documents and chunks
        // stay non-API and are not proxied back to the same origin.
        let root_prefix = vec!["/".to_owned()];
        for (path, resource_type) in [
            ("/", Some("Document")),
            ("/_next/static/chunks/app.js", Some("Script")),
            ("/favicon.ico", Some("Other")),
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    url: &format!("{origin}{path}"),
                    http_method: "GET",
                    resource_type,
                    allowed_origin: origin,
                    api_mode: ApiMode::Live,
                    api_base_url: Some(origin),
                    api_proxy_prefixes: &root_prefix,
                    allow_mutations: false,
                    in_html_snapshot: false,
                }),
                PausedRequestAction::Continue {
                    attach_api_headers: false,
                    live_api_label: None,
                    record_evidence: true,
                }
            );
        }
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/api/ping"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &root_prefix,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Proxy {
                target_url: format!("{origin}/api/ping"),
                live_api_label: Some("/api/ping".to_owned()),
                record_evidence: true,
            }
        );
    }

    #[test]
    fn html_snapshot_fetches_and_cross_origin_non_api_requests_never_record_live_api() {
        let origin = "http://127.0.0.1:4321";
        let remote_api = "http://127.0.0.1:5000";
        let api_prefixes = vec!["/api/".to_owned()];
        let no_prefixes: Vec<String> = Vec::new();

        // Snapshot asset inlining fetches (even extensionless URLs) are never recorded as evidence.
        for path in [
            "/fonts/inter.woff2",
            "/_next/image?url=%2Fhero.png&w=640",
            "/avatar/123",
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    url: &format!("{origin}{path}"),
                    http_method: "GET",
                    resource_type: Some("Fetch"),
                    allowed_origin: origin,
                    api_mode: ApiMode::Live,
                    api_base_url: None,
                    api_proxy_prefixes: &no_prefixes,
                    allow_mutations: false,
                    in_html_snapshot: true,
                }),
                PausedRequestAction::Continue {
                    attach_api_headers: false,
                    live_api_label: None,
                    record_evidence: false,
                }
            );
        }

        // Cross-origin proxied image still proxies during snapshot or page load, without live-api.
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/api/avatar.png"),
                http_method: "GET",
                resource_type: Some("Image"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(remote_api),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Proxy {
                target_url: format!("{remote_api}/api/avatar.png"),
                live_api_label: None,
                record_evidence: true,
            }
        );
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/api/avatar"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(remote_api),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: true,
            }),
            PausedRequestAction::Proxy {
                target_url: format!("{remote_api}/api/avatar"),
                live_api_label: None,
                record_evidence: false,
            }
        );

        // Cross-origin API fetch is live-api, while CORS preflight and static images are not.
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{remote_api}/items"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Hybrid,
                api_base_url: Some(remote_api),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Continue {
                attach_api_headers: true,
                live_api_label: Some("/items".to_owned()),
                record_evidence: true,
            }
        );
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{remote_api}/items"),
                http_method: "OPTIONS",
                resource_type: Some("Preflight"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(remote_api),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: true,
            }
        );
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{remote_api}/logo.png"),
                http_method: "GET",
                resource_type: Some("Image"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(remote_api),
                api_proxy_prefixes: &api_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: true,
            }
        );

        // Mock mode never emits live-api provenance, and unknown origins stay blocked.
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: &format!("{origin}/api/ping"),
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Mock,
                api_base_url: Some(origin),
                api_proxy_prefixes: &no_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: true,
            }
        );
        assert_eq!(
            classify_paused_request(&PausedRequest {
                url: "https://third-party.example/api/ping",
                http_method: "GET",
                resource_type: Some("Fetch"),
                allowed_origin: origin,
                api_mode: ApiMode::Live,
                api_base_url: Some(origin),
                api_proxy_prefixes: &no_prefixes,
                allow_mutations: false,
                in_html_snapshot: false,
            }),
            PausedRequestAction::BlockCrossOrigin
        );
        assert!(is_static_asset_path("/_next/static/chunks/app.js"));
        assert!(!is_static_asset_path("/api/config.json"));
    }
}
