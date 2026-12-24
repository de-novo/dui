//! Transforms and sizes that a `use` instance takes from the element it instantiates.
//!
//! Chrome draws an instance as a child of the `use`, placed at its `x` and `y`, with the
//! instantiated element's own transform inside that (SVG 2 §5.6.2). Measured in Chrome: a
//! `symbol` with `transform:scale(2)` used at x=10 y=5 fills 10,5 to 30,25; a nested `svg`
//! with `transform:translate(50px,20px)` at x=5 y=5 is drawn at 55,25 and a `use` of it at
//! x=100 at 155,25. A `use` without a size takes the `symbol`'s `width` and `height`.
//!
//! The rasterizer applies a nested `svg`'s transform twice, ignores the one on `symbol`
//! and sizes an instance only by the `use`. A serializer therefore moves those transforms
//! off the element, draws a nested `svg`'s on a group around it, and gives each `use` a
//! group with the composed transform and the symbol's size. Elements are read as their
//! serialized attributes, so this works on any serializer's output.

use std::collections::{BTreeMap, BTreeSet};

/// What a drawing's `use` elements take from the elements they instantiate, by id.
#[derive(Debug, Default)]
pub struct SvgInstances {
    transforms: BTreeMap<String, String>,
    sizes: BTreeMap<String, Vec<(String, String)>>,
    missed: BTreeSet<String>,
}

/// An instance transform the conversion cannot draw, as (model property, reason).
pub type SvgInstanceIssue = (&'static str, &'static str);

/// A group to draw around the element, as its attributes.
pub type SvgGroup = Vec<(String, String)>;

impl SvgInstances {
    /// Takes the final attributes of one element below the outermost `svg`, moves what the
    /// rasterizer cannot draw on it, and returns the group to draw around it.
    pub fn element(
        &mut self,
        tag: &str,
        attrs: &mut BTreeMap<String, String>,
        issues: &mut Vec<SvgInstanceIssue>,
    ) -> Option<SvgGroup> {
        match tag {
            "svg" => self.nested_svg(attrs, issues),
            "symbol" => {
                self.symbol(attrs, issues);
                None
            }
            "use" => self.instance(attrs, issues),
            _ => None,
        }
    }

    /// Whether a `use` came before what it takes from its target was known, so the
    /// drawing has to be serialized again with what this pass learned.
    pub fn needs_second_pass(&self) -> bool {
        self.missed
            .iter()
            .any(|id| self.transforms.contains_key(id) || self.sizes.contains_key(id))
    }

    /// Starts another pass over the drawing, keeping what was learned.
    pub fn restart(&mut self) {
        self.missed.clear();
    }

    fn nested_svg(
        &mut self,
        attrs: &mut BTreeMap<String, String>,
        issues: &mut Vec<SvgInstanceIssue>,
    ) -> Option<SvgGroup> {
        let moved = take_transform(attrs);
        if moved.is_empty() {
            return None;
        }
        self.remember(attrs, &moved, issues);
        Some(moved)
    }

