//! Resolve only the unmounted URLs supplied by the served stylesheet verifier.

use super::source::{FontFiles, percent_decode_path};
use super::{SheetFonts, project_sheet_path};
use dui_core::source_model as m;
use std::fs;
use std::path::{Path, PathBuf};

/// Materialize verified faces from the app's public directory, retaining their sheet evidence.
/// The caller owns the stylesheets and their load order.
pub fn fonts_in_public(root: &Path, app: &Path, faces: Vec<m::FontFace>) -> SheetFonts {
    let mut out = SheetFonts::default();
    let (Ok(root), Ok(app)) = (root.canonicalize(), app.canonicalize()) else {
        return out;
    };
    let Ok(member) = app.strip_prefix(&root) else {
        return out;
    };
    // A model path must round-trip without changing a workspace member's name.
    if root.join(project_sheet_path(member)) != app {
        return out;
    }
    let mut diagnostics = Vec::new();
    let mut files = FontFiles::new(&root, app.join("public"), &mut diagnostics);
    for mut face in faces {
        let [
            m::FontSource::External {
                url,
                format,
                tech,
                asset: None,
                sha256: None,
                bytes: None,
                retrieved_url: None,
                license: None,
            },
        ] = face.sources.as_slice()
        else {
            continue;
        };
        if !tech.is_empty() {
            continue;
        }
        let Some(relative) = public_path(url, format.as_deref()) else {
            continue;
        };
        let path = project_sheet_path(&member.join(&relative));
        match exact_file(&app, &relative) {
            Some(false) => out.missing.push(path),
            Some(true) => {
                let Some(mut source) = files.local_file(path, None, &face.location) else {
                    continue;
                };
                // The cache identifies a file. The hint belongs to this particular rule.
                if let m::FontSource::Asset { format: hint, .. } = &mut source {
                    hint.clone_from(format);
                    face.sources = vec![source];
                    out.faces.push(face);
                }
            }
            None => {}
        }
    }
    out.missing.sort();
    out.missing.dedup();
    out
}

fn public_path(url: &str, format: Option<&str>) -> Option<PathBuf> {
    let mut path = PathBuf::from("public");
    for raw in url.strip_prefix('/')?.split(['?', '#']).next()?.split('/') {
        let part = percent_decode_path(raw)?;
        if matches!(part.as_str(), "" | "." | "..")
            || part.contains(['/', '\\', ':', '?', '#', '%'])
            || part.chars().any(char::is_control)
        {
            return None;
        }
        path.push(part);
    }
    let expected = match path.extension()?.to_str()? {
        "woff2" => "woff2",
        "woff" => "woff",
        "ttf" => "truetype",
        "otf" => "opentype",
        _ => return None,
    };
    format
        .is_none_or(|hint| hint.eq_ignore_ascii_case(expected))
        .then_some(path)
}

