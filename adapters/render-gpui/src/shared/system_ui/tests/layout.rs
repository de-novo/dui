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
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0], 1..6);
        let original = web_line::shape(&system, text, 16.0, &runs);
        let (_, adjusted, reason) = shape(&system, text, &label.style, true, None);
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