    fn symbol(&mut self, attrs: &mut BTreeMap<String, String>, issues: &mut Vec<SvgInstanceIssue>) {
        let moved = take_transform(attrs);
        self.remember(attrs, &moved, issues);
        let Some(id) = attrs.get("id") else {
            return;
        };
        let size: Vec<(String, String)> = ["width", "height"]
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), attrs.get(*key)?.clone())))
            .collect();
        if !size.is_empty() {
            self.sizes.insert(id.clone(), size);
        }
    }

    fn remember(
        &mut self,
        attrs: &BTreeMap<String, String>,
        moved: &[(String, String)],
        issues: &mut Vec<SvgInstanceIssue>,
    ) {
        let Some(id) = attrs.get("id") else {
            return;
        };
        if moved.iter().any(|(name, _)| name == "transform-origin") {
            issues.push((
                "transformOriginX",
                "the origin of an untyped transform on an element a use instantiates is not drawn",
            ));
            return;
        }
        if let Some((_, text)) = moved.iter().find(|(name, _)| name == "transform") {
            self.transforms.insert(id.clone(), text.clone());
        }
    }

    fn instance(
        &mut self,
        attrs: &mut BTreeMap<String, String>,
        issues: &mut Vec<SvgInstanceIssue>,
    ) -> Option<SvgGroup> {
        let href = attrs.get("href").or_else(|| attrs.get("xlink:href"))?;
        let id = href.strip_prefix('#')?.to_owned();
        match self.sizes.get(&id) {
            Some(size) => {
                for (key, text) in size {
                    attrs.entry(key.clone()).or_insert_with(|| text.clone());
                }
            }
            None => {
                self.missed.insert(id.clone());
            }
        }
        let Some(target) = self.transforms.get(&id).cloned() else {
            self.missed.insert(id);
            return None;
        };
        if attrs.contains_key("transform-origin") {
            issues.push((
                "transform",
                "the transform of an element a use with its own origin instantiates is not drawn",
            ));
            return None;
        }
        let offset = |key: &str| {
            attrs
                .get(key)
                .map_or(Some(0.0), |text| text.trim().parse::<f64>().ok())
        };
        let (Some(x), Some(y)) = (offset("x"), offset("y")) else {
            issues.push((
                "transform",
                "the transform of an element a use places in relative units is not drawn",
            ));
            return None;
        };
        let mut list = attrs.remove("transform").unwrap_or_default();
        attrs.remove("x");
        attrs.remove("y");
        if x != 0.0 || y != 0.0 {
            list.push_str(&format!(" translate({x} {y})"));
        }
        list.push(' ');
        list.push_str(&target);
        Some(vec![("transform".into(), list.trim().to_owned())])
    }
}

fn take_transform(attrs: &mut BTreeMap<String, String>) -> SvgGroup {
    ["transform", "transform-origin"]
        .iter()
        .filter_map(|key| attrs.remove(*key).map(|text| ((*key).to_owned(), text)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_use_composes_its_transform_its_place_and_the_target_transform() {
        let mut instances = SvgInstances::default();
        let mut issues = Vec::new();
        let mut use_first = attrs(&[("href", "#s"), ("x", "10"), ("y", "5")]);
        assert_eq!(instances.element("use", &mut use_first, &mut issues), None);
        let mut symbol = attrs(&[("id", "s"), ("width", "10"), ("transform", "scale(2)")]);
        assert_eq!(instances.element("symbol", &mut symbol, &mut issues), None);
        assert!(!symbol.contains_key("transform"));
        assert!(instances.needs_second_pass());
        instances.restart();
        let mut use_again = attrs(&[
            ("href", "#s"),
            ("x", "10"),
            ("y", "5"),
            ("transform", "rotate(90)"),
        ]);
        let group = instances.element("use", &mut use_again, &mut issues);
        assert_eq!(
            group,
            Some(vec![(
                "transform".into(),
                "rotate(90) translate(10 5) scale(2)".into()
            )])
        );
        assert_eq!(use_again.get("width").map(String::as_str), Some("10"));
        assert!(!use_again.contains_key("x") && issues.is_empty());
    }

    #[test]
    fn a_nested_svg_transform_moves_to_a_group_and_relative_places_are_reported() {
        let mut instances = SvgInstances::default();
        let mut issues = Vec::new();
        let mut nested = attrs(&[("id", "n"), ("transform", "translate(50 20)")]);
        assert_eq!(
            instances.element("svg", &mut nested, &mut issues),
            Some(vec![("transform".into(), "translate(50 20)".into())])
        );
        let mut relative = attrs(&[("href", "#n"), ("x", "10%")]);
        assert_eq!(instances.element("use", &mut relative, &mut issues), None);
        assert_eq!(issues.len(), 1);
    }
}
