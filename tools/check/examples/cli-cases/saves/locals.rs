//! A JSX constant that is local to a function keeps the caller's text in both conditional arms.
use super::{Duration, Fixture, Result, Value, json, tree};

pub(in super::super) struct Locals;
impl Fixture for Locals {
    const NAME: &'static str = "jsx-locals";
    const TEXT: &'static str = "Send notice";
    const SAVE_LIMIT: Duration = Duration::from_secs(8);
    const EXPRESSION: &'static str = r#"[...document.querySelectorAll("button")].map((button) => ({
  type: button.getAttribute("type"),
  text: button.textContent || "",
  smalls: button.querySelectorAll("small").length,
  strong: button.querySelector("strong") ? button.querySelector("strong").textContent : null,
}))"#;

    fn archived(&self, model: &Value) -> Result {
        let model = model.to_string();
        ensure!(
            !model.contains("[label]"),
            "the model has a label placeholder"
        );
        ensure!(model.contains(Self::TEXT), "the model has no caller text");
        Ok(())
    }
    fn native(&self, view: &Value) -> Result {
        self.shows(view, view, Self::TEXT);
        Ok(())
    }
    fn view(&self, root: &Value) -> Value {
        let buttons = tree::tagged(root, "button").into_iter().map(|button| {
            let unknown = tree::nodes(button, None)
                .into_iter()
                .any(|node| node["kind"] == "placeholder");
            assert!(!unknown, "{button}");
            let strong = tree::tagged(button, "strong");
            json!({
                "type": tree::attribute(button, "type"),
                "text": tree::text(button),
                "smalls": tree::tagged(button, "small").len(),
                "strong": strong.first().map(|strong| tree::text(strong)),
            })
        });
        buttons.collect()
    }
    fn shows(&self, view: &Value, _native: &Value, text: &str) {
        let stacked = format!("{text}!{text}!");
        assert_eq!(
            *view,
            json!([
                {"type":"submit","text":format!("{text}!"),"smalls":1,"strong":null},
                {"type":"submit","text":stacked,"smalls":2,"strong":stacked},
            ])
        );
    }
    fn edit(&self, source: &str, text: &str, _index: u32) -> String {
        source.replace(">Send notice<", &format!(">{text}<"))
    }
}
