//! State attributes that the source proves are the same in Chrome and in the expanded model, and
//! none of them reaches the document of the viewer.
use super::{Fixture, Page, Result, Value, json, tree};

const IDLE: &str = r#"Say "idle" <lane> & done"#;
const ATTRIBUTES: [&str; 7] = [
    "aria-busy",
    "data-progress-state",
    "aria-label",
    "data-note",
    "data-model-node",
    "data-dui-private",
    "onclick",
];
fn expected(heading: &str, busy: &str, progress: &str) -> Value {
    json!({
        "sections": 1,
        "heading": heading,
        "aria-busy": busy,
        "data-progress-state": progress,
        "aria-label": "Shipment status",
        "data-note": r#"Say "go" <now> & next"#,
        "data-model-node": "reserved",
        "data-dui-private": "hidden",
        "onclick": null,
    })
}

pub(in super::super) struct Attributes;
impl Fixture for Attributes {
    const NAME: &'static str = "state-attributes";
    const TEXT: &'static str = "Dispatching";
    const EXPRESSION: &'static str = r#"(() => {
  const section = document.querySelector("section");
  if (!section) return null;
  const names = ["aria-busy", "data-progress-state", "aria-label", "data-note", "data-model-node", "data-dui-private", "onclick"];
  return {
    ...Object.fromEntries(names.map((name) => [name, section.getAttribute(name)])),
    heading: (section.querySelector("h1") || {}).textContent || "",
    sections: document.querySelectorAll("section").length,
  };
})()"#;

    fn archived(&self, model: &Value) -> Result {
        let model = model.to_string();
        for token in [
            "data-progress-state",
            "aria-busy",
            "aria-label",
            "Shipment status",
            "busy",
        ] {
            ensure!(model.contains(token), "the archived model has no {token}");
        }
        Ok(())
    }
    fn native(&self, view: &Value) -> Result {
        self.shows(view, view, Self::TEXT);
        Ok(())
    }
    fn view(&self, root: &Value) -> Value {
        let sections = tree::tagged(root, "section");
        assert_eq!(sections.len(), 1);
        let mut view = json!({
            "sections": sections.len(),
            "heading": tree::text(tree::first(sections[0], "h1")),
        });
        for name in ATTRIBUTES {
            view[name] = json!(tree::attribute(sections[0], name));
        }
        view
    }
    fn shows(&self, view: &Value, _native: &Value, text: &str) {
        assert_eq!(*view, expected(text, "true", "busy"));
    }
    fn edit(&self, source: &str, text: &str, index: u32) -> String {
        let next = source.replacen("<h1>Dispatching</h1>", &format!("<h1>{text}</h1>"), 1);
        if index < 9 {
            return next;
        }
        next.replacen(
            r#"data-progress-state="busy""#,
            &format!("data-progress-state={{'{IDLE}'}}"),
            1,
        )
        .replacen(r#"aria-busy="true""#, r#"aria-busy="false""#, 1)
    }
    fn last(&self, view: &Value, _native: &Value, text: &str) {
        assert_eq!(*view, expected(text, "false", IDLE));
    }
    fn page(&self, page: &mut Page) -> Result {
        let leaked = page.evaluate(
            r#"document.querySelectorAll('[data-model-node="reserved"], [data-dui-private], [onclick], section[aria-label="Shipment status"]').length"#,
        )?;
        ensure!(
            leaked == 0,
            "{leaked} fixture elements in the viewer document"
        );
        Ok(())
    }
}
