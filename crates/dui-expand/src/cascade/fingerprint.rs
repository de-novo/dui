//! Fingerprints of an element tree that tell when cached cascade results no longer apply.

use super::element_tree::ElementTree;
use super::evidence::{ClassEvidence, Tri};
use super::presentation::{HTML_ALIGN_ATTRIBUTE, svg_presentation_attribute_name};
use crate::cascade::directionality;
use dui_core::source_model as sm;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

fn collect_selector_attribute_names(selector: &sm::CssSelectorAst, out: &mut BTreeSet<String>) {
    for compound in &selector.compounds {
        for attribute in &compound.attributes {
            out.insert(attribute.name.to_ascii_lowercase());
        }
        if !compound.ids.is_empty() {
            out.insert("id".into());
        }
        for pseudo in &compound.pseudo_classes {
            if pseudo.name == "lang" {
                out.extend([
                    "lang".to_owned(),
                    "xml:lang".to_owned(),
                    "xmllang".to_owned(),
                ]);
            }
            for nested in &pseudo.selectors {
                collect_selector_attribute_names(nested, out);
            }
        }
    }
}

pub(super) fn cascade_relevant_attribute_names(table: &sm::BuiltCssCascade) -> BTreeSet<String> {
    let mut out = BTreeSet::from([
        "autofocus".to_owned(),
        "checked".to_owned(),
        "contenteditable".to_owned(),
        "data-dui-control-checked".to_owned(),
        "data-dui-control-indeterminate".to_owned(),
        "data-dui-control-selected".to_owned(),
        "data-dui-control-selected-index".to_owned(),
        "data-dui-control-value".to_owned(),
        "data-dui-popover-open".to_owned(),
        "data-dui-dialog-modal".to_owned(),
        "controls".to_owned(),
        "dir".to_owned(),
        "disabled".to_owned(),
        "hidden".to_owned(),
        "href".to_owned(),
        "inert".to_owned(),
        "placeholder".to_owned(),
        "popover".to_owned(),
        "tabindex".to_owned(),
    ]);
    for rule in &table.rules {
        collect_selector_attribute_names(&rule.selector_ast, &mut out);
    }
    out
}

#[derive(Serialize)]
struct ElementCascadeFingerprint<'a> {
    pub(super) tag: &'a str,
    pub(super) opaque_component: bool,
    pub(super) classes: &'a ClassEvidence,
    pub(super) attrs: BTreeMap<&'a str, &'a str>,
    pub(super) unknown_attrs: Vec<&'a str>,
    pub(super) attrs_open: bool,
    pub(super) parent: Option<usize>,
    pub(super) children: &'a [usize],
    pub(super) positional_unknown: bool,
    pub(super) children_unknown: bool,
    pub(super) rendered: Tri,
    pub(super) inline_display: bool,
    pub(super) inline_style_possible: bool,
    pub(super) inline_axis_possible: bool,
    pub(super) inline_animation_possible: bool,
    pub(super) inline_logical_size_possible: bool,
    pub(super) inline_container_type_possible: bool,
    pub(super) inline_container_name_possible: bool,
    pub(super) inline_custom_properties: &'a BTreeMap<String, String>,
    pub(super) inline_animation_declarations: &'a [(String, String, bool)],
    pub(super) empty: Tri,
    pub(super) strong_text: Option<directionality::StrongText>,
    pub(super) inline_direction: &'a directionality::InlineAxis,
    pub(super) inline_writing_mode: &'a directionality::InlineAxis,
    pub(super) svg_namespace: bool,
}

pub(super) fn tree_cascade_fingerprint(
    tree: &ElementTree,
    relevant_attrs: &BTreeSet<String>,
) -> Vec<u8> {
    let rows: Vec<_> = tree
        .elements
        .iter()
        .map(|element| ElementCascadeFingerprint {
            tag: &element.tag,
            opaque_component: element.opaque_component,
            classes: &element.classes,
            attrs: element
                .attrs
                .iter()
                .filter(|(name, _)| {
                    relevant_attrs.contains(&name.to_ascii_lowercase())
                        || svg_presentation_attribute_name(name).is_some()
                        || name.eq_ignore_ascii_case(HTML_ALIGN_ATTRIBUTE)
                })
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect(),
            unknown_attrs: element
                .unknown_attrs
                .iter()
                .filter(|name| {
                    relevant_attrs.contains(&name.to_ascii_lowercase())
                        || svg_presentation_attribute_name(name).is_some()
                        || name.eq_ignore_ascii_case(HTML_ALIGN_ATTRIBUTE)
                })
                .map(String::as_str)
                .collect(),
            attrs_open: element.attrs_open,
            parent: element.parent,
            children: &element.children,
            positional_unknown: element.positional_unknown,
            children_unknown: element.children_unknown,
            rendered: element.rendered,
            inline_display: element.inline_display,
            inline_style_possible: element.inline_style_possible,
            inline_axis_possible: element.inline_axis_possible,
            inline_animation_possible: element.inline_animation_possible,
            inline_logical_size_possible: element.inline_logical_size_possible,
            inline_container_type_possible: element.inline_container_type_possible,
            inline_container_name_possible: element.inline_container_name_possible,
            inline_custom_properties: &element.inline_custom_properties,
            inline_animation_declarations: &element.inline_animation_declarations,
            empty: element.empty,
            strong_text: element.strong_text,
            inline_direction: &element.inline_direction,
            inline_writing_mode: &element.inline_writing_mode,
            svg_namespace: element.svg_namespace,
        })
        .collect();
    serde_json::to_vec(&rows).unwrap_or_default()
}
