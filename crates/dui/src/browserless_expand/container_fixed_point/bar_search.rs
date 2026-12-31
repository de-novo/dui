//! Finds the sizes of query containers that wait for a scrollbar.
//!
//! Whether a box needs a scrollbar can wait for its contents, the contents for a condition on
//! the width of a container, and that width for the scrollbar. A browser lays the contents out
//! without the scrollbar first and adds it only where they reach out of the box
//! (<https://drafts.csswg.org/css-overflow-3/#scrollbar-layout>). So the search takes the
//! scrollbars as absent. What it finds is a guess: it counts only when a layout that takes
//! nothing for granted proves the same sizes.

use super::{ContainerFixedPointExpansion, ContainerRound, ContainerRounds, Expand};
use crate::{
    archive_text::FontSession,
    browserless_expand::{page_layout::OpenBars, step_times::StepTimes},
};
use dui_core::source_model as sm;
use dui_expand::{ExpandError, ExpandOptions, ExpandedModel};
use std::collections::{BTreeMap, BTreeSet};

/// Whether sizes that wait for a scrollbar may still be looked for. It takes several layouts, so
/// a document gets one search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::browserless_expand) enum BarSearch {
    Allowed,
    Over,
}

/// How often a search works out the styles of the page.
const MOST_STYLE_PASSES: usize = 2;

type Sizes = BTreeMap<String, f64>;

impl BarSearch {
    /// Whether to search beyond `end`, the end of the rounds for `component`. It says so once.
    pub(in crate::browserless_expand) fn starts_at(
        &mut self,
        end: &ContainerFixedPointExpansion,
        component: &str,
    ) -> bool {
        let starts = *self == Self::Allowed && waits_for_a_bar(end, component);
        if starts {
            *self = Self::Over;
        }
        starts
    }
}

/// `end`, the end of the rounds, or the expansion that proves the sizes that a search beyond it
/// finds.
pub(in crate::browserless_expand) fn expand_without_bars(
    fonts: &mut FontSession<'_>,
    model: &sm::SourceModel,
    options: &ExpandOptions,
    expand: Expand,
    mut end: ContainerFixedPointExpansion,
) -> Result<ContainerFixedPointExpansion, ExpandError> {
    let Some(pages) = ContainerRounds::of(model, options, expand) else {
        return Ok(end);
    };
    let mut times = std::mem::take(&mut end.times);
    let (found, tried) = pages.without_bars(&end, &mut times, fonts)?;
    let rounds = end.rounds + tried;
    Ok(match found {
        Some(round) => pages.settled(round, rounds, end.layout_error, times),
        None => ContainerFixedPointExpansion {
            rounds,
            times,
            ..end
        },
    })
}

/// `next` has all sizes of `sizes` and others.
fn adds_to(sizes: &Sizes, next: &Sizes) -> bool {
    next.len() > sizes.len() && sizes.iter().all(|(id, size)| next.get(id) == Some(size))
}

fn has_open_rules(expanded: &ExpandedModel) -> bool {
    let report = &expanded.report.built_css_cascade;
    !report.undecided_container_rules.is_empty()
}

impl ContainerRounds<'_> {
    /// The round that proves the sizes that a search beyond `end` finds, if there is one, and how
    /// many passes that took.
    fn without_bars(
        &self,
        end: &ContainerFixedPointExpansion,
        times: &mut StepTimes,
        fonts: &mut FontSession<'_>,
    ) -> Result<(Option<ContainerRound>, usize), ExpandError> {
        let known = &end.proven_container_inline_sizes;
        let Some(mut sizes) = self.more_sizes(times, fonts, &end.expanded, known) else {
            return Ok((None, 0));
        };
        for pass in 1..=MOST_STYLE_PASSES {
            let expanded = self.styles(times, &sizes)?;
            // Rules that are open can stand for a container whose size is still to be found.
            if has_open_rules(&expanded)
                && let Some(next) = self.more_sizes(times, fonts, &expanded, &sizes)
            {
                sizes = next;
                continue;
            }
            let round = self.laid_out(times, fonts, expanded);
            if round.proven == sizes {
                return Ok((Some(round), pass));
            }
            if !adds_to(&sizes, &round.proven) {
                return Ok((None, pass));
            }
            sizes = round.proven;
        }
        Ok((None, MOST_STYLE_PASSES))
    }

    /// The sizes in `expanded` without the open scrollbars, when they add to `sizes`.
    fn more_sizes(
        &self,
        times: &mut StepTimes,
        fonts: &mut FontSession<'_>,
        expanded: &ExpandedModel,
        sizes: &Sizes,
    ) -> Option<Sizes> {
        let found = self.layout(times, fonts, expanded, OpenBars::Absent);
        let (next, _) = found.ok()?;
        adds_to(sizes, &next).then_some(next)
    }
}

/// A rule is open that waits for a container, and whether a box around that container has a
/// vertical scrollbar is open too.
fn waits_for_a_bar(end: &ContainerFixedPointExpansion, component: &str) -> bool {
    let Some(layout) = &end.layout else {
        return false;
    };
    let report = &end.expanded.report.built_css_cascade;
    let rules = report.undecided_container_rules.values().flatten();
    let waiting: BTreeSet<_> = rules
        .flat_map(|rule| rule.waiting_container_ids.iter().map(String::as_str))
        .collect();
    let facts = &layout.facts;
    let mut components = end.expanded.model.components.iter();
    !waiting.is_empty()
        && facts.values().any(|facts| facts.vertical_bar_open)
        && components
            .find(|candidate| candidate.id == component)
            .is_some_and(|component| {
                let is_open = |id: &str| facts.get(id).is_some_and(|it| it.vertical_bar_open);
                has_one_under(&component.root, false, &is_open, &waiting)
            })
}

/// Whether one of `waiting` is a box with an open scrollbar, or in one. `under` says that `node`
/// is in one.
fn has_one_under(
    node: &sm::Node,
    under: bool,
    is_open: &impl Fn(&str) -> bool,
    waiting: &BTreeSet<&str>,
) -> bool {
    let mut under = under;
    let mut shadow = None;
    if let sm::Node::Element(element) = node {
        under = under || is_open(&element.id);
        if under && waiting.contains(element.id.as_str()) {
            return true;
        }
        let root = element.shadow_root.as_deref();
        shadow = root.and_then(|root| root.children.as_ref());
    }
    let in_shadow = shadow.into_iter().flatten();
    in_shadow
        .chain(node.children())
        .any(|child| has_one_under(child, under, is_open, waiting))
}
