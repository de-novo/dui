//! Resources of other hosts in a seeded cache.

use crate::fixture::write_fixture;
use crate::runtime_fixture::{insert_head_fixture_markup, runtime_target_script};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

pub(crate) fn seed_remote_cache_typed(
    cache: &Path,
    url: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> String {
    use sha2::{Digest, Sha256};
    let sha256 = format!("{:x}", Sha256::digest(body));
    // A font fetch is CORS-mode, so a font URL seeds the response to a request carrying
    // the document origin; offline replay finds it under the CORS cache key.
    let font_url = [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| url.ends_with(ext));
    dui_built_css::remote::store(
        cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: content_type.map(str::to_owned),
            access_control_allow_origin: Some("*".to_owned()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: sha256.clone(),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("seed remote cache");
    sha256
}

pub(crate) fn seed_remote_cache(
    cache: &Path,
    url: &str,
    content_type: &str,
    body: &[u8],
) -> String {
    seed_remote_cache_typed(cache, url, Some(content_type), body)
}

pub(crate) fn generated_sfnt(advance: u16) -> Vec<u8> {
    let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
    cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
    let [high, low] = advance.to_be_bytes();
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[35] = 2;
    let tables = [
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
        (b"maxp", vec![0, 0, 80, 0, 0, 2]),
    ];
    let mut data = vec![0; 12 + 16 * tables.len()];
    data[1] = 1;
    data[5] = tables.len() as u8;
    for (i, (tag, table)) in tables.into_iter().enumerate() {
        let start = 12 + 16 * i;
        let offset = data.len() as u32;
        data[start..start + 4].copy_from_slice(tag);
        data[start + 8..start + 12].copy_from_slice(&offset.to_be_bytes());
        data[start + 12..start + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
        data.extend(table);
    }
    data
}

pub(crate) const REMOTE_SHEET: &str = "https://styles.example.test/remote.css";

pub(crate) const REMOTE_FONT: &str = "https://styles.example.test/files/remote.woff2";

pub(crate) fn write_remote_stylesheet_fixture(root: &Path) {
    write_fixture(root, &runtime_target_script(""));
    fs::write(
        root.join("project/dist/assets/first.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("first css");
    insert_head_fixture_markup(
        root,
        &format!(
            r#"<link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="{REMOTE_SHEET}">"#
        ),
    );
}

pub(crate) const REMOTE_RUNTIME_PRIMARY: &str = "https://cdn.example.test/runtime-primary.json";

pub(crate) const REMOTE_RUNTIME_FALLBACK: &str = "https://cdn.example.test/runtime-fallback.json";

pub(crate) fn runtime_remote_fallback_script() -> String {
    r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'runtime remote fixture';
document.body.appendChild(main);
let primarySettled = false;
fetch('__PRIMARY__').then((response) => response.json()).then(() => {
  primarySettled = true;
  main.setAttribute('data-primary', 'loaded');
}).catch(() => {});
setTimeout(() => {
  if (!primarySettled) fetch('__FALLBACK__').then((response) => response.json()).catch(() => {});
}, 0);
"#
    .replace("__PRIMARY__", REMOTE_RUNTIME_PRIMARY)
    .replace("__FALLBACK__", REMOTE_RUNTIME_FALLBACK)
}

pub(crate) fn run_expand_offline_with_home(
    root: &Path,
    out: &Path,
    cache: &Path,
    home: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .env("DUI_REMOTE_CACHE", cache)
        .env("HOME", home)
        .arg("--offline")
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--inputs")
        .arg(root.join("inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status":"not-json",
                "stderr":String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}
