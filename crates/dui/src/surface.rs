use crate::{Reply, analysis, failure, ports::TypeOracle, replay::io, typescript::TypeScript};
use dui_core::surface::{
    MapSurfaceResolution, ProjectSurfaceSignals, SURFACE_GPUI_DESKTOP, SURFACE_VITE_WEB,
    SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind, UnrenderableReason,
    UnsupportedSurface, classify_map_surface,
};
use dui_ports::SurfaceRegistry;
pub use dui_ports::{NoopOracle, SurfaceAdapter, unrenderable_reply};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(crate) fn unsupported_surface_reply(unsupported: &UnsupportedSurface) -> Value {
    let mut reply = json!({
        "status": "unsupported",
        "surface": unsupported.surface,
        "reason": unsupported.reason,
    });
    if let Some(manifest) = unsupported.manifest {
        reply["manifest"] = json!(manifest);
    }
    reply
}

pub(crate) fn package_has_dep(pkg: &Value, name: &str) -> bool {
    pkg["dependencies"].get(name).is_some() || pkg["devDependencies"].get(name).is_some()
}

pub(crate) fn has_config_prefix(project: &Path, prefix: &str) -> bool {
    ["ts", "mts", "cts", "js", "mjs", "cjs"]
        .iter()
        .any(|ext| project.join(format!("{prefix}.{ext}")).is_file())
}

fn resolve_app_root(project: &Path, profile: &Value) -> Option<std::path::PathBuf> {
    let canonical_project = project.canonicalize().ok()?;
    let candidate = match profile["appRoot"].as_str() {
        Some(rel) => canonical_project.join(rel),
        None => canonical_project.clone(),
    };
    let canonical = candidate.canonicalize().ok()?;
    (canonical.starts_with(&canonical_project) && canonical.is_dir()).then_some(canonical)
}

fn matches_surface_stacks(app_root: &Path, pkg: &Value, surface: &str) -> bool {
    crate::stacks::surface_stacks(surface).any(|stack| {
        stack.packages.iter().any(|name| package_has_dep(pkg, name))
            || stack.detection.as_ref().is_some_and(|detection| {
                detection
                    .config_prefixes
                    .iter()
                    .any(|prefix| has_config_prefix(app_root, prefix))
            })
    })
}

