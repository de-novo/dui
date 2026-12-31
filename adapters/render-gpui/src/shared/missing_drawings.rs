//! The inline drawings that a picture shows without a part or not at all, in words for a notice.

use super::{context::SharedPaintContext, painter::hidden};
use dui_layout::BoxNode;
use std::collections::BTreeMap;

/// Why something is missing in each drawing, and whether it is all of it, by node id.
pub(super) type MissingDrawings = BTreeMap<String, (String, bool)>;

impl SharedPaintContext {
    /// A line for each reason why a drawing that the page shows is missing or has a part missing,
    /// also in its frames.
    pub(crate) fn missing_drawings(&self, root: &BoxNode) -> Vec<String> {
        if self.missing_drawings.is_empty() && self.embedded.is_empty() {
            return Vec::new();
        }
        let mut counts = BTreeMap::new();
        self.count_missing(&self.scrolled_root(root), &mut counts);
        let line = |((reason, all), count): (&(String, bool), usize)| {
            let what = match (count, all) {
                (1, true) => "<svg>: it is missing".to_owned(),
                (1, false) => "<svg>: a part of it is missing".to_owned(),
                (_, true) => format!("{count} <svg>: they are missing"),
                (_, false) => format!("{count} <svg>: a part of each is missing"),
            };
            format!("{what} ({reason})")
        };
        counts.into_iter().map(line).collect()
    }

    fn count_missing<'a>(
        &'a self,
        node: &BoxNode,
        counts: &mut BTreeMap<&'a (String, bool), usize>,
    ) {
        if self.opacities.get(&node.id) == Some(&0.0) {
            return;
        }
        if let Some(missing) = self.missing_drawings.get(&node.id)
            && node.width > 0.0
            && node.height > 0.0
            && !self
                .styles
                .get(&node.id)
                .is_some_and(|values| hidden(values))
        {
            *counts.entry(missing).or_default() += 1;
        }
        if let Some(frame) = self.embedded.get(&node.id) {
            let root = frame.context.scrolled_root(&frame.layout.tree.root);
            frame.context.count_missing(&root, counts);
        }
        for child in &node.children {
            self.count_missing(child, counts);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{RenderEnv, card::Card};
    use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
    use serde_json::{Value, json};
    use std::{borrow::Cow, rc::Rc, sync::Arc};

    fn node(id: &str, tag: &str, props: Value, style: Value, children: Value) -> Value {
        let literal = |(name, value): (&String, &Value)| {
            (name.clone(), json!({"kind": "literal", "value": value}))
        };
        let props = props.as_object().expect("props").iter().map(literal);
        let props = props.collect::<serde_json::Map<_, _>>();
        let keyword = |(name, value): (&String, &Value)| {
            json!({"property": name, "value": {"kind": "keyword", "value": value},
                "from": {"syntax": "inlineStyle", "text": "", "location": place()}})
        };
        let style = style.as_object().expect("style").iter().map(keyword);
        json!({"kind": "element", "id": id, "tag": tag, "location": place(), "props": props,
            "style": style.collect::<Vec<_>>(), "children": children})
    }

    fn place() -> Value {
        json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1})
    }

    fn undrawn(drawings: Value, executed: bool) -> Vec<String> {
        let root = node("root", "div", json!({}), json!({}), drawings);
        let model = json!({"schemaVersion": 1, "files": [],
            "extractor": {"name": "test", "version": "1"},
            "components": [{"id": "page", "name": "page", "location": place(), "root": root}]});
        let env = RenderEnv {
            executed,
            ..RenderEnv::default()
        };
        crate::installed_fonts::WEB_TEST.set(true);
        let platform =
            gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
        let faces = crate::web_faces().map(Cow::Borrowed);
        platform.add_fonts(faces.into()).expect("faces");
        let system = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
        let card = Card::lay_out(&model, &env, None, Rc::new(system)).expect("a card");
        card.undrawn().to_vec()
    }

    #[test]
    fn a_drawing_that_is_seen_without_a_part_is_named() {
        let size = json!({"width": 32, "height": 16});
        let shown = |id: &str, style: Value| {
            let words = node(&format!("{id}w"), "div", json!({}), json!({}), json!([]));
            let object = json!([node(
                &format!("{id}o"),
                "foreignObject",
                json!({}),
                json!({}),
                json!([words])
            )]);
            node(id, "svg", size.clone(), style, object)
        };
        let refused = node(
            "r",
            "svg",
            json!({"width": 32, "height": 16, "xlink:title": "t"}),
            json!({}),
            json!([]),
        );
        let whole = node(
            "w",
            "svg",
            json!({"width": 32, "height": 16, "xmlns:data": "n"}),
            json!({}),
            json!([]),
        );
        let drawings = json!([
            shown("a", json!({})),
            shown("b", json!({})),
            shown("gone", json!({"display": "none"})),
            shown("hidden", json!({"visibility": "hidden"})),
            refused,
            whole,
        ]);
        let said = undrawn(drawings.clone(), true);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(
            said[0].starts_with("2 <svg>: a part of each is missing (foreignObject"),
            "{said:?}"
        );
        assert!(
            said[1].starts_with("<svg>: it is missing (") && said[1].contains("xlink:title"),
            "{said:?}"
        );
        // The picture of the sources is a preview, and says so.
        assert_eq!(undrawn(drawings, false), Vec::<String>::new());
    }
}
