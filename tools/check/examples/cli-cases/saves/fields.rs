//! Opaque factory fields that exist stay unresolved, absent ones draw nothing, an element value
//! is drawn and a function is not.
use super::{Fixture, Result, Value, json, section, sections, slot, string, tree};

/// Text that only calling the fixture's functions would give.
const INVENTED: [&str; 5] = [
    "Could not load the list",
    "Retry",
    "A note is attached.",
    "Nothing is waiting",
    "never invoked",
];
fn nothing_invented(card: &Value) {
    let text = string(&card["text"]);
    for phrase in INVENTED {
        assert!(!text.contains(phrase), "{phrase} in {text}");
    }
}

pub(in super::super) struct Fields;
impl Fixture for Fields {
    const NAME: &'static str = "field-shape";
    const TEXT: &'static str = "element";
    const EXPRESSION: &'static str = tree::CARD;

    fn archived(&self, model: &Value) -> Result {
        let base = slot(model, "PlainStatus", "base");
        assert_eq!(base["kind"], "local", "{base}");
        assert_eq!(base["initial"]["kind"], "index", "{base}");
        let states = &base["initial"]["object"]["properties"];
        let failed = &states["failed"]["properties"];
        assert_eq!(failed["title"]["kind"], "opaque");
        assert_eq!(failed["title"]["text"], r#"words["error.title"]()"#);
        assert_eq!(failed["action"]["text"], r#"words["error.retry"]()"#);
        assert!(failed.get("detail").is_none(), "{failed}");
        let noted = &states["noted"]["properties"];
        assert_eq!(noted["detail"]["text"], r#"words["noted.detail"]()"#);
        let external = slot(model, "Boundaries", "fromAsync");
        assert_eq!(external["kind"], "external", "{external}");
        assert!(external.get("initial").is_none(), "{external}");
        let shown = &slot(model, "Override", "shown")["initial"];
        assert_eq!(shown["kind"], "conditional", "{shown}");
        assert_eq!(shown["condition"]["operator"], "===");
        assert_eq!(shown["condition"]["right"]["kind"], "undefined");
        Ok(())
    }
    fn native(&self, view: &Value) -> Result {
        assert_eq!(sections(view).len(), 6, "{view}");
        let label = |case: &str| &section(view, case)["buttons"][0]["text"];
        assert_eq!(*label("element"), Self::TEXT);
        assert_eq!(*label("callable"), "");
        assert_eq!(*label("plain-empty"), "");
        for (case, field) in [
            ("plain-failed", "title"),
            ("plain-failed", "detail"),
            ("plain-noted", "detail"),
        ] {
            assert_eq!(section(view, case)[field], "", "{case} {field}");
        }
        nothing_invented(view);
        Ok(())
    }
    fn view(&self, root: &Value) -> Value {
        tree::card(root)
    }
    fn shows(&self, view: &Value, _native: &Value, text: &str) {
        assert_eq!(sections(view).len(), 6, "{view}");
        for (case, label, unresolved) in [
            ("element", text, json!([])),
            // A render function is not a rendered element.
            ("callable", "", json!([])),
            ("plain-failed", "", json!(["title", "action"])),
            ("plain-noted", "", json!(["title", "detail", "action"])),
            ("plain-empty", "", json!(["title"])),
            ("typed-failed", "", json!(["title", "action"])),
        ] {
            let found = section(view, case);
            assert_eq!(
                found["buttons"],
                json!([{"type":"button","text":label}]),
                "{found}"
            );
            assert_eq!(found["unresolved"], unresolved, "{found}");
        }
        for case in ["plain-failed", "plain-noted", "plain-empty", "typed-failed"] {
            assert_eq!(section(view, case)["title"], "", "{case}");
        }
        for case in ["plain-failed", "plain-noted", "plain-empty"] {
            assert_eq!(section(view, case)["detail"], "", "{case}");
        }
        nothing_invented(view);
    }
    fn edit(&self, source: &str, text: &str, _index: u32) -> String {
        source.replacen("<i>element</i>", &format!("<i>{text}</i>"), 1)
    }
}
