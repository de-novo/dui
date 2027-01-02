//! Read a single supported font rule from executed CSS. The sheet owner supplies the bytes.
use super::font_faces::font_family_norm;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(super) fn one_url(src: &str) -> Option<(String, Option<String>)> {
    let entries = dui_css::fonts::parse_font_src(src);
    let [
        dui_css::fonts::FontSrc {
            url: Some(raw),
            format,
            local: None,
            tech,
        },
    ] = entries.as_slice()
    else {
        return None;
    };
    if !tech.is_empty() {
        return None;
    }
    // Reject extra functions and unsupported hints instead of dropping them.
    let (token, rest) = src.trim().strip_prefix("url(")?.split_once(')')?;
    let matches_token = |token: &str, expected: &str| {
        token == expected || token == format!("'{expected}'") || token == format!("\"{expected}\"")
    };
    if !matches_token(token.trim(), raw)
        || match format.as_deref() {
            None => !rest.trim().is_empty(),
            Some(hint) => !rest
                .trim()
                .strip_prefix("format(")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|arg| matches_token(arg.trim(), hint)),
        }
    {
        return None;
    }
    Some((raw.to_owned(), format.clone()))
}

/// The descriptors of a rule that the model can state exactly; none for any other rule.
fn exact_descriptors<'a>(
    rule: &'a dui_css::fonts::FontFaceRule,
    body: &str,
) -> Option<&'a BTreeMap<String, String>> {
    let text = body.get(rule.location.start as usize..rule.location.end as usize)?;
    let (name, _) = text.split_once('{')?;
    let known = rule.descriptors.keys().all(|key| {
        matches!(
            key.as_str(),
            "font-family"
                | "src"
                | "font-weight"
                | "font-style"
                | "font-stretch"
                | "font-display"
                | "unicode-range"
                | "size-adjust"
                | "ascent-override"
                | "descent-override"
                | "line-gap-override"
                | "font-feature-settings"
                | "font-variation-settings"
        )
    });
    (known && name.trim().eq_ignore_ascii_case("@font-face")).then_some(&rule.descriptors)
}

/// The face a rule declares, or none when its family or its one source is not proven.
pub(super) fn declared_face(
    rule: &dui_css::fonts::FontFaceRule,
    body: &str,
    path: &str,
    stylesheet: &str,
    digest: &str,
    media: Option<&String>,
    resolve: impl FnOnce(&str) -> Option<sm::FontSource>,
) -> Option<sm::FontFace> {
    let d = exact_descriptors(rule, body)?;
    let family = font_family_norm(d.get("font-family")?);
    if family.is_empty() {
        return None;
    }
    let source = resolve(d.get("src")?)?;
    Some(sm::FontFace {
        id: format!("{path}#font-face-{:010}", rule.start),
        order: None,
        settings: sm::FontFaceSettings::from_descriptors(|name| d.get(name).cloned()),
        family,
        style: d.get("font-style").cloned(),
        weight: d.get("font-weight").cloned(),
        stretch: d.get("font-stretch").cloned(),
        display: d.get("font-display").cloned(),
        unicode_range: d.get("unicode-range").cloned(),
        stylesheet: Some(stylesheet.to_owned()),
        stylesheet_sha256: Some(digest.to_owned()),
        screen_evidence: Some(sm::FontFaceScreenEvidence {
            status: sm::FontFaceScreenApplicability::Applies,
            media: media.cloned(),
            owner_has_event_handler: None,
            reason: None,
        }),
        sources: vec![source],
        origin: sm::Origin::Syntax,
        location: rule.location.clone(),
    })
}
