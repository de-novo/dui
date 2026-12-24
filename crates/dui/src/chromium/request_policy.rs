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

    const ORIGIN: &str = "http://127.0.0.1:4321";
    const REMOTE_API: &str = "http://127.0.0.1:5000";

    /// A script's `GET` in live mode, with the API at the app's own origin.
    fn fetch(url: &str) -> PausedRequest<'_> {
        PausedRequest {
            url,
            http_method: "GET",
            resource_type: Some("Fetch"),
            allowed_origin: ORIGIN,
            api_mode: ApiMode::Live,
            api_base_url: Some(ORIGIN),
            api_proxy_prefixes: &[],
            allow_mutations: false,
            in_html_snapshot: false,
        }
    }

    /// A request that goes on and is evidence; one of the live API carries its headers.
    fn goes_on(live_api_label: Option<&str>) -> PausedRequestAction {
        PausedRequestAction::Continue {
            attach_api_headers: live_api_label.is_some(),
            live_api_label: live_api_label.map(str::to_owned),
            record_evidence: true,
        }
    }

    #[test]
    fn same_origin_api_base_does_not_label_documents_or_static_assets_as_live_api() {
        for (path, resource_type) in [
            ("/", "Document"),
            ("/dashboard", "Document"),
            ("/_next/static/chunks/app.js", "Script"),
            ("/_next/static/chunks/app.js?dpl=1", "Fetch"),
            ("/_next/static/css/app.css", "Stylesheet"),
            ("/fonts/inter.woff2", "Font"),
            ("/fonts/Inter.WOFF2?v=2", "Fetch"),
            ("/images/hero.png", "Image"),
            ("/images/hero.png?w=640", "Fetch"),
            ("/media/clip.mp4", "Media"),
            ("/favicon.ico", "Other"),
            ("/favicon.ico", "Image"),
            ("/favicon.ico", "Fetch"),
            ("/site.webmanifest", "Manifest"),
        ] {
            let action = classify_paused_request(&PausedRequest {
                resource_type: Some(resource_type),
                ..fetch(&format!("{ORIGIN}{path}"))
            });
            assert_eq!(
                action,
                goes_on(None),
                "expected non-API classification for {path} ({resource_type})"
            );
        }
    }

    #[test]
    fn same_origin_api_base_labels_script_requests_as_live_api() {
        for (path, resource_type) in [
            ("/api/ping", "Fetch"),
            ("/api/status", "XHR"),
            ("/api/users?format=png", "Fetch"),
            ("/api/config.json", "Fetch"),
            ("/api/v1.0/users", "Fetch"),
            ("/trpc/user.getProfile", "Fetch"),
            ("/graphql", "Fetch"),
        ] {
            let action = classify_paused_request(&PausedRequest {
                resource_type: Some(resource_type),
                ..fetch(&format!("{ORIGIN}{path}"))
            });
            assert_eq!(
                action,
                goes_on(Some(path)),
                "expected live-api classification for {path} ({resource_type})"
            );
        }
    }

    #[test]
    fn live_api_mutations_need_permission() {
        let url = format!("{ORIGIN}/api/mutate");
        let mutation = |allow_mutations| PausedRequest {
            http_method: "POST",
            allow_mutations,
            ..fetch(&url)
        };
        assert_eq!(
            classify_paused_request(&mutation(false)),
            PausedRequestAction::BlockMutation {
                label: "/api/mutate".to_owned(),
            }
        );
        assert_eq!(
            classify_paused_request(&mutation(true)),
            goes_on(Some("/api/mutate"))
        );
    }

    #[test]
    fn proxy_prefixes_and_broad_root_prefix_preserve_non_api_classification() {
        let api_prefixes = ["/api/".to_owned()];
        let root_prefix = ["/".to_owned()];
        for prefixes in [&api_prefixes, &root_prefix] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    api_proxy_prefixes: prefixes,
                    ..fetch(&format!("{ORIGIN}/api/ping"))
                }),
                PausedRequestAction::Proxy {
                    target_url: format!("{ORIGIN}/api/ping"),
                    live_api_label: Some("/api/ping".to_owned()),
                    record_evidence: true,
                }
            );
        }

        // With an explicit prefix configured, non-prefixed same-origin fetches (e.g. route
        // prefetches) are not labeled as live-api.
        assert_eq!(
            classify_paused_request(&PausedRequest {
                api_proxy_prefixes: &api_prefixes,
                ..fetch(&format!("{ORIGIN}/dashboard?_rsc=abc"))
            }),
            goes_on(None)
        );

        // Even with an overly broad "/" prefix on same-origin apiBaseUrl, documents and chunks
        // stay non-API and are not proxied back to the same origin.
        for (path, resource_type) in [
            ("/", "Document"),
            ("/_next/static/chunks/app.js", "Script"),
            ("/favicon.ico", "Other"),
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    resource_type: Some(resource_type),
                    api_proxy_prefixes: &root_prefix,
                    ..fetch(&format!("{ORIGIN}{path}"))
                }),
                goes_on(None)
            );
        }
    }

    #[test]
    fn html_snapshot_fetches_are_never_evidence() {
        // Snapshot asset inlining fetches (even extensionless URLs).
        for path in [
            "/fonts/inter.woff2",
            "/_next/image?url=%2Fhero.png&w=640",
            "/avatar/123",
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    api_base_url: None,
                    in_html_snapshot: true,
                    ..fetch(&format!("{ORIGIN}{path}"))
                }),
                PausedRequestAction::Continue {
                    attach_api_headers: false,
                    live_api_label: None,
                    record_evidence: false,
                }
            );
        }
    }

    #[test]
    fn a_proxied_image_is_proxied_but_is_not_live_api_traffic() {
        let api_prefixes = ["/api/".to_owned()];
        for (path, resource_type, in_html_snapshot) in [
            ("/api/avatar.png", "Image", false),
            ("/api/avatar", "Fetch", true),
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    resource_type: Some(resource_type),
                    api_base_url: Some(REMOTE_API),
                    api_proxy_prefixes: &api_prefixes,
                    in_html_snapshot,
                    ..fetch(&format!("{ORIGIN}{path}"))
                }),
                PausedRequestAction::Proxy {
                    target_url: format!("{REMOTE_API}{path}"),
                    live_api_label: None,
                    record_evidence: !in_html_snapshot,
                }
            );
        }
    }

    #[test]
    fn a_cross_origin_api_fetch_is_live_api_but_its_preflight_and_images_are_not() {
        let api_prefixes = ["/api/".to_owned()];
        for (path, http_method, resource_type, api_mode, label) in [
            ("/items", "GET", "Fetch", ApiMode::Hybrid, Some("/items")),
            ("/items", "OPTIONS", "Preflight", ApiMode::Live, None),
            ("/logo.png", "GET", "Image", ApiMode::Live, None),
        ] {
            assert_eq!(
                classify_paused_request(&PausedRequest {
                    http_method,
                    resource_type: Some(resource_type),
                    api_mode,
                    api_base_url: Some(REMOTE_API),
                    api_proxy_prefixes: &api_prefixes,
                    ..fetch(&format!("{REMOTE_API}{path}"))
                }),
                goes_on(label)
            );
        }
    }

    #[test]
    fn mock_mode_has_no_live_api_and_unknown_origins_stay_blocked() {
        assert_eq!(
            classify_paused_request(&PausedRequest {
                api_mode: ApiMode::Mock,
                ..fetch(&format!("{ORIGIN}/api/ping"))
            }),
            goes_on(None)
        );
        assert_eq!(
            classify_paused_request(&fetch("https://third-party.example/api/ping")),
            PausedRequestAction::BlockCrossOrigin
        );
    }

    #[test]
    fn a_json_file_below_the_api_is_no_static_asset() {
        assert!(is_static_asset_path("/_next/static/chunks/app.js"));
        assert!(!is_static_asset_path("/api/config.json"));
    }
}
