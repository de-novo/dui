use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceKind {
    Web,
    Desktop,
    Mobile,
    Tui,
}

impl fmt::Display for SurfaceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Web => f.write_str("web"),
            Self::Desktop => f.write_str("desktop"),
            Self::Mobile => f.write_str("mobile"),
            Self::Tui => f.write_str("tui"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SupportTier {
    Universal,
    CompilerDeep,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceCapabilities {
    pub state_injection: bool,
    pub live_edit: bool,
    pub link_discovery: bool,
    pub render_tree: bool,
    pub box_model: bool,
    pub pixel_capture: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceDescriptor {
    pub id: String,
    pub kind: SurfaceKind,
    pub tier: SupportTier,
    pub host_kinds: Vec<String>,
    pub capabilities: SurfaceCapabilities,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnrenderableReason {
    pub code: String,
    pub detail: String,
}

impl UnrenderableReason {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

pub const SURFACE_VITE_WEB: &str = "vite-web";
pub const SURFACE_UNIVERSAL_WEB: &str = "universal-web";
pub const SURFACE_NEXTJS_WEB: &str = "nextjs-web";
pub const SURFACE_GPUI_DESKTOP: &str = "gpui-desktop";
pub const SURFACE_ELECTRON_DESKTOP: &str = "electron-desktop";
pub const SURFACE_UNIVERSAL_TUI: &str = "universal-tui";
pub const SURFACE_ANDROID_MOBILE: &str = "android-mobile";
pub const SURFACE_IOS_MOBILE: &str = "ios-mobile";
pub const SURFACE_RUST: &str = "rust";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectSurfaceSignals {
    pub has_package_json: bool,
    pub has_vite: bool,
    pub has_next: bool,
    pub has_static_html: bool,
    pub has_cargo_toml: bool,
    pub has_android_manifest: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsupportedSurface {
    pub surface: &'static str,
    pub manifest: Option<&'static str>,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MapSurfaceResolution {
    ExplicitHost,
    DetectedHost(&'static str),
    ViteDiscovery,
    Unsupported(UnsupportedSurface),
}

pub fn classify_map_surface(
    manifest: &Value,
    signals: &ProjectSurfaceSignals,
) -> MapSurfaceResolution {
    if let Some(host) = manifest.get("host").and_then(Value::as_str) {
        return if host == "vite" {
            MapSurfaceResolution::ViteDiscovery
        } else {
            MapSurfaceResolution::ExplicitHost
        };
    }
    if resolve_surface_id(manifest) == SURFACE_GPUI_DESKTOP {
        let reason = if signals.has_cargo_toml {
            "Rust/GPUI desktop surface discovery is not supported by `dui map` (found Cargo.toml with GPUI manifest); use `dui run PROJECT MANIFEST` for explicit GPUI fixture capture"
        } else {
            "Rust/GPUI desktop surface discovery is not supported by `dui map`; use `dui run PROJECT MANIFEST` for explicit GPUI fixture capture"
        };
        return MapSurfaceResolution::Unsupported(UnsupportedSurface {
            surface: SURFACE_GPUI_DESKTOP,
            manifest: signals.has_cargo_toml.then_some("Cargo.toml"),
            reason: reason.to_owned(),
        });
    }
    if let Some(surface) = manifest.get("surface").and_then(Value::as_str) {
        match surface {
            "android" | "android-mobile" => return MapSurfaceResolution::DetectedHost("android"),
            "ios" | "ios-mobile" => return MapSurfaceResolution::DetectedHost("ios"),
            "tui" | "universal-tui" => return MapSurfaceResolution::DetectedHost("pty"),
            "electron" | "electron-desktop" => {
                return MapSurfaceResolution::DetectedHost("electron");
            }
            "next" | "nextjs" | "nextjs-web" => return MapSurfaceResolution::DetectedHost("next"),
            _ => {}
        }
    }
    if signals.has_next && !signals.has_vite {
        return MapSurfaceResolution::DetectedHost("next");
    }
    if !signals.has_vite && signals.has_static_html && !signals.has_package_json {
        return MapSurfaceResolution::DetectedHost("static");
    }
    if signals.has_vite || signals.has_package_json {
        return MapSurfaceResolution::ViteDiscovery;
    }
    if signals.has_android_manifest {
        return MapSurfaceResolution::DetectedHost("android");
    }
    if signals.has_cargo_toml {
        return MapSurfaceResolution::Unsupported(UnsupportedSurface {
            surface: SURFACE_RUST,
            manifest: Some("Cargo.toml"),
            reason: "Rust surface discovery is not supported by `dui map` (found Cargo.toml without a supported web or mobile host)"
                .to_owned(),
        });
    }
    MapSurfaceResolution::ViteDiscovery
}

pub fn resolve_surface_id(manifest: &Value) -> &'static str {
    if let Some(surface) = manifest.get("surface").and_then(Value::as_str) {
        match surface {
            "gpui" | "gpui-desktop" => return SURFACE_GPUI_DESKTOP,
            "electron" | "electron-desktop" => return SURFACE_ELECTRON_DESKTOP,
            "tui" | "universal-tui" => return SURFACE_UNIVERSAL_TUI,
            "android" | "android-mobile" => return SURFACE_ANDROID_MOBILE,
            "ios" | "ios-mobile" => return SURFACE_IOS_MOBILE,
            "universal-web" => return SURFACE_UNIVERSAL_WEB,
            "next" | "nextjs" | "nextjs-web" => return SURFACE_NEXTJS_WEB,
            "vite" | "vite-web" => return SURFACE_VITE_WEB,
            _ => {}
        }
    }
    if manifest.get("gpui").is_some()
        || matches!(
            manifest.get("runtime").and_then(Value::as_str),
            Some("gpui" | "gpui-kit")
        )
    {
        return SURFACE_GPUI_DESKTOP;
    }
    if let Some(host) = manifest.get("host").and_then(Value::as_str) {
        match host {
            "static" | "url" | "command" => return SURFACE_UNIVERSAL_WEB,
            "next" | "nextjs" => return SURFACE_NEXTJS_WEB,
            "pty" => return SURFACE_UNIVERSAL_TUI,
            "android" => return SURFACE_ANDROID_MOBILE,
            "ios" => return SURFACE_IOS_MOBILE,
            "electron" => return SURFACE_ELECTRON_DESKTOP,
            _ => {}
        }
    }
    SURFACE_VITE_WEB
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_manifests_deterministically_across_all_four_surfaces() {
        assert_eq!(
            resolve_surface_id(&json!({"widths": [375]})),
            SURFACE_VITE_WEB
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "static", "widths": [375]})),
            SURFACE_UNIVERSAL_WEB
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "url", "url": "http://127.0.0.1:3000"})),
            SURFACE_UNIVERSAL_WEB
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "command", "command": "npm run dev"})),
            SURFACE_UNIVERSAL_WEB
        );
        assert_eq!(
            resolve_surface_id(&json!({"gpui": {"fixture": "card"}})),
            SURFACE_GPUI_DESKTOP
        );
        assert_eq!(
            resolve_surface_id(&json!({"surface": "gpui"})),
            SURFACE_GPUI_DESKTOP
        );
        assert_eq!(
            resolve_surface_id(&json!({"runtime": "gpui-kit"})),
            SURFACE_GPUI_DESKTOP
        );
        assert_eq!(
            resolve_surface_id(&json!({"runtime": "gpui"})),
            SURFACE_GPUI_DESKTOP
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "electron"})),
            SURFACE_ELECTRON_DESKTOP
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "pty"})),
            SURFACE_UNIVERSAL_TUI
        );
        assert_eq!(
            resolve_surface_id(&json!({"surface": "tui"})),
            SURFACE_UNIVERSAL_TUI
        );
        assert_eq!(
            resolve_surface_id(&json!({"host": "android"})),
            SURFACE_ANDROID_MOBILE
        );
        assert_eq!(
            resolve_surface_id(&json!({"surface": "ios"})),
            SURFACE_IOS_MOBILE
        );
    }

    #[test]
    fn surface_kind_display_matches_kebab_case_serialization() {
        for kind in [
            SurfaceKind::Web,
            SurfaceKind::Desktop,
            SurfaceKind::Mobile,
            SurfaceKind::Tui,
        ] {
            let serialized = serde_json::to_string(&kind).expect("serialize surface kind");
            assert_eq!(serialized, format!("\"{kind}\""));
        }
    }

    #[test]
    fn classifies_rust_android_and_web_map_surfaces_deterministically() {
        let gpui_manifest = json!({"runtime": "gpui-kit", "path": "/settings", "widths": [480]});
        let gpui_signals = ProjectSurfaceSignals {
            has_cargo_toml: true,
            ..Default::default()
        };
        assert!(matches!(
            classify_map_surface(&gpui_manifest, &gpui_signals),
            MapSurfaceResolution::Unsupported(UnsupportedSurface {
                surface: SURFACE_GPUI_DESKTOP,
                manifest: Some("Cargo.toml"),
                ..
            })
        ));

        let desktop_signals = ProjectSurfaceSignals {
            has_cargo_toml: true,
            ..Default::default()
        };
        assert!(matches!(
            classify_map_surface(&json!({}), &desktop_signals),
            MapSurfaceResolution::Unsupported(UnsupportedSurface {
                surface: SURFACE_RUST,
                manifest: Some("Cargo.toml"),
                ..
            })
        ));

        let hybrid_web_signals = ProjectSurfaceSignals {
            has_cargo_toml: true,
            has_package_json: true,
            has_vite: true,
            ..Default::default()
        };
        assert_eq!(
            classify_map_surface(&json!({}), &hybrid_web_signals),
            MapSurfaceResolution::ViteDiscovery
        );

        let hybrid_static_signals = ProjectSurfaceSignals {
            has_cargo_toml: true,
            has_static_html: true,
            ..Default::default()
        };
        assert_eq!(
            classify_map_surface(&json!({}), &hybrid_static_signals),
            MapSurfaceResolution::DetectedHost("static")
        );

        let android_signals = ProjectSurfaceSignals {
            has_android_manifest: true,
            ..Default::default()
        };
        assert_eq!(
            classify_map_surface(&json!({}), &android_signals),
            MapSurfaceResolution::DetectedHost("android")
        );
        assert_eq!(
            classify_map_surface(
                &json!({"host": "android", "widths": [1080]}),
                &android_signals
            ),
            MapSurfaceResolution::ExplicitHost
        );
    }
}