pub(crate) fn probe_project_surface_signals(
    project: &Path,
    profile: &Value,
) -> ProjectSurfaceSignals {
    let Some(app_root) = resolve_app_root(project, profile) else {
        return ProjectSurfaceSignals::default();
    };
    let pkg_path = app_root.join("package.json");
    let has_package_json = pkg_path.is_file();
    let pkg: Value = fs::read(pkg_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    let has_vite = package_has_dep(&pkg, "vite")
        || has_config_prefix(&app_root, "vite.config")
        || matches_surface_stacks(&app_root, &pkg, "vite");
    let has_next = matches_surface_stacks(&app_root, &pkg, "next");
    let has_static_html =
        app_root.join("index.html").is_file() || app_root.join("public/index.html").is_file();
    let has_cargo_toml = app_root.join("Cargo.toml").is_file();
    let has_android_manifest = crate::android::has_android_manifest(&app_root);
    ProjectSurfaceSignals {
        has_package_json,
        has_vite,
        has_next,
        has_static_html,
        has_cargo_toml,
        has_android_manifest,
    }
}

pub(crate) fn is_next_project(project: &Path) -> bool {
    let profile = json!({});
    let signals = probe_project_surface_signals(project, &profile);
    signals.has_next && !signals.has_vite
}

pub(crate) fn read_project_profile(project: &Path) -> Result<Value, (u8, Value)> {
    let profile: Value = match fs::read(project.join("dui.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| failure(2, &format!("invalid dui.json: {e}")))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(io(e)),
    };
    if !profile.is_object() {
        return Err(failure(2, "dui.json must be an object"));
    }
    Ok(profile)
}

pub(crate) fn detect_map_surface(project: &Path) -> Result<Option<Value>, (u8, Value)> {
    let profile = read_project_profile(project)?;
    let signals = probe_project_surface_signals(project, &profile);
    match classify_map_surface(&profile, &signals) {
        MapSurfaceResolution::ExplicitHost => {
            let mut merged = profile.clone();
            let host = merged["host"].as_str().unwrap_or_default().to_owned();
            if merged.get("widths").is_none() {
                merged["widths"] = if matches!(host.as_str(), "android" | "ios") {
                    json!([390])
                } else {
                    json!([375, 1280])
                };
            }
            if merged.get("routeSelector").is_none()
                && matches!(
                    host.as_str(),
                    "next" | "nextjs" | "static" | "url" | "command"
                )
            {
                merged["routeSelector"] = json!("a[href]");
            }
            Ok(Some(merged))
        }
        MapSurfaceResolution::DetectedHost(detected_host) => {
            let mut manifest = if profile.is_object() {
                profile
            } else {
                json!({})
            };
            manifest["host"] = json!(detected_host);
            if matches!(detected_host, "android" | "ios") {
                if manifest.get("widths").is_none() {
                    manifest["widths"] = json!([390]);
                }
            } else {
                if manifest.get("widths").is_none() {
                    manifest["widths"] = json!([375, 1280]);
                }
                if manifest.get("routeSelector").is_none()
                    && matches!(
                        detected_host,
                        "next" | "nextjs" | "static" | "url" | "command"
                    )
                {
                    manifest["routeSelector"] = json!("a[href]");
                }
                if manifest.get("discoverOverlays").is_none() {
                    manifest["discoverOverlays"] = json!(true);
                }
            }
            Ok(Some(manifest))
        }
        MapSurfaceResolution::ViteDiscovery => Ok(None),
        MapSurfaceResolution::Unsupported(unsupported) => {
            Err((4, unsupported_surface_reply(&unsupported)))
        }
    }
}

struct ViteWebSurface;

impl SurfaceAdapter for ViteWebSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_VITE_WEB.into(),
            kind: SurfaceKind::Web,
            tier: SupportTier::CompilerDeep,
            host_kinds: vec!["vite".into(), "nitro".into()],
            capabilities: SurfaceCapabilities {
                state_injection: true,
                live_edit: true,
                link_discovery: true,
                render_tree: true,
                box_model: true,
                pixel_capture: true,
            },
        }
    }

    fn oracle(&self) -> &dyn TypeOracle {
        &TypeScript
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        let facts = analysis::analyze_with_oracle(self.oracle(), project, spec)?;
        crate::host::run_vite_web_with_facts(project, spec, facts, out, force)
    }
}

struct GpuiDesktopSurface;

impl SurfaceAdapter for GpuiDesktopSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_GPUI_DESKTOP.into(),
            kind: SurfaceKind::Desktop,
            tier: SupportTier::CompilerDeep,
            host_kinds: vec!["gpui".into()],
            capabilities: SurfaceCapabilities {
                state_injection: true,
                live_edit: true,
                link_discovery: false,
                render_tree: true,
                box_model: false,
                pixel_capture: true,
            },
        }
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, _force: bool) -> Reply {
        crate::gpui::run(project, spec, out)
    }
}

pub fn default_registry() -> SurfaceRegistry {
    let mut registry = SurfaceRegistry::new();
    registry.register(Box::new(ViteWebSurface));
    registry.register(Box::new(crate::universal_web::UniversalWebSurface));
    registry.register(Box::new(crate::nextjs::NextJsWebSurface));
    registry.register(Box::new(GpuiDesktopSurface));
    registry.register(Box::new(crate::electron::ElectronDesktopSurface));
    registry.register(Box::new(crate::tui::UniversalTuiSurface));
    registry.register(Box::new(crate::android::AndroidSurface));
    registry.register(Box::new(crate::ios::IosMobileSurface));
    registry
}

