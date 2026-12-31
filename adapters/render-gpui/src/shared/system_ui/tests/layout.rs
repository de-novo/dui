//! Exercise the layout and card report with the same font axes and row width as
//! the compiled catalog. The controls are independent inline blocks.

use super::*;
use crate::{Card, RenderEnv};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn location() -> Value {
    json!({"file":"catalog","line":1,"column":1,"start":0,"end":1})
}

fn declaration(property: &str, value: Value) -> Value {
    json!({"property":property,"value":value,
           "from":{"syntax":"inline","text":"","location":location()}})
}

fn keyword(property: &str, value: &str) -> Value {
    declaration(property, json!({"kind":"keyword","value":value}))
}

fn length(property: &str, value: u32) -> Value {
    declaration(property, json!({"kind":"length","unit":"px","value":value}))
}

fn button(label: &str) -> Value {
    json!({
        "kind":"element","id":label,"tag":"button","location":location(),
        "style":[keyword("display","inline-block"), length("paddingTop",8), length("paddingBottom",8),
            length("paddingStart",16), length("paddingEnd",16), length("marginEnd",8)],
        "children":[{"kind":"text","id":format!("{label}/text"),"location":location(),
            "parts":[{"kind":"literal","value":label}]}]
    })
}

fn model(stack: &str, children: Value) -> Value {
    let axes = json!({"kind":"fontVariationAxes","axes":[
        {"tag":"opsz","value":16,"origin":"optical-sizing"},
        {"tag":"wdth","value":100,"origin":"font-matching"},
        {"tag":"wght","value":400,"origin":"font-matching"}
    ]});
    let root = json!({
        "kind":"element", "id":"panel", "tag":"main", "location":location(),
        "style":[keyword("display","block"), length("width",167), length("fontSize",16),
            length("lineHeight",24), keyword("fontFamily",stack), declaration("fontVariationAxes",axes)],
        "children":children,
    });
    json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
        "components":[{"id":"catalog","name":"Catalog","root":root,"location":location()}]})
}

fn page_face(model: &mut Value, range: &str) {
    let bytes = crate::web_faces()[0];
    let digest = format!("{:x}", Sha256::digest(bytes));
    let asset = format!("asset-{digest}.ttf");
    crate::page_fonts::provide_font_file(asset.clone(), bytes.into());
    model["documentStyle"] = json!({"fontFaces":[{
        "family":"Page", "id":"page-file","order":0, "origin":"syntax","location":location(),
        "stylesheet":"catalog","stylesheetSha256":"0".repeat(64),"unicodeRange":range,
        "screenEvidence":{"media":"","status":"applies"},
        "sources":[{"kind":"asset","format":"truetype","asset":asset,"path":"control.ttf",
            "sha256":digest,"bytes":bytes.len()}]
    }]});
}

fn report(card: &Card, model: &Value) -> Vec<String> {
    card.report(model)
        .unrenderable
        .iter()
        .filter(|issue| issue.property == "fontFamily" && issue.text == "system-ui")
        .map(|issue| issue.reason.clone())
        .collect()
}

#[test]
fn a_partial_page_face_keeps_its_glyphs_and_moves_only_the_following_text() {
    with_system(true, |system| {
        let text = "SRetryS";
        let mut input = model("Page, system-ui", json!([button(text)]));
        page_face(&mut input, "U+0053");
        let card =
            Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("layout");
        let label = &card.layout.tree.root.children[0].text_lines[0];
        let (runs, selected) = select_runs(&system, text, &label.style, true);
        assert_eq!(selected.keyword.len(), 1);
        assert_eq!(selected.keyword[0], 1..6);
        let original = web_line::shape(&system, text, 16.0, &runs);
        let (_, adjusted, reason) = shape(&system, text, (&label.style, 1.0), true, None);
        assert_eq!(reason, Substitution::HostAdvance);
        assert_eq!(original.x_for_index(0), adjusted.x_for_index(0));
        assert_eq!(original.x_for_index(1), adjusted.x_for_index(1));
        assert_eq!(original.font_id_for_index(0), adjusted.font_id_for_index(0));
        assert_eq!(original.font_id_for_index(6), adjusted.font_id_for_index(6));
        assert_eq!(
            adjusted.x_for_index(6) - adjusted.x_for_index(1),
            px(38.46875)
        );
        assert_eq!(
            original.width - original.x_for_index(6),
            adjusted.width - adjusted.x_for_index(6)
        );
        assert_eq!(label.width, f64::from(f32::from(adjusted.width)));
        assert_eq!(report(&card, &input).len(), 1);
    });
}

