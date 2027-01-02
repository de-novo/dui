//! Count the distinct font files in the resulting archive, including the mapped stylesheets.

use super::{BTreeSet, FontFace, FontSource};

/// Rebuilt linked stylesheets replace their older faces before copying any bytes.
pub(super) fn keeps(face: &FontFace, replaced: &BTreeSet<&String>) -> bool {
    face.stylesheet
        .as_ref()
        .is_none_or(|name| !replaced.contains(name))
}

/// Keep the source locations of fonts that cannot travel with this picture. The archive
/// copies each content address once, across all its owners.
pub(super) fn fit_in_archive(
    current: &[FontFace],
    faces: &mut [FontFace],
    replaced: &BTreeSet<&String>,
) {
    let mut budget = crate::expand_font_assets::MAX_TOTAL_FONT_BYTES;
    let mut assets = BTreeSet::new();
    let retained = current.iter().filter(|face| keeps(face, replaced));
    for source in retained.flat_map(|face| &face.sources) {
        if let FontSource::Asset { asset, bytes, .. } = source
            && assets.insert(asset.clone())
        {
            budget = budget.saturating_sub(*bytes);
        }
    }
    for source in faces.iter_mut().flat_map(|face| &mut face.sources) {
        let FontSource::Asset {
            asset,
            bytes,
            path,
            format,
            tech,
            license,
            ..
        } = source
        else {
            continue;
        };
        if assets.contains(asset) {
            continue;
        }
        if let Some(left) = budget.checked_sub(*bytes) {
            assets.insert(asset.clone());
            budget = left;
        } else {
            *source = FontSource::Unavailable {
                path: std::mem::take(path),
                format: format.take(),
                tech: std::mem::take(tech),
                license: license.take(),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::{Location, Origin};

    fn face(sheet: &str, key: char) -> FontFace {
        let digest = key.to_string().repeat(64);
        FontFace {
            id: format!("{sheet}#7"),
            family: "Shop".into(),
            style: None,
            weight: None,
            stretch: None,
            display: None,
            unicode_range: None,
            order: None,
            settings: Default::default(),
            stylesheet: Some(sheet.into()),
            stylesheet_sha256: None,
            screen_evidence: None,
            sources: vec![FontSource::Asset {
                path: format!("public/{key}.woff2"),
                asset: format!("asset-{digest}.woff2"),
                sha256: digest,
                bytes: 4 * 1024 * 1024,
                format: Some("woff2".to_owned()),
                tech: vec![],
                license: None,
            }],
            origin: Origin::Syntax,
            location: Location {
                file: sheet.into(),
                line: 1,
                column: 8,
                start: 7,
                end: 80,
            },
        }
    }

    #[test]
    fn a_rebuilt_sheet_releases_only_the_assets_it_owned_alone() {
        let old = [
            face("base.css", 'a'),
            face("also.css", 'a'),
            face("extra.css", 'b'),
            face("built.css", 'c'),
        ];
        let built = String::from("built.css");
        let mut changed = [
            face(&built, 'd'),
            face("inline.css", 'd'),
            face("last.css", 'e'),
        ];
        let mut clean = changed.clone();
        fit_in_archive(&old[..3], &mut clean, &BTreeSet::new());
        fit_in_archive(&old, &mut changed, &BTreeSet::from([&built]));
        assert_eq!(changed, clean);
        assert!(matches!(changed[0].sources[0], FontSource::Asset { .. }));
        assert!(matches!(changed[1].sources[0], FontSource::Asset { .. }));
        assert!(
            matches!(&changed[2].sources[0], FontSource::Unavailable { path, format: Some(format), .. } if path=="public/e.woff2" && format=="woff2")
        );

        let mut shared = old.to_vec();
        shared.push(face("retained.css", 'c'));
        let mut changed = [face(&built, 'd')];
        fit_in_archive(&shared, &mut changed, &BTreeSet::from([&built]));
        assert!(matches!(
            changed[0].sources[0],
            FontSource::Unavailable { .. }
        ));
    }
}
