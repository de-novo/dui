//! Evidence from a complete execution with no author style rules. The original
//! inventory is still available here, before the live table replaces it.

use crate::browserless_expand::{routes::screen_matches_route, runtime_stylesheets::ReadCascade};
use dui_core::source_model::{self as sm, StyleEvidenceKind as Kind};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn record(
    model: &mut sm::SourceModel,
    component: &str,
    route: Option<&str>,
    output: &Value,
    cascade: Option<&ReadCascade>,
) {
    let Some(document) = &mut model.document_style else {
        return;
    };
    let mut targets = model.screens.iter().filter(|screen| {
        screen.component == component
            && route.is_none_or(|route| screen_matches_route(screen, route))
    });
    let target = targets.next().filter(|_| targets.next().is_none());
    for evidence in &mut document.style_evidence {
        if !target.is_some_and(|screen| screen.id == evidence.screen) {
            continue;
        }
        evidence
            .observed
            .retain(|kind| *kind != Kind::NoAuthorStyleRules);
        if evidence.observed.is_empty()
            || evidence.observed.contains(&Kind::IncompleteDocument)
            || evidence.observed.contains(&Kind::StylesheetImport)
            || !evidence.unreadable_stylesheets.is_empty()
            || !document.external_stylesheets.is_empty()
        {
            continue;
        }
        if cascade.is_some_and(|(table, drops)| {
            table.rules.is_empty()
                && table.unknown_sheets.is_empty()
                && table.match_limits.is_empty()
                && drops.is_empty()
        }) && output
            .get("stylesheets")
            .and_then(Value::as_array)
            .is_some_and(|sheets| accounts_for(evidence, sheets))
        {
            evidence.observed.push(Kind::NoAuthorStyleRules);
        }
    }
}