#[test]
fn shorter_advances_cannot_move_a_following_face_inside_the_last_cell() {
    with_system(false, |system| {
        let text = "SRetryS";
        let mut input = model("Page, system-ui", json!([button(text)]));
        page_face(&mut input, "U+0053");
        let card =
            Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("layout");
        let style = &card.layout.tree.root.children[0].text_lines[0].style;
        let (runs, selected) = select_runs(&system, text, style, true);
        let original = web_line::shape(&system, text, 16.0, &runs);
        let id = original.font_id_for_index(1).expect("packaged face");
        let last_cell = original.x_for_index(6) - original.x_for_index(5);
        let before = original.x_for_index(6) - original.x_for_index(1);
        let mut adjusted = original.clone();
        let width = f32::from(before) * 0.65;
        assert!(px(width) < before - last_cell);
        assert_eq!(
            apply(&mut adjusted, &selected.keyword, id, &style.font, |_| Some(
                width
            )),
            Substitution::HostAdvance
        );
        assert_eq!(adjusted.x_for_index(0), original.x_for_index(0));
        assert_eq!(adjusted.x_for_index(1), original.x_for_index(1));
        assert!((0..6).all(|i| adjusted.x_for_index(i) < adjusted.x_for_index(i + 1)));
        assert!(
            (f32::from(adjusted.x_for_index(6) - adjusted.x_for_index(5) - last_cell)).abs()
                < 0.0001
        );
        assert!(
            (f32::from(adjusted.x_for_index(6) - adjusted.x_for_index(1)) - width).abs() < 0.0001
        );
        let mut impossible = original.clone();
        assert_eq!(
            apply(&mut impossible, &selected.keyword, id, &style.font, |_| {
                Some(1.0)
            }),
            Substitution::PackagedAdvance
        );
        assert_eq!(impossible.width, original.width);
        for i in 0..=text.len() {
            assert_eq!(impossible.x_for_index(i), original.x_for_index(i));
        }
    });
}

#[test]
fn one_face_keeps_its_cluster_order_and_never_mutates_the_cached_line() {
    with_web_fonts(|system| {
        let style = style("system-ui");
        let text = "RetryRetryRetry";
        let (runs, selected) = select_runs(system, text, &style, true);
        let original = web_line::shape(system, text, 16.0, &runs);
        let id = system.resolve_font(&runs[0].font);
        let mut adjusted = original.clone();
        let width = f32::from(original.width) * 0.85;
        assert!(original.x_for_index(text.len() - 1) > px(width));
        assert_eq!(
            apply(&mut adjusted, &selected.keyword, id, &style.font, |_| Some(
                width
            )),
            Substitution::HostAdvance
        );
        assert!((0..text.len()).all(|i| adjusted.x_for_index(i) < adjusted.x_for_index(i + 1)));
        assert_eq!(adjusted.width, px(width));
        let again = web_line::shape(system, text, 16.0, &runs);
        for i in 0..=text.len() {
            assert_eq!(again.x_for_index(i), original.x_for_index(i));
        }
    });
}

#[test]
fn the_lack_of_a_measuring_host_does_not_turn_into_a_clean_report() {
    with_system(false, |system| {
        let input = model("system-ui", json!([button("Search"), button("Retry")]));
        let card = Card::lay_out(&input, &RenderEnv::default(), None, system).expect("layout");
        let row = &card.layout.tree.root.children;
        assert_eq!(row[1].y, row[0].y);
        let issues = report(&card, &input);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("lacks equivalent metrics"));
    });
}

