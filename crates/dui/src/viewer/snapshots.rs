//! Owns how saved HTML and executed assets are served without giving them the viewer's origin.

use std::{fs, path::Path};

pub(super) fn execution_asset(root: &Path, name: &str) -> Option<(Vec<u8>, &'static str)> {
    if !crate::snapshot_assets::is_asset_name(name) {
        return None;
    }
    let media = crate::snapshot_assets::media_type(name)?;
    let root = root.canonicalize().ok()?;
    let path = root.join(name).canonicalize().ok()?;
    if path.parent() != Some(root.as_path()) || !path.is_file() {
        return None;
    }
    fs::read(path).ok().map(|bytes| (bytes, media))
}

/// The policy an HTML snapshot is served with: no scripts, only inline styles, images and fonts
/// from `data:` or the run's shared assets on this server, and a sandbox even when opened
/// directly. The sandbox makes the document's origin opaque, so the server is named explicitly.
pub(super) fn snapshot_policy(host: &str) -> String {
    format!(
        "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data: http://{host}/archive/; font-src data: http://{host}/archive/; sandbox\r\nX-Content-Type-Options: nosniff\r\n"
    )
}

/// Resolve the snapshot's shared asset names against the run it belongs to.
pub(super) fn with_asset_base(html: &[u8], run_key: &str) -> Vec<u8> {
    let base = format!(
        "<base href=\"/archive/r/{}/\">",
        percent_encode_segment(run_key)
    );
    let head = html
        .windows(6)
        .position(|w| w.eq_ignore_ascii_case(b"<head>"))
        .map_or(0, |at| at + 6);
    let mut out = Vec::with_capacity(html.len() + base.len());
    out.extend_from_slice(&html[..head]);
    out.extend_from_slice(base.as_bytes());
    out.extend_from_slice(&html[head..]);
    out
}

fn percent_encode_segment(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{execution_asset, snapshot_policy, with_asset_base};
    use std::fs;

    #[test]
    fn snapshots_resolve_assets_within_their_run() {
        let html = br#"<!DOCTYPE html><html><HEAD><style>@font-face{src:url("asset-a.woff2")}</style></HEAD></html>"#;
        let served = String::from_utf8(with_asset_base(html, "main/a b")).unwrap_or_default();
        assert!(
            served.starts_with(
                r#"<!DOCTYPE html><html><HEAD><base href="/archive/r/main%2Fa%20b/"><style>"#
            ),
            "{served}"
        );
        let headless = with_asset_base(b"<p>x</p>", "k");
        assert!(headless.starts_with(br#"<base href="/archive/r/k/"><p>"#));
        assert!(
            snapshot_policy("127.0.0.1:4000")
                .contains("font-src data: http://127.0.0.1:4000/archive/;")
        );
    }

    #[test]
    fn execution_assets_are_flat_content_addressed_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let name = format!("asset-{}.png", "0".repeat(64));
        fs::write(dir.path().join(&name), b"png-bytes").expect("asset");
        assert_eq!(
            execution_asset(dir.path(), &name),
            Some((b"png-bytes".to_vec(), "image/png"))
        );
        assert!(execution_asset(dir.path(), "missing.png").is_none());
        assert!(execution_asset(dir.path(), "../asset.png").is_none());
    }
}
