//! Resolves a manifest and starts its capture run with a renderer and a cell cache.

use super::{
    capture_run::{CaptureRequest, execute},
    json_store::store,
    locales::{LocaleEvidence, resolve_catalogs},
    screen_assertions::apply_derived_screen_assertions,
    source_facts::analyze,
};
use crate::{Reply, chromium::Browser, failure, ports::Renderer};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

pub fn exercise(project: &Path, manifest: &Path, out: &Path, port: u16) -> Reply {
    let analysis = analyze(project, manifest)?;
    exercise_snapshot(analysis, manifest, out, port)
}
fn exercise_snapshot(analysis: Value, manifest: &Path, out: &Path, port: u16) -> Reply {
    let exe = crate::chromium::executable();
    let temp = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
    let mut browser = if exe.is_file() {
        Some(Browser::local(&exe, temp.path(), port).map_err(|e| failure(3, &e.to_string()))?)
    } else {
        None
    };
    let browser_version = browser.as_mut().and_then(|b| b.version().ok());
    exercise_with_renderer(
        browser.as_mut().map(|b| b as &mut dyn Renderer),
        analysis,
        manifest,
        manifest.parent(),
        out,
        browser_version,
        false,
    )
}

pub(crate) fn exercise_with_renderer(
    renderer: Option<&mut dyn Renderer>,
    analysis: Value,
    manifest: &Path,
    project_dir: Option<&Path>,
    out: &Path,
    browser_version: Option<Value>,
    force: bool,
) -> Reply {
    let spec: Value =
        serde_json::from_slice(&fs::read(manifest).map_err(|_| failure(2, "missing spec"))?)
            .map_err(|_| failure(2, "invalid spec"))?;
    let locales = resolve_catalogs(&spec, manifest.parent(), false);
    exercise_manifest(
        renderer,
        analysis,
        ResolvedManifest {
            path: manifest,
            spec,
            locales,
        },
        project_dir,
        out,
        browser_version,
        force,
    )
}

/// Planning and capture must use the same catalog snapshot. Keep the original
/// path for resolving relative inputs even when a host augments the plan.
pub(crate) struct ResolvedManifest<'a> {
    pub path: &'a Path,
    pub spec: Value,
    pub locales: LocaleEvidence,
}

