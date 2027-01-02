//! Check the actual pair imported by Trunk before replacing a working viewer.
use crate::Result;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha384};
use std::{fs, path::Path};

fn asset(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let mut path = dir.to_path_buf();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if matches!(part, "" | "." | "..") || part.contains(['\\', ':']) {
            return Err(format!("expected a relative viewer asset, got {name}").into());
        }
        path.push(part);
        let meta = path.symlink_metadata()?;
        let valid = if parts.peek().is_some() {
            meta.is_dir()
        } else {
            meta.is_file()
        };
        if !valid {
            return Err(format!("expected regular viewer asset {}", path.display()).into());
        }
    }
    Ok(fs::read(path)?)
}

// The script and Wasm names have independent hashes. The preload digests
// in the pinned Trunk output bind each name to the file we are installing.
fn checked_asset(dir: &Path, index: &str, name: &str) -> Result<Vec<u8>> {
    let bytes = asset(dir, name)?;
    let digest = STANDARD.encode(Sha384::digest(&bytes));
    let href = format!(r#"href="./{name}""#);
    let integrity = format!(r#"integrity="sha384-{digest}""#);
    let mut tags = index
        .split("<link ")
        .skip(1)
        .filter_map(|s| s.split_once('>').map(|(tag, _)| tag))
        .filter(|s| s.split_ascii_whitespace().any(|attr| attr == href));
    if !tags
        .next()
        .is_some_and(|s| s.split_ascii_whitespace().any(|attr| attr == integrity))
        || tags.next().is_some()
    {
        return Err(format!("missing or inconsistent Trunk integrity for {name}").into());
    }
    Ok(bytes)
}

pub(super) fn viewer(dir: &Path) -> Result<(String, Vec<u8>)> {
    if !dir.symlink_metadata()?.is_dir() {
        return Err("expected a staged viewer directory".into());
    }
    let index = String::from_utf8(asset(dir, "index.html")?)?;
    let module = regex::Regex::new(
        r#"(?s)<script type="module">\s*import init, \* as bindings from '\./(dui-render-gpui-web-[a-f0-9]+\.js)';\s*const wasm = await init\(\{ module_or_path: '\./(dui-render-gpui-web-[a-f0-9]+_bg\.wasm)' \}\);"#,
    )?;
    let refs = module
        .captures(&index)
        .ok_or("index.html lacks relative GPUI module and Wasm initialization")?;
    let glue = String::from_utf8(checked_asset(dir, &index, &refs[1])?)?;
    // Check the entry points emitted by the pinned wasm-bindgen CLI. Checking
    // only the export line also accepts bindings that are never defined.
    for declaration in [
        "function initSync(module) {",
        "async function __wbg_init(module_or_path) {",
        "wasm.__wbindgen_start();",
        "export { initSync, __wbg_init as default };",
    ] {
        if !glue.lines().any(|line| line.trim() == declaration) {
            return Err(format!("missing wasm-bindgen initializer in {}", &refs[1]).into());
        }
    }
    // The viewer no longer needs a bridge snippet. Any generated snippet
    // must still have a matching preload, and vice versa.
    let import = regex::Regex::new(r#"^import .+ from "\./(snippets/[^"]+\.js)";?$"#)?;
    let preload = regex::Regex::new(r#"href="\./(snippets/[^"]+\.js)""#)?;
    let mut pending = preload
        .captures_iter(&index)
        .map(|capture| capture[1].to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    for line in glue.lines().filter(|line| line.starts_with("import ")) {
        let snippet = import
            .captures(line)
            .ok_or("unexpected wasm-bindgen import")?;
        checked_asset(dir, &index, &snippet[1])?;
        pending.remove(&snippet[1]);
    }
    if !pending.is_empty() {
        return Err("unreferenced GPUI snippet preload".into());
    }
    let bytes = checked_asset(dir, &index, &refs[2])?;
    if super::wasm::has_start_export(&bytes) != Some(true) {
        return Err(format!("invalid GPUI Wasm module {}", &refs[2]).into());
    }
    Ok((refs[2].to_owned(), bytes))
}
