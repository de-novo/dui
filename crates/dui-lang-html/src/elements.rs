//! Builds the model nodes of a document from its DOM.

use super::{
    dom::{Dom, element_children, element_text_attr},
    inline_style::{inline_style_declarations, longhand_text, model_properties},
    media_assets::{MediaAsset, asset_for},
    paths::{resolve_html_link, route_for_file},
    scripts,
};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) fn literal(value: &Value) -> m::Expr {
    m::Expr::Literal {
        value: value.clone(),
    }
}

pub(super) fn slug(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(48).collect()
}

const CASCADE_REASON: &str = "Cannot prove the winning built CSS cascade";

fn subject_could_match(rule: &m::BuiltCssRule, dom: &Dom, index: usize) -> bool {
    let Some(subject) = rule.selector_ast.compounds.last() else {
        return true;
    };
    let node = &dom.nodes[index];
    let tag = node.tag.as_deref().unwrap_or_default();
    if subject
        .pseudo_classes
        .iter()
        .any(|pseudo| pseudo.name == "root")
        && tag != "html"
    {
        return false;
    }
    if let Some(selector_tag) = &subject.tag
        && !selector_tag.eq_ignore_ascii_case(tag)
    {
        return false;
    }
    let class_text = node
        .attrs
        .get("class")
        .and_then(Value::as_str)
        .unwrap_or("");
    let classes: BTreeSet<&str> = class_text.split_ascii_whitespace().collect();
    if subject
        .classes
        .iter()
        .any(|class| !classes.contains(class.as_str()))
    {
        return false;
    }
    let id = node.attrs.get("id").and_then(Value::as_str).unwrap_or("");
    subject.ids.iter().all(|wanted| wanted == id)
}

pub(super) struct Build<'a> {
    pub(crate) site_root: &'a Path,
    pub(crate) site_prefix: &'a str,
    pub(crate) dom: &'a Dom,
    pub(crate) cascade: Option<&'a m::BuiltCssCascade>,
    pub(crate) candidate_set_id: &'a str,
    pub(crate) assets: &'a mut BTreeMap<String, MediaAsset>,
    pub(crate) diagnostics: &'a mut Vec<m::Diagnostic>,
    pub(crate) edges: Vec<m::Edge>,
    pub(crate) overlay_screens: Vec<(usize, String, String)>,
    pub(crate) skip_dialogs: BTreeSet<usize>,
    pub(crate) overlay_mode: bool,
    pub(crate) script_facts: scripts::ScriptFacts,
}