pub(crate) fn exercise_manifest(
    renderer: Option<&mut dyn Renderer>,
    analysis: Value,
    manifest: ResolvedManifest<'_>,
    project_dir: Option<&Path>,
    out: &Path,
    browser_version: Option<Value>,
    force: bool,
) -> Reply {
    let ResolvedManifest {
        path: manifest,
        mut spec,
        locales,
    } = manifest;
    if matches!(
        dui_core::surface::resolve_surface_id(&spec),
        dui_core::surface::SURFACE_UNIVERSAL_WEB
            | dui_core::surface::SURFACE_ELECTRON_DESKTOP
            | dui_core::surface::SURFACE_NEXTJS_WEB
    ) {
        if spec["path"].as_str().is_none() {
            let default_path = spec["rendererUrl"]
                .as_str()
                .or_else(|| spec["url"].as_str())
                .and_then(|raw| crate::universal_web::parse_loopback_url(raw).ok())
                .map(|(_, path)| path)
                .unwrap_or_else(|| "/".to_owned());
            spec["path"] = json!(default_path);
        }
        if spec["readySelector"].as_str().is_none() {
            spec["readySelector"] = json!("body");
            spec["hasScreenAssertion"] = json!(false);
        }
    }
    if matches!(
        dui_core::surface::resolve_surface_id(&spec),
        dui_core::surface::SURFACE_UNIVERSAL_TUI
            | dui_core::surface::SURFACE_ANDROID_MOBILE
            | dui_core::surface::SURFACE_IOS_MOBILE
    ) && spec["path"].as_str().is_none()
    {
        spec["path"] = json!("/");
    }
    apply_derived_screen_assertions(&mut spec);
    let widths: BTreeSet<u32> =
        serde_json::from_value(spec["widths"].clone()).map_err(|_| failure(2, "invalid widths"))?;
    if widths.is_empty() || widths.contains(&0) {
        return Err(failure(2, "positive widths required"));
    }
    fs::create_dir_all(out).map_err(|e| failure(3, &e.to_string()))?;
    let mut stored_spec = spec.clone();
    if let Some(base) = manifest.parent() {
        if let Some(packs) = stored_spec["rulePacks"].as_array_mut() {
            for entry in packs.iter_mut() {
                if let Some(rel) = entry.as_str()
                    && let Ok(abs) = base.join(rel).canonicalize()
                {
                    *entry = json!(abs);
                }
            }
        }
        if let Some(rel) = stored_spec["mockPreload"].as_str()
            && let Ok(abs) = base.join(rel).canonicalize()
        {
            stored_spec["mockPreload"] = json!(abs);
        }
        if let Some(rel) = spec["storageState"].as_str()
            && let Ok(abs) = base.join(rel).canonicalize()
        {
            spec["storageState"] = json!(abs);
        }
    }
    let redacted_spec = dui_core::auth::redact_manifest_secrets(stored_spec);
    store(&out.join("manifest.json"), &redacted_spec)?;
    let force = force || spec["force"] == true;
    let dui_home = crate::archive::home_dir().ok();
    let mut cache = crate::cache::open(
        dui_home.as_deref(),
        project_dir.or_else(|| manifest.parent()),
        &analysis,
        &spec,
        browser_version.as_ref(),
        force,
    );
    let request = CaptureRequest {
        analysis: &analysis,
        spec: &spec,
        out,
        widths: &widths,
        locales: &locales,
    };
    execute(renderer, &request, browser_version, Some(&mut cache))
}

#[cfg(test)]
mod tests {
    use crate::analysis::{
        capture_run::{CaptureRequest, execute},
        locales::resolve_locales,
    };
    use serde_json::json;
    use std::{collections::BTreeSet, fs};

    #[test]
    fn route_locales_use_the_selected_catalog_root_without_crossing_bound_paths() {
        let app = tempfile::tempdir().expect("locale fixture");
        let staged = tempfile::tempdir().expect("locale fixture");
        let messages = app.path().join("messages");
        fs::create_dir(&messages).expect("locale fixture");
        fs::write(
            messages.join("en.json"),
            r#"{"title":"Title","save":"Save"}"#,
        )
        .expect("locale fixture");
        fs::write(messages.join("ko.json"), r#"{"title":"제목"}"#).expect("locale fixture");
        let spec = json!({
            "path":"/one","capture":false,
            "scenarios":[{"path":"/two?view=all"},{"path":"/common"}],
            "routeLocales":{"/one":"ko", "/two":"en"}
        });
        let locales = resolve_locales(&spec, Some(app.path()));
        let report = execute(
            None,
            &CaptureRequest {
                analysis: &json!({"facts":[],"diagnostics":[]}),
                spec: &spec,
                out: staged.path(),
                widths: &BTreeSet::from([390, 1440]),
                locales: &locales,
            },
            None,
            None,
        )
        .expect("locale fixture");
        let cells = report["cells"].as_array().expect("locale fixture");
        assert_eq!(cells.len(), 8);
        assert_eq!(report["locales"]["ko"]["missingKeys"], json!(["save"]));
        for tag in ["ko", "en"] {
            assert_eq!(report["locales"][tag]["cells"], 4);
        }
        for cell in cells {
            assert_eq!(cell["reason"], "not-rendered");
            match cell["path"].as_str() {
                Some("/one") => assert_eq!(cell["locale"], "ko"),
                Some("/two?view=all") => assert_eq!(cell["locale"], "en"),
                Some("/common") => assert!(cell["locale"] == "ko" || cell["locale"] == "en"),
                _ => panic!("unexpected route: {cell}"),
            }
        }
    }
}
