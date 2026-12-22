//! Which `@keyframes` rule a name stands for (CSS Animations 1 §3, CSS Cascade 5 §6.4.3).

use crate::Viewport;
use crate::cascade::{Tri, cascade_layer_order_position, media_state};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// One definition for each name. `@keyframes` stands above `@-webkit-keyframes`, a later
/// layer above an earlier one, and then the last rule counts. A definition whose conditions
/// are not known has no frames, because then nobody knows whether it is the one.
pub(super) fn definitions(
    table: &sm::BuiltCssCascade,
    viewport: Option<Viewport>,
) -> Vec<sm::BuiltCssKeyframes> {
    let mut chosen: BTreeMap<&str, (Rank, sm::BuiltCssKeyframes)> = BTreeMap::new();
    for rule in &table.keyframes {
        let states = (rule.when.iter()).map(|condition| media_state(condition, viewport, None).0);
        let holds = states.fold(Tri::Yes, Tri::and);
        if holds == Tri::No {
            continue;
        }
        let layer = cascade_layer_order_position(table, rule.layer.as_deref());
        let rank = (!rule.webkit_prefixed, layer, rule.source_order);
        if (chosen.get(rule.name.as_str())).is_some_and(|(above, _)| *above > rank) {
            continue;
        }
        let mut rule_there = rule.clone();
        if holds == Tri::Maybe {
            rule_there.frames.clear();
        }
        chosen.insert(&rule.name, (rank, rule_there));
    }
    chosen.into_values().map(|(_, rule)| rule).collect()
}

/// Outside of `-webkit-`, place of the layer, place in the source.
type Rank = (bool, Option<i64>, u32);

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