impl Build<'_> {
    pub(crate) fn style(
        &self,
        index: usize,
    ) -> (Vec<m::StyleDeclaration>, Vec<m::UnresolvedStyle>) {
        let Some(table) = self.cascade else {
            return (vec![], vec![]);
        };
        let mut style = Vec::new();
        let mut seen = BTreeSet::new();
        for rule in &table.rules {
            if !subject_could_match(rule, self.dom, index) {
                continue;
            }
            for declaration in &rule.declarations {
                for longhand in declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                {
                    for property in model_properties(&longhand.css_property, &longhand.value) {
                        if !seen.insert((longhand.css_property.clone(), property)) {
                            continue;
                        }
                        style.push(m::StyleDeclaration {
                            important: None,
                            property,
                            value: m::StyleValue::Unresolved {
                                text: longhand_text(&longhand.value),
                                reason: CASCADE_REASON.into(),
                                refinement: None,
                            },
                            when: None,
                            provenance: None,
                            cascade: Some(m::BuiltCssCascadeReference {
                                candidate_set_id: self.candidate_set_id.into(),
                                css_property: longhand.css_property.clone(),
                                proof: m::BuiltCssCascadeProof::DefinitionLocalIncomplete,
                                incompleteness: vec![],
                            }),
                            font_size_evidence: None,
                            from: declaration.from.clone(),
                        });
                    }
                }
            }
        }
        (style, vec![])
    }

    pub(crate) fn convert(&mut self, index: usize) -> Option<m::Node> {
        let node = &self.dom.nodes[index];
        if let Some(text) = &node.text {
            return Some(m::Node::Text(m::Text {
                id: format!("{}#t{}", self.dom.path, node.offset_key()),
                parts: vec![literal(&Value::String(text.clone()))],
                location: node.location.clone(),
            }));
        }
        let tag = node.tag.clone()?;
        if matches!(tag.as_str(), "script" | "style" | "template" | "head")
            || (!self.overlay_mode && self.skip_dialogs.contains(&index))
        {
            return None;
        }
        let mut props = BTreeMap::new();
        for (name, value) in &node.attrs {
            props.insert(name.clone(), literal(value));
        }
        if let Some(facts) = self.script_facts.attrs.get(&index) {
            for (name, fact) in facts {
                match fact {
                    scripts::AttrFact::Value(value) => {
                        props.insert(name.clone(), literal(value));
                    }
                    scripts::AttrFact::Unknown(reason) => {
                        props.insert(
                            name.clone(),
                            m::Expr::Opaque {
                                text: reason.clone(),
                                reads: vec![],
                            },
                        );
                    }
                    scripts::AttrFact::Removed => {
                        props.insert(name.clone(), m::Expr::Undefined);
                    }
                }
            }
        }
        let effective_src = match props.get("src") {
            Some(m::Expr::Literal {
                value: Value::String(src),
            }) => Some(src.clone()),
            _ => None,
        };
        if tag == "img"
            // Keep unchanged markup assets in the project inventory, but only
            // bind an asset to the element when its final source is literal.
            && let Some(src) = effective_src.as_deref().or_else(|| {
                if self.script_facts.has_unproven_effects && !self.script_facts.changed_sources.contains(&index) {
                    node.attrs.get("src").and_then(Value::as_str)
                } else {
                    None
                }
            })
            && let Some(asset) = asset_for(
                self.site_root,
                self.site_prefix,
                &self.dom.site_path,
                src,
                self.assets,
                self.diagnostics,
                node.location.clone(),
            )
            && effective_src.is_some()
        {
            props.insert("assetSrc".into(), literal(&Value::String(asset)));
        }
        if self.overlay_mode && tag == "dialog" {
            props.insert("open".into(), literal(&Value::Bool(true)));
        }
        if tag == "a"
            && !self.overlay_mode
            && let Some(href) = node.attrs.get("href").and_then(Value::as_str)
            && let Some(file) = resolve_html_link(self.site_root, &self.dom.site_path, href)
        {
            self.edges.push(m::Edge {
                id: format!("edge-{}-{}", self.dom.path, node.offset_key()),
                from: format!("{}#e{}", self.dom.path, node.offset_key()),
                kind: m::EdgeKind::Link,
                to: m::EdgeTarget::Screen {
                    screen: format!("route:{}", route_for_file(&file)),
                },
                origin: m::Origin::Syntax,
                location: node.location.clone(),
            });
        }
        if tag == "dialog" && !self.overlay_mode {
            let id = element_text_attr(self.dom, index, "id")
                .unwrap_or_else(|| format!("dialog-{}", node.offset_key()));
            let slugged = slug(&id);
            self.overlay_screens.push((index, id, slugged));
        }
        let (mut style, mut unresolved_style, mut unmodeled_style) =
            (Vec::new(), Vec::new(), Vec::new());
        if let Some(inline) = node.attrs.get("style").and_then(Value::as_str) {
            let (inline_style, inline_unresolved, inline_unmodeled) =
                inline_style_declarations(inline, &node.location, self.diagnostics);
            style.extend(inline_style);
            unresolved_style.extend(inline_unresolved);
            unmodeled_style.extend(inline_unmodeled);
        }
        let children = if let Some(fact) = self.script_facts.text.get(&index) {
            let part = match fact {
                scripts::TextFact::Value(text) => literal(&Value::String(text.clone())),
                scripts::TextFact::Unknown(reason) => m::Expr::Opaque {
                    text: reason.clone(),
                    reads: vec![],
                },
            };
            vec![m::Node::Text(m::Text {
                id: format!("{}#e{}/textContent", self.dom.path, node.offset_key()),
                parts: vec![part],
                location: node.location.clone(),
            })]
        } else {
            element_children(self.dom, index)
                .into_iter()
                .filter_map(|child| self.convert(child))
                .collect()
        };
        let class_evidence = None;
        let prop_sources = vec![];
        Some(m::Node::Element(m::Element {
            prop_sources,
            id: format!("{}#e{}", self.dom.path, node.offset_key()),
            tag,
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props,
            class_evidence,
            style,
            unresolved_style,
            unmodeled_style,
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: node.location.clone(),
        }))
    }
}
