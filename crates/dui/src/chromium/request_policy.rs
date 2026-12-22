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

pub(super) fn classify_paused_request(req: &PausedRequest<'_>) -> PausedRequestAction {
    let same_origin_rel = req
        .url
        .strip_prefix(req.allowed_origin)
        .filter(|rest| rest.starts_with('/'));
    let is_same_origin = same_origin_rel.is_some();
    let is_api_resource = is_api_resource_type(req.resource_type);

    let matches_proxy_prefix = same_origin_rel.is_some_and(|rel| {
        req.api_proxy_prefixes
            .iter()
            .any(|prefix| rel.starts_with(prefix.as_str()))
    });
    let api_base_rel = if req.api_mode != ApiMode::Mock {
        req.api_base_url.and_then(|base| {
            req.url
                .strip_prefix(base)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    } else {
        None
    };
    let is_live_api_origin = api_base_rel.is_some();
    let api_base_is_same_origin = req.api_base_url == Some(req.allowed_origin);

    let proxied_target = if req.api_mode != ApiMode::Mock
        && matches_proxy_prefix
        && let (Some(base), Some(rel)) = (req.api_base_url, same_origin_rel)
    {
        Some((format!("{base}{rel}"), rel.to_owned()))
    } else {
        None
    };

    if req.in_html_snapshot {
        if let Some((target_url, _)) = proxied_target
            && !api_base_is_same_origin
        {
            return PausedRequestAction::Proxy {
                target_url,
                live_api_label: None,
                record_evidence: false,
            };
        }
        if is_same_origin || is_live_api_origin {
            return PausedRequestAction::Continue {
                attach_api_headers: false,
                live_api_label: None,
                record_evidence: false,
            };
        }
        return PausedRequestAction::BlockCrossOrigin;
    }

    let label_for_same_origin = same_origin_rel.map(str::to_owned);
    let label_for_api_origin = api_base_rel.map(|rel| {
        if rel.is_empty() {
            "/".to_owned()
        } else {
            rel.to_owned()
        }
    });

    let is_same_origin_api_traffic = is_same_origin
        && is_api_resource
        && same_origin_rel.is_some_and(|rel| !is_static_asset_path(rel))
        && (req.api_proxy_prefixes.is_empty() || matches_proxy_prefix);

    let is_cross_origin_api_traffic = !is_same_origin
        && is_live_api_origin
        && is_api_resource
        && api_base_rel.is_some_and(|rel| !is_static_asset_path(rel));

    let is_live_api_traffic = match req.api_mode {
        ApiMode::Mock => false,
        ApiMode::Live => is_same_origin_api_traffic || is_cross_origin_api_traffic,
        ApiMode::Hybrid => {
            (is_same_origin_api_traffic && (matches_proxy_prefix || is_live_api_origin))
                || is_cross_origin_api_traffic
        }
    };

    let live_api_label = if is_live_api_traffic {
        label_for_same_origin.or(label_for_api_origin)
    } else {
        None
    };

    let is_safe_method = matches!(req.http_method, "GET" | "HEAD" | "OPTIONS");
    if let Some(ref label) = live_api_label
        && !req.allow_mutations
        && !is_safe_method
    {
        return PausedRequestAction::BlockMutation {
            label: label.clone(),
        };
    }

    if let Some((target_url, _)) = proxied_target
        && (!api_base_is_same_origin || live_api_label.is_some())
    {
        return PausedRequestAction::Proxy {
            target_url,
            live_api_label,
            record_evidence: true,
        };
    }

    if is_live_api_origin {
        return PausedRequestAction::Continue {
            attach_api_headers: live_api_label.is_some(),
            live_api_label,
            record_evidence: true,
        };
    }

    if is_same_origin {
        return PausedRequestAction::Continue {
            attach_api_headers: false,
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
