//! Finds the viewer's own files: embedded in the binary or in a build directory.

use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

mod gpui_web_assets {
    include!(concat!(env!("OUT_DIR"), "/gpui_web_assets.rs"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Gpui,
    Canvas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ViewerAssets {
    EmbeddedGpui,
    Directory(PathBuf),
}

fn mime_for(path: &str) -> &'static str {
    const TYPES: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/viewer_mime.rs"));
    path.rsplit_once('.')
        .and_then(|(_, ext)| TYPES.iter().find(|(suffix, _)| *suffix == ext))
        .map_or("application/octet-stream", |(_, mime)| *mime)
}

fn web_file(root: &Path, name: &str) -> Option<PathBuf> {
    if name.contains('\\') || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return None;
    }
    let file = root.join(name).canonicalize().ok()?;
    (file.starts_with(root) && file.is_file()).then_some(file)
}

impl ViewerAssets {
    pub(super) fn discover(preference: Preference) -> Result<Self, String> {
        let configured = std::env::var_os("DUI_GPUI_WEB_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let executable = std::env::current_exe().ok();
        let bin = executable.as_deref().and_then(Path::parent);
        let adjacent = bin.map(|dir| dir.join("gpui-web"));
        // Never pick up executable JavaScript from the project being inspected.
        let dev = bin
            .and_then(Path::parent)
            .filter(|target| target.ends_with("target"))
            .and_then(Path::parent)
            .filter(|root| root.join(".git").exists())
            .map(|root| root.join("adapters/render-gpui/target/web"));
        Self::select(
            preference,
            [configured, adjacent, dev].into_iter().flatten(),
            gpui_web_assets::asset("/index.html").is_some(),
        )
    }

    fn select(
        preference: Preference,
        directories: impl Iterator<Item = PathBuf>,
        embedded_gpui: bool,
    ) -> Result<Self, String> {
        match preference {
            Preference::Canvas => {
                if embedded_gpui {
                    Err(
                        "Canvas viewer is not embedded in this build; the React Canvas viewer (apps/canvas) was removed and this binary embeds only the GPUI WebAssembly viewer. Omit --viewer canvas or use --viewer gpui."
                            .to_owned(),
                    )
                } else {
                    Err(
                        "Canvas viewer is not embedded in this build; the React Canvas viewer (apps/canvas) was removed. Point DUI_GPUI_WEB_DIR to a built GPUI WebAssembly viewer bundle and use --viewer gpui."
                            .to_owned(),
                    )
                }
            }
            Preference::Gpui => {
                for dir in directories.filter_map(|p| p.canonicalize().ok()) {
                    if web_file(&dir, "index.html").is_some()
                        && fs::read_dir(&dir).into_iter().flatten().flatten().any(|e| {
                            let name = e.file_name();
                            let name = name.to_string_lossy();
                            name.ends_with(".wasm") && web_file(&dir, &name).is_some()
                        })
                    {
                        return Ok(Self::Directory(dir));
                    }
                }
                if embedded_gpui {
                    Ok(Self::EmbeddedGpui)
                } else {
                    Err(
                        "No viewer assets are available in this build. Point DUI_GPUI_WEB_DIR to a built GPUI WebAssembly bundle, or rebuild with DUI_EMBED_GPUI_WASM=1."
                            .to_owned(),
                    )
                }
            }
        }
    }

    pub(super) fn asset(&self, path: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
        let path = if path == "/" { "/index.html" } else { path };
        let bytes = match self {
            Self::EmbeddedGpui => Cow::Borrowed(gpui_web_assets::asset(path)?),
            Self::Directory(root) => {
                Cow::Owned(fs::read(web_file(root, path.strip_prefix('/')?)?).ok()?)
            }
        };
        Some((bytes, mime_for(path)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Preference, ViewerAssets, mime_for};
    use crate::viewer::test_support::{get, state};
    use std::fs;

    #[test]
    fn gpui_web_dir_serves_wasm_and_rejects_escapes() {
        let dir = tempfile::tempdir().expect("dir");
        let web = dir.path().join("web");
        fs::create_dir_all(web.join("snippets")).expect("web");
        fs::write(web.join("index.html"), "GPUI").expect("index");
        fs::write(web.join("app.wasm"), "module").expect("wasm");
        fs::write(web.join("snippets/bridge.js"), "bridge").expect("script");
        let outside = dir.path().join("private.js");
        fs::write(&outside, "private").expect("outside");
        std::os::unix::fs::symlink(&outside, web.join("link.js")).expect("link");
        let assets = ViewerAssets::select(Preference::Gpui, std::iter::once(web), false)
            .expect("select gpui dir");
        let state = state(vec![]);
        let index = get(&state, &assets, "/");
        assert!(index.contains("Cache-Control: no-store") && index.ends_with("GPUI"));
        let wasm = get(&state, &assets, "/app.wasm");
        assert!(wasm.contains("Content-Type: application/wasm\r\n") && wasm.ends_with("module"));
        assert!(get(&state, &assets, "/snippets/bridge.js").contains("application/javascript"));
        assert_eq!(mime_for("app.css"), "text/css; charset=utf-8");
        for path in [
            "/../private.js",
            "/%2e%2e%2fprivate.js",
            "/link.js",
            "//private.js",
            "/..%5cprivate.js",
        ] {
            assert!(
                get(&state, &assets, path).starts_with("HTTP/1.1 404"),
                "{path}"
            );
        }
    }

    #[test]
    fn gpui_selection_and_canvas_rejection() {
        let dir = tempfile::tempdir().expect("dir");
        let paths = || std::iter::once(dir.path().to_owned());
        fs::write(dir.path().join("index.html"), "incomplete").expect("index");
        assert_eq!(
            ViewerAssets::select(Preference::Gpui, paths(), true),
            Ok(ViewerAssets::EmbeddedGpui)
        );
        let missing_gpui = ViewerAssets::select(Preference::Gpui, paths(), false)
            .expect_err("missing all viewer assets must error");
        assert!(
            missing_gpui.contains("DUI_GPUI_WEB_DIR")
                && missing_gpui.contains("DUI_EMBED_GPUI_WASM=1"),
            "{missing_gpui}"
        );
        let missing_all = ViewerAssets::select(Preference::Gpui, std::iter::empty(), false)
            .expect_err("empty viewer assets must error");
        assert!(
            missing_all.contains("DUI_GPUI_WEB_DIR")
                && missing_all.contains("DUI_EMBED_GPUI_WASM=1"),
            "{missing_all}"
        );

        fs::write(dir.path().join("app.wasm"), "module").expect("wasm");
        assert!(ViewerAssets::discover(Preference::Canvas).is_err());

        let gpui_only_canvas = ViewerAssets::select(Preference::Canvas, paths(), true)
            .expect_err("canvas request on gpui-only build must error");
        assert!(
            gpui_only_canvas.contains("GPUI WebAssembly viewer")
                && gpui_only_canvas.contains("Canvas viewer is not embedded")
                && !gpui_only_canvas.contains("DUI_EMBED_CANVAS"),
            "{gpui_only_canvas}"
        );
        let no_assets_canvas = ViewerAssets::select(Preference::Canvas, std::iter::empty(), false)
            .expect_err("canvas request without embedded canvas must error");
        assert!(
            no_assets_canvas.contains("Canvas viewer is not embedded")
                && no_assets_canvas.contains("GPUI WebAssembly viewer")
                && !no_assets_canvas.contains("DUI_EMBED_CANVAS"),
            "{no_assets_canvas}"
        );
        assert_eq!(
            ViewerAssets::select(Preference::Gpui, paths(), false),
            Ok(ViewerAssets::Directory(
                dir.path().canonicalize().expect("canonical web dir")
            ))
        );
    }
}