pub fn dispatch(
    registry: &SurfaceRegistry,
    project: &Path,
    spec: &Path,
    out: &Path,
    force: bool,
) -> Reply {
    let adapter = registry
        .prepare_run(spec, |surface_id| {
            UnrenderableReason::new(
                "surface-not-registered",
                format!("surface adapter `{surface_id}` is not registered in this build"),
            )
        })
        .inspect_err(|(_, reply)| {
            let _ = fs::create_dir_all(out);
            let _ = crate::analysis::store(&out.join("report.json"), reply);
        })?;
    adapter.run(project, spec, out, force)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::surface::SURFACE_ANDROID_MOBILE;
    use serde_json::json;

    fn read_report(dir: &Path) -> Value {
        serde_json::from_slice(&fs::read(dir.join("out/report.json")).expect("CLI report"))
            .expect("JSON")
    }

    struct MockAndroidSurface {
        has_adb: bool,
    }

    impl SurfaceAdapter for MockAndroidSurface {
        fn descriptor(&self) -> SurfaceDescriptor {
            SurfaceDescriptor {
                id: SURFACE_ANDROID_MOBILE.into(),
                kind: SurfaceKind::Mobile,
                tier: SupportTier::Universal,
                host_kinds: vec!["android".into()],
                capabilities: SurfaceCapabilities {
                    state_injection: false,
                    live_edit: false,
                    link_discovery: false,
                    render_tree: true,
                    box_model: true,
                    pixel_capture: true,
                },
            }
        }

        fn check_env(&self) -> Result<(), UnrenderableReason> {
            if self.has_adb {
                Ok(())
            } else {
                Err(UnrenderableReason::new(
                    "no-android-emulator",
                    "adb executable or Android emulator not available",
                ))
            }
        }

        fn run(&self, _project: &Path, _spec: &Path, _out: &Path, force: bool) -> Reply {
            if force {
                return Err((
                    5,
                    json!({"status": "unrenderable", "reason": "adapter-failure"}),
                ));
            }
            Ok(json!({"status": "ok", "surface": SURFACE_ANDROID_MOBILE, "verified": 1}))
        }
    }

    #[test]
    fn adapter_failures_keep_their_own_report_after_preflight() {
        let dir = tempfile::tempdir().expect("tempdir");
        let spec = dir.path().join("dui.json");
        fs::write(&spec, r#"{"host":"android"}"#).expect("manifest");
        let out = dir.path().join("out");
        fs::create_dir(&out).expect("output");
        fs::write(out.join("report.json"), r#"{"details":"adapter evidence"}"#).expect("report");
        let mut registry = SurfaceRegistry::new();
        registry.register(Box::new(MockAndroidSurface { has_adb: true }));
        let (code, reply) =
            dispatch(&registry, dir.path(), &spec, &out, true).expect_err("run failed");
        assert_eq!(code, 5);
        assert_eq!(reply["reason"], "adapter-failure");
        assert_eq!(
            read_report(dir.path()),
            json!({"details":"adapter evidence"})
        );
    }

    #[test]
    fn default_registry_contains_web_desktop_tui_and_android_surfaces() {
        let registry = default_registry();
        let ids: Vec<String> = registry.descriptors().into_iter().map(|d| d.id).collect();
        assert_eq!(
            ids,
            vec![
                SURFACE_VITE_WEB,
                dui_core::surface::SURFACE_UNIVERSAL_WEB,
                dui_core::surface::SURFACE_NEXTJS_WEB,
                SURFACE_GPUI_DESKTOP,
                dui_core::surface::SURFACE_ELECTRON_DESKTOP,
                dui_core::surface::SURFACE_UNIVERSAL_TUI,
                SURFACE_ANDROID_MOBILE,
                dui_core::surface::SURFACE_IOS_MOBILE,
            ]
        );
        assert!(registry.find(SURFACE_VITE_WEB).is_some());
        assert!(
            registry
                .find(dui_core::surface::SURFACE_UNIVERSAL_WEB)
                .is_some()
        );
        assert!(registry.find(SURFACE_GPUI_DESKTOP).is_some());
        assert!(
            registry
                .find(dui_core::surface::SURFACE_ELECTRON_DESKTOP)
                .is_some()
        );
        assert!(
            registry
                .find(dui_core::surface::SURFACE_UNIVERSAL_TUI)
                .is_some()
        );
        assert!(registry.find(SURFACE_ANDROID_MOBILE).is_some());
    }

    #[test]
    fn custom_surface_adapter_reports_unrenderable_when_env_missing_and_runs_when_ready() {
        let dir = tempfile::tempdir().expect("tempdir");
        let spec = dir.path().join("dui.json");
        fs::write(&spec, r#"{"host":"android","widths":[390]}"#).expect("write manifest");

        let mut missing_env = SurfaceRegistry::new();
        missing_env.register(Box::new(MockAndroidSurface { has_adb: false }));
        let (code, reply) = dispatch(
            &missing_env,
            dir.path(),
            &spec,
            &dir.path().join("out"),
            false,
        )
        .expect_err("a missing environment does not pass");
        assert_eq!(code, 5);
        assert_eq!(reply["status"], "unrenderable");
        assert_eq!(reply["surface"], SURFACE_ANDROID_MOBILE);
        assert_eq!(reply["reason"], "no-android-emulator");
        assert_eq!(read_report(dir.path()), reply);

        let mut ready = SurfaceRegistry::new();
        ready.register(Box::new(MockAndroidSurface { has_adb: true }));
        let ok = dispatch(&ready, dir.path(), &spec, &dir.path().join("out"), false)
            .expect("ready reply");
        assert_eq!(ok["status"], "ok");
        assert_eq!(ok["surface"], SURFACE_ANDROID_MOBILE);

        let plan_spec = dir.path().join("plan.json");
        fs::write(
            &plan_spec,
            r#"{"host":"android","widths":[390],"capture":false}"#,
        )
        .expect("write plan manifest");
        let planned = dispatch(
            &missing_env,
            dir.path(),
            &plan_spec,
            &dir.path().join("plan-out"),
            false,
        )
        .expect("plan-only dispatch skips check_env");
        assert_eq!(planned["status"], "ok");
        assert_eq!(planned["surface"], SURFACE_ANDROID_MOBILE);
        assert!(!dir.path().join("plan-out/report.json").exists());
        let library = missing_env
            .dispatch(dir.path(), &plan_spec, &dir.path().join("library"), false)
            .expect("plan skips environment");
        assert_eq!(library, planned);
    }

    #[test]
    fn detects_unsupported_rust_surfaces_and_android_manifests_while_preserving_web() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (code, gpui_reply) = detect_map_surface(&repo.join("fixtures/gpui-kit"))
            .expect_err("gpui-kit fixture should be reported unsupported for dui map");
        assert_eq!(code, 4);
        assert_eq!(gpui_reply["status"], "unsupported");
        assert_eq!(gpui_reply["surface"], SURFACE_GPUI_DESKTOP);
        assert_eq!(gpui_reply["manifest"], "Cargo.toml");

        let (code, desktop_reply) = detect_map_surface(&repo.join("apps/desktop"))
            .expect_err("apps/desktop should be reported unsupported for dui map");
        assert_eq!(code, 4);
        assert_eq!(desktop_reply["status"], "unsupported");
        assert_eq!(desktop_reply["surface"], dui_core::surface::SURFACE_RUST);
        assert_eq!(desktop_reply["manifest"], "Cargo.toml");

        let zero_config_android = tempfile::tempdir().expect("tempdir");
        fs::create_dir_all(zero_config_android.path().join("app/src/main")).expect("dirs");
        fs::write(
            zero_config_android
                .path()
                .join("app/src/main/AndroidManifest.xml"),
            r#"<manifest package="com.example.demo"><application><activity android:name=".MainActivity" /></application></manifest>"#,
        )
        .expect("manifest");
        let android_manifest = detect_map_surface(zero_config_android.path())
            .expect("detect android")
            .expect("detected android host");
        assert_eq!(android_manifest["host"], "android");
        assert_eq!(android_manifest["widths"], json!([390]));

        let hybrid_rust_web = tempfile::tempdir().expect("tempdir");
        fs::write(
            hybrid_rust_web.path().join("Cargo.toml"),
            "[package]\nname = \"hybrid\"\nversion = \"0.1.0\"\n",
        )
        .expect("cargo");
        fs::write(
            hybrid_rust_web.path().join("package.json"),
            r#"{"name":"hybrid-web","devDependencies":{"vite":"8.0.0"}}"#,
        )
        .expect("pkg");
        assert!(
            detect_map_surface(hybrid_rust_web.path())
                .expect("hybrid rust + web should remain web")
                .is_none()
        );
    }

    #[test]
    fn unregistered_surface_returns_honest_unrenderable_reply() {
        let dir = tempfile::tempdir().expect("tempdir");
        let spec = dir.path().join("dui.json");
        fs::write(&spec, r#"{"host":"ios","widths":[390]}"#).expect("write manifest");

        let registry = SurfaceRegistry::new();
        let (code, reply) = dispatch(&registry, dir.path(), &spec, &dir.path().join("out"), false)
            .expect_err("an unregistered surface does not pass");
        assert_eq!(code, 5);
        assert_eq!(reply["status"], "unrenderable");
        assert_eq!(reply["surface"], "ios-mobile");
        assert_eq!(reply["reason"], "surface-not-registered");
        assert_eq!(read_report(dir.path()), reply);
        let (code, library) = registry
            .dispatch(dir.path(), &spec, &dir.path().join("library"), false)
            .expect_err("unregistered");
        assert_eq!(code, 5);
        assert_eq!(library["reason"], "unsupported-surface");
        assert!(!dir.path().join("library/report.json").exists());
    }

    #[test]
    fn noop_oracle_returns_deterministic_universal_facts_without_compiler() {
        let dir = tempfile::tempdir().expect("tempdir");
        let spec = dir.path().join("dui.json");
        fs::write(
            &spec,
            r#"{"host":"static","path":"/home","widths":[375,1280]}"#,
        )
        .expect("write manifest");

        let first = NoopOracle.facts(dir.path(), &spec).expect("first facts");
        let second = NoopOracle.facts(dir.path(), &spec).expect("second facts");
        assert_eq!(first, second);
        assert_eq!(first["tier"], "universal");
        assert_eq!(first["compiler"], "none");
        assert_eq!(first["path"], "/home");
        assert_eq!(first["facts"], json!([]));
    }

    #[test]
    fn detect_map_surface_rejects_invalid_or_non_object_dui_json() {
        let malformed = tempfile::tempdir().expect("tempdir");
        fs::write(malformed.path().join("dui.json"), "{not-json").expect("write malformed");
        let (code, body) =
            detect_map_surface(malformed.path()).expect_err("malformed dui.json must fail");
        assert_eq!(code, 2);
        assert!(
            body["reason"]
                .as_str()
                .is_some_and(|r| r.contains("invalid dui.json")),
            "unexpected body: {body}"
        );

        let array_profile = tempfile::tempdir().expect("tempdir");
        fs::write(array_profile.path().join("dui.json"), "[]").expect("write array");
        let (code, body) =
            detect_map_surface(array_profile.path()).expect_err("array dui.json must fail");
        assert_eq!(code, 2);
        assert_eq!(body["reason"], "dui.json must be an object");
    }
}
