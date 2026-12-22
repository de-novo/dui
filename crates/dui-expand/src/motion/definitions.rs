//! Which `@keyframes` rule a name stands for (CSS Animations 1 §3, CSS Cascade 5 §6.4.3).

use crate::cascade::{Tri, cascade_layer_order_position, media_state};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// The rule that defines a name.
pub(crate) struct Definition<'a> {
    pub rule: &'a sm::BuiltCssKeyframes,
    /// Its conditions are known to hold. Otherwise nobody knows whether it is the one.
    pub certain: bool,
}

/// The definition of `name`. `@keyframes` stands above `@-webkit-keyframes`, a later layer
/// above an earlier one, and then the last rule counts.
pub(crate) fn definition<'a>(
    table: &'a sm::BuiltCssCascade,
    viewport: Option<Viewport>,
    name: &str,
) -> Option<Definition<'a>> {
    let holding = table.keyframes.iter().filter(|rule| rule.name == name);
    let holding = holding.filter_map(|rule| {
        let states = (rule.when.iter()).map(|condition| media_state(condition, viewport, None).0);
        let holds = states.fold(Tri::Yes, Tri::and);
        (holds != Tri::No).then_some(Definition {
            rule,
            certain: holds == Tri::Yes,
        })
    });
    holding.max_by_key(|definition| rank(table, definition.rule))
}

/// One definition for each name, without frames when it is not certain.
pub(super) fn definitions(
    table: &sm::BuiltCssCascade,
    viewport: Option<Viewport>,
) -> Vec<sm::BuiltCssKeyframes> {
    let names: BTreeSet<&str> = table.keyframes.iter().map(|rule| &*rule.name).collect();
    let found = names
        .into_iter()
        .filter_map(|name| definition(table, viewport, name));
    let rules = found.map(|found| {
        let mut rule = found.rule.clone();
        if !found.certain {
            rule.frames.clear();
        }
        rule
    });
    rules.collect()
}

/// Outside of `-webkit-`, place of the layer, place in the source.
type Rank = (bool, Option<i64>, u32);

fn rank(table: &sm::BuiltCssCascade, rule: &sm::BuiltCssKeyframes) -> Rank {
    let layer = cascade_layer_order_position(table, rule.layer.as_deref());
    (!rule.webkit_prefixed, layer, rule.source_order)
}

#[cfg(test)]
mod tests {
    use super::definitions;
    use crate::Viewport;

    /// The `to` value of `k` in a window 800 px wide, `None` when no rule is known to count.
    fn last_opacity(css: &str) -> Option<String> {
        let file = dui_css::StylesheetFile::parse("a.css", css.into()).expect("parse");
        let table = dui_css::parse_file(&file).model;
        let viewport = Viewport {
            width: 800.0,
            height: Some(600.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: crate::MediaEnvironment::default(),
        };
        let found = definitions(&table, Some(viewport));
        let rule = found.iter().find(|rule| rule.name == "k")?;
        let frame = rule.frames.first()?;
        Some(frame.declarations[0].from.text.replace([' ', ';'], ""))
    }

    #[test]
    fn the_last_rule_of_the_last_layer_counts() {
        let two = "@keyframes k{to{opacity:.1}}@keyframes k{to{opacity:.2}}";
        assert_eq!(last_opacity(two).as_deref(), Some("opacity:.2"));
        let layered = "@layer a,b;@layer b{@keyframes k{to{opacity:.1}}}\
                       @layer a{@keyframes k{to{opacity:.2}}}";
        assert_eq!(last_opacity(layered).as_deref(), Some("opacity:.1"));
        let outside = format!("@keyframes k{{to{{opacity:.3}}}}{layered}");
        assert_eq!(last_opacity(&outside).as_deref(), Some("opacity:.3"));
    }

    #[test]
    fn the_prefixed_spelling_steps_back() {
        let both = "@keyframes k{to{opacity:.1}}@-webkit-keyframes k{to{opacity:.2}}";
        assert_eq!(last_opacity(both).as_deref(), Some("opacity:.1"));
        let alone = "@-webkit-keyframes k{to{opacity:.2}}";
        assert_eq!(last_opacity(alone).as_deref(), Some("opacity:.2"));
    }

    #[test]
    fn a_condition_that_fails_takes_its_rule_away() {
        let wide = |query: &str| {
            last_opacity(&format!(
                "@keyframes k{{to{{opacity:.1}}}}@media {query}{{@keyframes k{{to{{opacity:.2}}}}}}"
            ))
        };
        assert_eq!(wide("(min-width:700px)").as_deref(), Some("opacity:.2"));
        assert_eq!(wide("(min-width:900px)").as_deref(), Some("opacity:.1"));
        assert_eq!(wide("(some-feature:3)"), None);
    }
}
