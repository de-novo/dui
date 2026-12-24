//! Project authored option labels into empty value outlets, including when the
//! option tree is not mounted. Only adapter-proven roles participate.

use crate::expander::state::{Expander, Selection};
use crate::runtime::js_value::same_json;
use crate::runtime::value::{RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;

fn literal_text(nodes: &[sm::Node], out: &mut String) -> Option<()> {
    for node in nodes {
        if let sm::Node::Text(text) = node {
            for part in &text.parts {
                let sm::Expr::Literal {
                    value: Value::String(s),
                } = part
                else {
                    return None;
                };
                out.push_str(s);
            }
        } else if let sm::Node::Element(el) = node {
            literal_text(&el.children, out)?;
        } else {
            return None;
        }
    }
    Some(())
}

impl Expander<'_> {
    fn fill_selection(&mut self, nodes: &mut [sm::Node], frame: &Selection) {
        for node in nodes {
            let sm::Node::Element(el) = node else {
                continue;
            };
            if !frame.displays.contains(&el.id) || !el.children.is_empty() {
                self.fill_selection(&mut el.children, frame);
                continue;
            }
            let empty = matches!(&frame.selected.value, RuntimeValue::String(s) if s.is_empty());
            let label = if empty {
                match el.props.get("placeholder") {
                    Some(sm::Expr::Literal {
                        value: Value::String(s),
                    }) => Some(s),
                    None => continue,
                    _ => None,
                }
            } else if !frame.unknown_item
                && frame.matches == 1
                && let [label] = frame.labels.as_slice()
            {
                Some(label)
            } else {
                None
            };
            el.children.push(if let Some(label) = label {
                sm::Node::Text(sm::Text {
                    id: format!("{}/selection", el.id),
                    parts: vec![sm::Expr::Literal {
                        value: Value::String(label.clone()),
                    }],
                    location: el.location.clone(),
                })
            } else {
                self.placeholder_with_subject(
                    "unresolved selected label",
                    "selection",
                    &el.location,
                )
            });
        }
    }

    fn collect_closed_options(&mut self, options: &[sm::Node], scope: &Scope, stack: &[String]) {
        // Closed options provide evidence only. Isolate counters, DOM ids,
        // navigation facts and placeholders from the visible expansion.
        let report = std::mem::take(&mut self.report);
        let edges = std::mem::take(&mut self.edge_target_values);
        let attrs = std::mem::take(&mut self.dom_facts);
        let ids = std::mem::take(&mut self.dom_instance_source_ids);
        let display_count = self
            .selection
            .as_ref()
            .expect("active selection")
            .displays
            .len();
        let mut isolated = scope.clone();
        isolated.route_outlet = None;
        self.expand_nodes(options, &isolated, stack);
        self.report = report;
        self.edge_target_values = edges;
        self.dom_facts = attrs;
        self.dom_instance_source_ids = ids;
        self.selection
            .as_mut()
            .expect("active selection")
            .displays
            .truncate(display_count);
    }

    pub(super) fn expand_selection(
        &mut self,
        part: &str,
        rule: &str,
        fragment: &sm::Fragment,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let children = &fragment.children;
        let evaluate = |this: &mut Self| {
            this.eval_expr(
                &fragment
                    .provides
                    .as_ref()
                    .expect("selection provider")
                    .value,
                scope,
                None,
                &mut 262_144,
            )
        };
        if part == "root" {
            let selected = evaluate(self);
            let previous = self.selection.replace(Selection {
                rule: rule.to_owned(),
                selected,
                matching: false,
                matches: 0,
                unknown_item: false,
                labels: Vec::new(),
                displays: Vec::new(),
            });
            let mut nodes = self.expand_nodes(children, scope, stack);
            if let Some(frame) = std::mem::replace(&mut self.selection, previous) {
                self.fill_selection(&mut nodes, &frame);
            }
            return nodes;
        }
        if self
            .selection
            .as_ref()
            .is_none_or(|frame| frame.rule != rule)
        {
            return self.expand_nodes(children, scope, stack);
        }
        let item = (part == "selectionItem").then(|| evaluate(self));
        let frame = self.selection.as_mut().expect("active selection");
        let previous = frame.matching;
        if let Some(item) = item {
            frame.unknown_item |= !item.known;
            frame.matching =
                item.known && frame.selected.known && same_json(&item.value, &frame.selected.value);
            frame.matches += usize::from(frame.matching);
        }
        let nodes = self.expand_nodes(children, scope, stack);
        if part == "options"
            && nodes.is_empty()
            && let [sm::Node::Branch(branch)] = children.as_slice()
            && let Some(arm) = branch
                .arms
                .iter()
                .find(|arm| matches!(arm.when, sm::Match::Truthy(true)))
        {
            self.collect_closed_options(&arm.children, scope, stack);
        }
        let frame = self.selection.as_mut().expect("active selection");
        if part == "selectionDisplay"
            && let [sm::Node::Element(el)] = nodes.as_slice()
        {
            frame.displays.push(el.id.clone());
        }
        if part == "selectionLabel" && frame.matching {
            let mut text = String::new();
            if literal_text(&nodes, &mut text).is_some() && !text.is_empty() {
                frame.labels.push(text);
            }
        }
        frame.matching = previous;
        nodes
    }
}