#[test]
fn system_labels_wrap_but_registered_page_labels_stay_on_one_row() {
    with_system(true, |system| {
        for (stack, range, top) in [
            ("system-ui", None, 40.0),
            ("Page, system-ui", Some("U+0000-00FF"), 0.0),
            ("Page, system-ui", Some("U+0053"), 40.0),
        ] {
            let mut input = model(stack, json!([button("Search"), button("Retry")]));
            if let Some(range) = range {
                page_face(&mut input, range);
            }
            let card =
                Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("layout");
            let row = &card.layout.tree.root.children;
            assert_eq!(row.len(), 2);
            assert_eq!(row[1].y - row[0].y, top, "{stack} {range:?}");
            let issues = report(&card, &input);
            match range {
                Some("U+0000-00FF") => {
                    assert!(issues.is_empty(), "{issues:?}");
                    assert!(row[1].width < 70.0);
                }
                Some(_) | None => {
                    assert_eq!(issues.len(), 1, "{issues:?}");
                    assert!(row[1].width > 70.0);
                    assert!(issues[0].contains(if range.is_some() {
                        "lacks equivalent metrics"
                    } else {
                        "browser's system-ui advance"
                    }));
                }
            }
        }
    });
}

#[test]
fn a_visible_control_and_its_placeholder_count_but_an_empty_card_does_not() {
    with_system(true, |system| {
        for name in ["placeholder", "value", ""] {
            let mut field = json!({"kind":"element","tag":"input","id":"field",
                "location":location(),"props":{},"children":[]});
            if !name.is_empty() {
                field["props"][name] = json!({"kind":"literal","value":"Search"});
            }
            let input = model("system-ui", json!([field]));
            let card =
                Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("layout");
            let issues = report(&card, &input);
            assert_eq!(
                issues.len(),
                usize::from(!name.is_empty()),
                "{name} {issues:?}"
            );
            if !name.is_empty() {
                assert!(issues[0].contains("browser's system-ui advance"));
            }
        }
    });
}

#[test]
fn status_uses_the_local_face_for_both_ink_and_spacing_or_keeps_the_host_path() {
    with_system(true, |system| {
        // The /status heading and the catalog's measured control. Use a distinct,
        // pinned face as the server reply so this also runs without Linux fonts.
        let stack = "system-ui, -apple-system, sans-serif";
        let mut heading = button("System status");
        heading["tag"] = json!("h1");
        heading["style"] = json!([
            keyword("display", "inline-block"),
            length("width", 320),
            declaration(
                "fontSize",
                json!({"kind":"length","unit":"rem","value":1.25})
            ),
            declaration("fontWeight", json!({"kind":"number","value":600})),
            declaration("lineHeight", json!({"kind":"number","value":1.4}))
        ]);
        let input = model(stack, json!([heading, button("Retry")]));
        let before =
            Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("fallback");
        let retry = &before.layout.tree.root.children[1].text_lines[0];
        let (_, fallback, reason) = shape(&system, "Retry", (&retry.style, 1.0), true, None);
        assert_eq!(reason, Substitution::HostAdvance);
        assert_eq!(fallback.width, px(38.46875));

        let bytes = include_bytes!("../../../../fonts/RobotoMono.ttf");
        let mut doc = dui_core::source_model::share_styles(input);
        let declaration = doc["sharedStyles"]["declarations"]
            .as_array()
            .expect("declarations")
            .iter()
            .position(|d| d["property"] == "fontFamily")
            .expect("family");
        let index = json!({"slots":[{"declaration":declaration,"faces":[{"slot":0,"weight":400,"italic":false},{"slot":0,"weight":600,"italic":false}]}]});
        let mut owner = crate::page_fonts::local::LocalFaces::default();
        owner.bind(&mut doc, &index, &[bytes.as_slice().into()]);
        let input = dui_core::source_model::unshare_styles(doc).expect("model");
        let card =
            Card::lay_out(&input, &RenderEnv::default(), None, system.clone()).expect("local face");
        for (label, text) in card
            .layout
            .tree
            .root
            .children
            .iter()
            .zip(["System status", "Retry"])
        {
            let line = &label.text_lines[0];
            let (runs, drawn, reason) = shape(&system, text, (&line.style, 1.0), true, None);
            let measured = web_line::shape(&system, text, line.style.font.size as f32, &runs);
            assert_eq!(reason, Substitution::None);
            assert_ne!(drawn.font_id_for_index(0), fallback.font_id_for_index(0));
            assert_eq!(line.width, f64::from(f32::from(measured.width)));
            for i in 0..=text.len() {
                assert_eq!(drawn.x_for_index(i), measured.x_for_index(i));
            }
        }
        assert!(report(&card, &input).is_empty());
    });
}