/// A different readable sheet cannot account for an original link or style block.
fn accounts_for(evidence: &sm::ScreenStyleEvidence, sheets: &[Value]) -> bool {
    let mut links = BTreeSet::new();
    let mut ranges = BTreeSet::new();
    let mut has_style = false;
    for sheet in sheets {
        if sheet["status"] != "readable" || !sheet["cssText"].is_string() {
            return false;
        }
        match (sheet["kind"].as_str(), sheet["initial"].as_bool()) {
            (Some("link"), Some(true)) => {
                for key in ["href", "resolvedHref"] {
                    if let Some(url) = sheet[key].as_str().filter(|url| !url.is_empty()) {
                        links.insert(url);
                    }
                }
            }
            (Some("style"), Some(true)) => {
                has_style = true;
                if let (Some(start), Some(end)) = (
                    sheet["sourceStartByte"].as_u64(),
                    sheet["sourceEndByte"].as_u64(),
                ) {
                    ranges.insert((start, end));
                }
            }
            (Some("link" | "style" | "adopted"), Some(false)) => {}
            _ => return false,
        }
    }
    (!evidence.observed.contains(&Kind::StylesheetLink) || !links.is_empty())
        && (!evidence.observed.contains(&Kind::StyleElement) || has_style)
        && evidence
            .readable_stylesheets
            .iter()
            .all(|sheet| match sheet.href.as_deref() {
                Some(href) => links.contains(href),
                None => sheet
                    .source_start
                    .zip(sheet.source_end)
                    .is_some_and(|(start, end)| {
                        ranges.contains(&(u64::from(start), u64::from(end)))
                    }),
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browserless_expand::{
        runtime_stylesheets::runtime_stylesheet_cascade, test_support::screens_model,
    };
    use serde_json::json;

    fn model() -> sm::SourceModel {
        let mut model = screens_model(&[("/", "page"), ("/orders", "page"), ("/other", "other")]);
        model.document_style = serde_json::from_value(json!({
            "styleEvidence": [
                {"screen":"s0","observed":["class-attribute","unproven-script"]},
                {"screen":"s1","observed":["unproven-script"]},
                {"screen":"s2","observed":["unproven-script"]}
            ]
        }))
        .expect("screen hints");
        model
    }

    fn observe(model: &mut sm::SourceModel, output: Value) {
        let cascade = runtime_stylesheet_cascade(&output, &Default::default());
        record(model, "page", Some("/"), &output, cascade.as_ref());
    }

    fn hints(model: &sm::SourceModel) -> &[Kind] {
        &model
            .document_style
            .as_ref()
            .expect("document")
            .style_evidence[0]
            .observed
    }

    #[test]
    fn an_empty_inventory_is_evidence_for_only_this_screen_and_this_snapshot() {
        let mut model = model();
        let before = model.document_style.clone().expect("initial");
        for _ in 0..2 {
            observe(&mut model, json!({"stylesheets":[]}));
        }
        assert_eq!(
            hints(&model),
            [
                Kind::ClassAttribute,
                Kind::UnprovenScript,
                Kind::NoAuthorStyleRules
            ]
        );
        assert_eq!(
            model.document_style.as_ref().expect("after").style_evidence[1..],
            before.style_evidence[1..]
        );
        observe(&mut model, json!({}));
        assert_eq!(model.document_style, Some(before));
    }

    #[test]
    fn omitted_unreadable_or_unparsed_input_cannot_prove_an_empty_cascade() {
        let mut model = model();
        for sheet in [
            json!(null),
            json!({"status":"readable","cssText":""}),
            json!({"kind":"style","initial":true,"status":"readable"}),
            json!({"kind":"link","initial":true,"status":"pending","cssText":""}),
            json!({"kind":"link","initial":true,"status":"unreadable"}),
            json!({"kind":"style","initial":false,"status":"readable","cssText":"@import 'missing.css';"}),
            json!({"kind":"style","initial":false,"status":"readable","cssText":"div { display: none }"}),
        ] {
            observe(&mut model, json!({"stylesheets":[]}));
            assert!(hints(&model).contains(&Kind::NoAuthorStyleRules));
            observe(&mut model, json!({"stylesheets":[sheet]}));
            assert!(
                !hints(&model).contains(&Kind::NoAuthorStyleRules),
                "{sheet}"
            );
        }
        for kind in [
            Kind::IncompleteDocument,
            Kind::StylesheetImport,
            Kind::StylesheetLink,
            Kind::StyleElement,
        ] {
            let mut partial = model.clone();
            partial
                .document_style
                .as_mut()
                .expect("document")
                .record_style_evidence("s0", Some(kind), None);
            observe(&mut partial, json!({"stylesheets":[]}));
            assert!(!hints(&partial).contains(&Kind::NoAuthorStyleRules));
        }
    }

    #[test]
    fn every_initial_stylesheet_needs_its_own_match() {
        let mut model = model();
        let input = &mut model
            .document_style
            .as_mut()
            .expect("document")
            .style_evidence[0];
        input
            .observed
            .extend([Kind::StylesheetLink, Kind::StyleElement]);
        input.readable_stylesheets = vec![
            sm::ReadableStylesheet {
                href: Some("/app.css".into()),
                ..Default::default()
            },
            sm::ReadableStylesheet {
                source_start: Some(8),
                source_end: Some(20),
                ..Default::default()
            },
        ];
        let complete = json!({"stylesheets":[
            {"kind":"link","initial":true,"status":"readable","href":"/app.css","cssText":""},
            {"kind":"style","initial":true,"status":"readable","sourceStartByte":8,"sourceEndByte":20,"cssText":"/* empty */"}
        ]});
        for (index, key, other) in [
            (0, "href", json!("/other.css")),
            (0, "initial", json!(false)),
            (1, "sourceStartByte", json!(7)),
            (1, "sourceEndByte", json!(21)),
        ] {
            observe(&mut model, complete.clone());
            assert!(hints(&model).contains(&Kind::NoAuthorStyleRules));
            let mut different = complete.clone();
            different["stylesheets"][index][key] = other;
            observe(&mut model, different);
            assert!(!hints(&model).contains(&Kind::NoAuthorStyleRules), "{key}");
        }
    }
}