/// False means a component has yet to arrive. Reject aliases, links and other errors.
fn exact_file(app: &Path, relative: &Path) -> Option<bool> {
    let mut path = app.to_owned();
    for part in relative {
        path.push(part);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(false),
            Err(_) => return None,
        };
        if metadata.is_symlink() || path.canonicalize().ok()?.as_os_str() != path.as_os_str() {
            return None;
        }
    }
    path.is_file().then_some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(url: &str, format: Option<&str>) -> m::FontFace {
        m::FontFace {
            id: "served#7".into(),
            family: "Shop".into(),
            order: Some(7),
            style: None,
            weight: Some("300 700".into()),
            stretch: None,
            display: None,
            unicode_range: None,
            settings: Default::default(),
            stylesheet: Some("assets/site.css".into()),
            stylesheet_sha256: Some("a".repeat(64)),
            screen_evidence: Some(m::static_font_sheet_screen_evidence(Some("screen"), false)),
            origin: m::Origin::Syntax,
            location: m::Location {
                file: "assets/site.css".into(),
                line: 1,
                column: 8,
                start: 7,
                end: 80,
            },
            sources: vec![m::FontSource::External {
                url: url.into(),
                format: format.map(str::to_owned),
                tech: vec![],
                asset: None,
                sha256: None,
                bytes: None,
                retrieved_url: None,
                license: None,
            }],
        }
    }

    #[test]
    fn watches_missing_member_public_folders_then_preserves_each_rule() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let app = root.path().join("apps/shop");
        for dir in ["src", "dist"] {
            fs::create_dir_all(app.join(dir).join("fonts"))?;
            fs::write(app.join(dir).join("fonts/Shop.woff2"), b"wOF2namesake")?;
        }
        let url = "/fonts/Shop.woff2?v=1";
        let mut second = face(url, Some("woff2"));
        second.id = "served#8".into();
        second.order = Some(8);
        let faces = vec![face(url, None), second];
        let path = "apps/shop/public/fonts/Shop.woff2";
        let missing = fonts_in_public(root.path(), &app, faces.clone());
        assert!(missing.faces.is_empty());
        assert_eq!(missing.missing, [path]);
        fs::create_dir_all(app.join("public/fonts"))?;
        fs::write(root.path().join(path), b"wOF2shop")?;
        let result = fonts_in_public(root.path(), &app, faces.clone());
        assert!(result.files.is_empty() && result.missing.is_empty());
        assert_eq!(result.faces.len(), 2);
        for (mut actual, expected) in result.faces.into_iter().zip(faces) {
            let [
                m::FontSource::Asset {
                    path: found,
                    bytes: 8,
                    format,
                    ..
                },
            ] = actual.sources.as_slice()
            else {
                panic!("expected public font");
            };
            assert_eq!(found, path);
            assert_eq!(
                format.as_deref(),
                (expected.order == Some(8)).then_some("woff2")
            );
            actual.sources.clone_from(&expected.sources);
            assert_eq!(actual, expected);
        }
        Ok(())
    }

    #[test]
    fn rejects_aliases_escapes_hints_and_invalid_bytes() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join("public/fonts"))?;
        fs::write(root.join("public/fonts/Shop.woff2"), b"wOF2")?;
        fs::write(root.join("Shop.woff2"), b"wOF2")?;
        fs::write(root.join("public/bad.woff2"), b"wOFF")?;
        let big = root.join("public/big.woff2");
        fs::write(&big, b"wOF2")?;
        fs::File::options()
            .write(true)
            .open(big)?
            .set_len(4 * 1024 * 1024 + 1)?;
        let mut faces = [
            "/fonts/shop.woff2",
            "/Fonts/Shop.woff2",
            "/../Shop.woff2",
            "/%2e%2e/Shop.woff2",
            "/fonts%2fShop.woff2",
            "/fonts%5CShop.woff2",
            "//fonts/Shop.woff2",
            "https://example.invalid/Shop.woff2",
            "fonts/Shop.woff2",
            "/big.woff2",
            "/bad.woff2",
        ]
        .map(|url| face(url, None))
        .to_vec();
        let url = "/fonts/Shop.woff2";
        faces.push(face(url, Some("woff")));
        let mut hinted = face(url, None);
        hinted.sources[0].set_tech(vec!["variations".into()]);
        faces.push(hinted);
        assert!(fonts_in_public(root, root, faces).faces.is_empty());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_public_and_nested_links_even_inside_workspace() -> std::io::Result<()> {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("src"))?;
        fs::write(root.join("src/Shop.woff2"), b"wOF2")?;
        symlink("src", root.join("public"))?;
        let check = |url| {
            let result = fonts_in_public(root, root, vec![face(url, None)]);
            assert!(result.faces.is_empty() && result.missing.is_empty());
        };
        check("/Shop.woff2");
        fs::remove_file(root.join("public"))?;
        fs::create_dir(root.join("public"))?;
        symlink("../src", root.join("public/fonts"))?;
        check("/fonts/Shop.woff2");
        check("/fonts/Absent.woff2");
        Ok(())
    }
}
