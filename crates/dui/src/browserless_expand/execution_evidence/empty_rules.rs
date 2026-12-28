//! Evidence from a complete execution with no author style rules. The original
//! inventory is still available here, before the live table replaces it.

use crate::browserless_expand::runtime_stylesheets::ReadCascade;
use dui_core::source_model::{self as sm, StyleEvidenceKind as Kind};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn record(
    model: &mut sm::SourceModel,
    component: &str,
    url: Option<&str>,
    base_url: &str,
    output: &Value,
    cascade: Option<&ReadCascade>,
) {
    let Some(document) = &mut model.document_style else {
        return;
    };
    let target = url.and_then(|url| {
        dui_expand::document_route::unique_document_screen(&model.screens, component, url)
    });
    for evidence in &mut document.style_evidence {
        // This fact belongs to the current document. Rebinding after navigation
        // must not leave an earlier observation on the previous screen.
        evidence
            .observed
            .retain(|kind| *kind != Kind::NoAuthorStyleRules);
        if !target.is_some_and(|screen| screen.id == evidence.screen) {
            continue;
        }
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
            .is_some_and(|sheets| accounts_for(evidence, sheets, base_url))
        {
            evidence.observed.push(Kind::NoAuthorStyleRules);
        }
    }
}

/// Adding or removing a base element can retarget a link without rewriting its
/// attribute. Match the inventory, the original owner and the actual lookup.
fn same_link(sheet: &Value, href: &str, base_url: &str) -> bool {
    let resolve = |base: &str| url::Url::parse(base).ok()?.join(href).ok();
    let Some(expected) = resolve(base_url) else {
        return false;
    };
    sheet["initialHref"] == href
        && sheet["initialBaseURI"].as_str().and_then(resolve).as_ref() == Some(&expected)
        && sheet["resolvedHref"] == expected.as_str()
}

/// A different readable sheet cannot account for an original link or style block.
fn accounts_for(evidence: &sm::ScreenStyleEvidence, sheets: &[Value], base_url: &str) -> bool {
    let mut links = BTreeMap::<&str, usize>::new();
    let initial = sheets
        .iter()
        .filter(|sheet| sheet["initial"] == true)
        .count() as u64;
    let mut ranges = BTreeSet::new();
    let mut has_style = false;
    for sheet in sheets {
        if sheet["status"] != "readable" || !sheet["cssText"].is_string() {
            return false;
        }
        match (sheet["kind"].as_str(), sheet["initial"].as_bool()) {
            (Some("link" | "style"), Some(true))
                if sheet["initialOwnerCount"].as_u64() != Some(initial) =>
            {
                return false;
            }
            (Some("link"), Some(true)) => {
                let Some(href) = sheet["href"].as_str().filter(|href| !href.is_empty()) else {
                    return false;
                };
                if !same_link(sheet, href, base_url) {
                    return false;
                }
                *links.entry(href).or_default() += 1;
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
                Some(href) => links.get_mut(href).is_some_and(|count| {
                    if *count == 0 {
                        return false;
                    }
                    *count -= 1;
                    true
                }),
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
        record(
            model,
            "page",
            Some("https://dui.local/"),
            "https://dui.local/",
            &output,
            cascade.as_ref(),
        );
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
    fn navigation_and_ambiguous_templates_do_not_reuse_proof() {
        let mut model = model();
        let output = json!({"stylesheets":[]});
        let cascade = runtime_stylesheet_cascade(&output, &Default::default());
        let selected = |model: &sm::SourceModel| {
            model
                .document_style
                .as_ref()
                .expect("document")
                .style_evidence
                .iter()
                .filter(|e| e.observed.contains(&Kind::NoAuthorStyleRules))
                .map(|e| e.screen.clone())
                .collect::<Vec<_>>()
        };
        observe(&mut model, output.clone());
        assert_eq!(selected(&model), ["s0"]);
        for url in [
            "https://dui.local/orders/",
            "https://dui.local/#/orders?show=1",
        ] {
            record(
                &mut model,
                "page",
                Some(url),
                "https://dui.local/",
                &output,
                cascade.as_ref(),
            );
            assert_eq!(selected(&model), ["s1"]);
        }
        model.screens[1].route_template = Some("/products/:id".into());
        let product = Some("https://dui.local/products/1");
        record(
            &mut model,
            "page",
            product,
            "https://dui.local/",
            &output,
            cascade.as_ref(),
        );
        assert_eq!(selected(&model), ["s1"]);
        model.screens[0].route_template = Some("/products/[id]".into());
        record(
            &mut model,
            "page",
            product,
            "https://dui.local/",
            &output,
            cascade.as_ref(),
        );
        assert!(selected(&model).is_empty());
        for url in [None, Some("bad URL"), Some("https://dui.local/other")] {
            observe(&mut model, output.clone());
            record(
                &mut model,
                "page",
                url,
                "https://dui.local/",
                &output,
                cascade.as_ref(),
            );
            assert!(selected(&model).is_empty());
        }
    }

    #[test]
    fn a_partial_list_of_inline_blocks_is_not_an_empty_cascade() {
        let mut model = model();
        let input = &mut model
            .document_style
            .as_mut()
            .expect("document")
            .style_evidence[0];
        input.observed.push(Kind::StyleElement);
        for (start, end) in [(7, 18), (33, 50)] {
            input.readable_stylesheets.push(sm::ReadableStylesheet {
                file: Some("index.html".into()),
                source_start: Some(start),
                source_end: Some(end),
                ..Default::default()
            });
        }
        let block = |start, end| {
            json!({
                "kind":"style", "status":"readable", "initial":true, "initialOwnerCount":2,
                "sourceStartByte":start, "sourceEndByte":end, "cssText":""
            })
        };
        observe(
            &mut model,
            json!({"stylesheets":[block(7,18), block(33,50)]}),
        );
        assert!(hints(&model).contains(&Kind::NoAuthorStyleRules));
        for list in [
            vec![block(7, 18)],
            vec![block(33, 50)],
            vec![block(7, 18), block(7, 18)],
        ] {
            observe(&mut model, json!({"stylesheets":list}));
            assert!(!hints(&model).contains(&Kind::NoAuthorStyleRules));
        }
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
    fn a_settled_route_cannot_redefine_the_original_sheet() {
        let sheet = json!({
            "initialHref":"app.css",
            "initialBaseURI":"https://dui.local/other/",
            "resolvedHref":"https://dui.local/other/app.css"
        });
        assert!(same_link(
            &sheet,
            "app.css",
            "https://dui.local/other/index.html"
        ));
        assert!(!same_link(&sheet, "app.css", "https://dui.local/"));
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
            {"kind":"link","initial":true,"initialOwnerCount":2,"status":"readable","href":"/app.css","initialHref":"/app.css","initialBaseURI":"https://dui.local/","resolvedHref":"https://dui.local/app.css","cssText":""},
            {"kind":"style","initial":true,"initialOwnerCount":2,"status":"readable","sourceStartByte":8,"sourceEndByte":20,"cssText":"/* empty */"}
        ]});
        for (index, key, other) in [
            (0, "href", json!("/other.css")),
            (0, "initialHref", json!("/old.css")),
            (0, "initialBaseURI", json!("https://other.invalid/")),
            (0, "resolvedHref", json!("https://dui.local/other/app.css")),
            (0, "initialOwnerCount", json!(3)),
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
