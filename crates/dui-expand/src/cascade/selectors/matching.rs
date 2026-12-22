//! Compound, complex, relative and pseudo-class selector matching.

use super::language::{
    dialog_modal_state, language_state, observed_control_flag, observed_placeholder_shown,
    popover_open_state, selector_directionality,
};
use super::state::{
    attr_presence_state, attr_state, disabled_by_ancestor, focus_state, nth_matches,
    relative_positions, sibling_position, subtree_autofocus_state,
};
use crate::cascade::cache::{COMPLEX_MATCH_CACHE, COMPOUND_MATCH_CACHE};
use crate::cascade::element_tree::{ElementTree, MAX_SELECTOR_DEPTH};
use crate::cascade::evidence::{SelectorDirectionality, Tri};
use crate::cascade::identity::{nested_selector_identity, selector_compound_identity};
use crate::cascade::target_current;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

type RelativeMatchCache = BTreeMap<(usize, usize), Tri>;

struct RelativeMatcher<'a> {
    pub(in crate::cascade) selector: &'a sm::CssSelectorAst,
    selector_identity: usize,
    pub(in crate::cascade) tree: &'a ElementTree,
}

impl RelativeMatcher<'_> {
    fn step(
        &self,
        combinator: sm::CssCombinator,
        compound_index: usize,
        element_index: usize,
        depth: usize,
        cache: &mut RelativeMatchCache,
    ) -> Tri {
        if depth > 24 {
            return Tri::Maybe;
        }
        if matches!(
            combinator,
            sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
        ) && self.tree.element(element_index).positional_unknown
        {
            return Tri::Maybe;
        }
        let mut state = Tri::No;
        for candidate in relative_positions(self.tree, element_index, combinator) {
            state = state.or(self.compound(compound_index, candidate, depth + 1, cache));
            if state == Tri::Yes {
                break;
            }
        }
        state
    }

    fn compound(
        &self,
        compound_index: usize,
        element_index: usize,
        depth: usize,
        cache: &mut RelativeMatchCache,
    ) -> Tri {
        if depth > 24 {
            return Tri::Maybe;
        }
        let key = (element_index, compound_index);
        if let Some(cached) = cache.get(&key) {
            return *cached;
        }
        let own = match_compound(
            &self.selector.compounds[compound_index],
            selector_compound_identity(self.selector_identity, compound_index),
            self.tree,
            element_index,
            depth + 1,
        );
        let state = if own == Tri::No {
            Tri::No
        } else if compound_index + 1 == self.selector.compounds.len() {
            own
        } else {
            let rest = self.step(
                self.selector.combinators[compound_index],
                compound_index + 1,
                element_index,
                depth + 1,
                cache,
            );
            own.and(rest)
        };
        cache.insert(key, state);
        state
    }
}

fn match_relative_selector(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    anchor: usize,
    depth: usize,
) -> Tri {
    if depth > 24
        || selector.parse_error
        || selector.compounds.is_empty()
        || selector.combinators.len() + 1 != selector.compounds.len()
    {
        return Tri::Maybe;
    }
    let leading = selector
        .relative_combinator
        .unwrap_or(sm::CssCombinator::Descendant);
    if matches!(
        leading,
        sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
    ) && tree.element(anchor).positional_unknown
    {
        return Tri::Maybe;
    }
    let matcher = RelativeMatcher {
        selector,
        selector_identity,
        tree,
    };
    let mut state = Tri::No;
    let mut cache = BTreeMap::new();
    for candidate in relative_positions(tree, anchor, leading) {
        state = state.or(matcher.compound(0, candidate, depth + 1, &mut cache));
        if state == Tri::Yes {
            break;
        }
    }
    state
}

fn match_has(
    pseudo: &sm::CssPseudoClass,
    tree: &ElementTree,
    index: usize,
    depth: usize,
    compound_identity: usize,
    pseudo_index: usize,
) -> Tri {
    if depth > 24 {
        return Tri::Maybe;
    }
    let mut out = Tri::No;
    for (nested_index, selector) in pseudo.selectors.iter().enumerate() {
        let nested_identity =
            nested_selector_identity(compound_identity, pseudo_index, nested_index);
        if selector.compounds.is_empty() {
            out = out.or(Tri::Maybe);
            continue;
        }
        // `:has()` is decided against the expanded render tree. Placeholder nodes are
        // concrete replacement UI in that tree, not hidden source elements that can later
        // acquire selector-matching classes; positional and attribute evidence still keep
        // genuinely opaque matches uncertain.
        out = out.or(match_relative_selector(
            selector,
            nested_identity,
            tree,
            index,
            depth + 1,
        ));
    }
    out
}

fn match_pseudo(
    pseudo: &sm::CssPseudoClass,
    tree: &ElementTree,
    index: usize,
    depth: usize,
    compound_identity: usize,
    pseudo_index: usize,
) -> Tri {
    if pseudo.element
        || matches!(
            pseudo.name.as_str(),
            "before" | "after" | "first-line" | "first-letter" | "selection" | "backdrop"
        )
    {
        return Tri::No;
    }
    let element = tree.element(index);
    match pseudo.name.as_str() {
        "host" => Tri::No,
        "lang" => language_state(tree, index, pseudo.argument.as_deref()),
        "focus" => focus_state(tree, index),
        // An element that has the focus since the page was loaded shows it (Selectors 4 §9.3).
        "focus-visible" => focus_state(tree, index),
        "focus-within" => subtree_autofocus_state(tree, index, depth + 1),
        "hover" | "active" | "target" | "visited" | "link" => Tri::No,
        "target-current" => target_current::state(tree, index),
        "user-invalid" | "user-valid" | "-moz-ui-invalid" | "-moz-ui-valid" => Tri::No,
        "root" => {
            if element.tag == "html" && element.parent.is_none() {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        "empty" => element.empty,
        "first-child" | "last-child" | "only-child" | "first-of-type" | "last-of-type"
        | "only-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let of_type = pseudo.name.ends_with("of-type");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            let matched = match pseudo.name.as_str() {
                "first-child" | "first-of-type" => position == 1,
                "last-child" | "last-of-type" => position == count,
                _ => count == 1,
            };
            if matched { Tri::Yes } else { Tri::No }
        }
        "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let Some(argument) = pseudo.argument.as_deref() else {
                return Tri::Maybe;
            };
            let of_type = pseudo.name.contains("of-type");
            let last = pseudo.name.starts_with("nth-last");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            match nth_matches(position, count, argument, last) {
                Some(true) => Tri::Yes,
                Some(false) => Tri::No,
                None => Tri::Maybe,
            }
        }
        "disabled" | "enabled" => {
            let disabled =
                attr_presence_state(element, "disabled").or(disabled_by_ancestor(tree, index));
            let supported = matches!(
                element.tag.as_str(),
                "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
            );
            let state = if supported { disabled } else { Tri::No };
            if pseudo.name == "disabled" {
                state
            } else {
                state.not()
            }
        }
        "checked" => observed_control_flag(element, "data-dui-control-checked")
            .or_else(|| observed_control_flag(element, "data-dui-control-selected"))
            .unwrap_or_else(|| {
                attr_state(
                    element,
                    &sm::CssAttributeSelector {
                        name: "checked".into(),
                        operator: None,
                        value: None,
                        case_insensitive: false,
                    },
                )
            }),
        "indeterminate" => {
            observed_control_flag(element, "data-dui-control-indeterminate").unwrap_or(Tri::Maybe)
        }
        // HTML §4.16.3 makes these pseudos match only inputs whose value the user
        // agent autofilled. The deterministic browserless runtime has no autofill
        // store and performs no autofill action, so neither pseudo can match there.
        "autofill" | "-webkit-autofill" => Tri::No,
        "placeholder-shown" => observed_placeholder_shown(element).unwrap_or(Tri::Maybe),
        "popover-open" => popover_open_state(element),
        "modal" => dialog_modal_state(element),
        "dir" => {
            let Some(argument) = pseudo.argument.as_deref() else {
                return Tri::Maybe;
            };
            let expected = argument.trim().to_ascii_lowercase();
            match (selector_directionality(tree, index), expected.as_str()) {
                (SelectorDirectionality::Unknown, _) => Tri::Maybe,
                (SelectorDirectionality::Ltr, "ltr") | (SelectorDirectionality::Rtl, "rtl") => {
                    Tri::Yes
                }
                (_, "ltr" | "rtl") => Tri::No,
                _ => Tri::Maybe,
            }
        }
        "is" | "where" => {
            pseudo
                .selectors
                .iter()
                .enumerate()
                .fold(Tri::No, |state, (nested_index, selector)| {
                    state.or(match_complex(
                        selector,
                        nested_selector_identity(compound_identity, pseudo_index, nested_index),
                        tree,
                        index,
                        depth + 1,
                    ))
                })
        }
        "not" => pseudo
            .selectors
            .iter()
            .enumerate()
            .fold(Tri::No, |state, (nested_index, selector)| {
                state.or(match_complex(
                    selector,
                    nested_selector_identity(compound_identity, pseudo_index, nested_index),
                    tree,
                    index,
                    depth + 1,
                ))
            })
            .not(),
        "has" => match_has(
            pseudo,
            tree,
            index,
            depth + 1,
            compound_identity,
            pseudo_index,
        ),
        _ => Tri::Maybe,
    }
}

fn match_compound_uncached(
    compound: &sm::CssSelectorCompound,
    compound_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > MAX_SELECTOR_DEPTH {
        return Tri::Maybe;
    }
    let element = tree.element(index);
    if crate::cascade::generated_tags::compound_excluded(compound, &element.tag) {
        return Tri::No;
    }
    let mut result = Tri::Yes;
    if let Some(namespace) = &compound.namespace {
        result = result.and(element_namespace_state(tree, index, namespace));
    }
    if let Some(tag) = &compound.tag {
        result = result.and(if &element.tag == tag {
            Tri::Yes
        } else if element.opaque_component {
            // An undescribed component is not the platform tag it was invoked as. Its
            // rendered root may be the requested intrinsic tag, zero nodes, or several.
            Tri::Maybe
        } else {
            Tri::No
        });
    }
    for class in &compound.classes {
        result = result.and(element.classes.contains(class));
    }
    for id in &compound.ids {
        result = result.and(attr_state(
            element,
            &sm::CssAttributeSelector {
                name: "id".into(),
                operator: Some(sm::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        ));
    }
    for attribute in &compound.attributes {
        result = result.and(attr_state(element, attribute));
    }
    for (pseudo_index, pseudo) in compound.pseudo_classes.iter().enumerate() {
        if result == Tri::No {
            break;
        }
        result = result.and(match_pseudo(
            pseudo,
            tree,
            index,
            depth + 1,
            compound_identity,
            pseudo_index,
        ));
    }
    result
}

pub(crate) const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";

pub(crate) const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Namespace test for a compound qualified by a default `@namespace`. The element's
/// namespace follows HTML tree construction (`mark_svg_namespace`): `svg` opens the SVG
/// namespace and `foreignObject` returns to HTML. dui does not model MathML tree
/// construction, so an element inside `math` cannot be proven to be in the HTML namespace.
/// An undescribed component may render any element, so its namespace stays open.
pub(in crate::cascade) fn element_namespace_state(
    tree: &ElementTree,
    index: usize,
    namespace: &str,
) -> Tri {
    let element = tree.element(index);
    if element.opaque_component {
        return Tri::Maybe;
    }
    if element.svg_namespace {
        return if namespace == SVG_NAMESPACE {
            Tri::Yes
        } else {
            Tri::No
        };
    }
    if namespace == SVG_NAMESPACE {
        return Tri::No;
    }
    let inside_math = std::iter::once(index)
        .chain(tree.ancestors(index))
        .take_while(|ancestor| {
            !tree
                .element(*ancestor)
                .tag
                .eq_ignore_ascii_case("foreignobject")
        })
        .any(|ancestor| tree.element(ancestor).tag == "math");
    if inside_math {
        Tri::Maybe
    } else if namespace == HTML_NAMESPACE {
        Tri::Yes
    } else {
        Tri::No
    }
}

fn match_compound(
    compound: &sm::CssSelectorCompound,
    compound_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    // Simple requirements are cheaper to test than to intern per element.
    if depth == 1 || (compound.pseudo_classes.is_empty() && compound.namespace.is_none()) {
        return match_compound_uncached(compound, compound_identity, tree, index, depth);
    }
    let key = (
        tree.evaluation_scope,
        compound_identity,
        index,
        depth.min(MAX_SELECTOR_DEPTH + 1),
    );
    if let Some(cached) = COMPOUND_MATCH_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let result = match_compound_uncached(compound, compound_identity, tree, index, depth);
    COMPOUND_MATCH_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result);
    });
    result
}

fn previous_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    siblings
        .iter()
        .position(|sibling| *sibling == index)
        .and_then(|position| position.checked_sub(1))
        .map(|position| siblings[position])
}

fn match_complex_uncached(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > MAX_SELECTOR_DEPTH || selector.compounds.is_empty() {
        return Tri::Maybe;
    }
    // CSS selectors are conjunctions. Even when a parser error leaves part of the
    // selector opaque, a definite mismatch in a parsed required compound is enough to
    // disprove the whole selector; only a potentially matching partial parse stays uncertain.
    let partially_opaque = selector.parse_error;
    fn rec(
        selector: &sm::CssSelectorAst,
        selector_identity: usize,
        tree: &ElementTree,
        compound_index: usize,
        element_index: usize,
        depth: usize,
    ) -> Tri {
        let own = match_compound(
            &selector.compounds[compound_index],
            selector_compound_identity(selector_identity, compound_index),
            tree,
            element_index,
            depth + 1,
        );
        if own == Tri::No {
            return Tri::No;
        }
        if compound_index == 0 {
            return own;
        }
        let combinator = selector.combinators[compound_index - 1];
        let rest = match combinator {
            sm::CssCombinator::Child => tree
                .element(element_index)
                .parent
                .map(|parent| {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        parent,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            parent,
                            depth + 1,
                        ))
                    }
                })
                .unwrap_or(Tri::No),
            sm::CssCombinator::Descendant => {
                let mut out = Tri::No;
                for ancestor in tree.ancestors(element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        ancestor,
                        depth + 1,
                    );
                    if left != Tri::No {
                        out = out.or(left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            ancestor,
                            depth + 1,
                        )));
                        if out == Tri::Yes {
                            break;
                        }
                    }
                }
                out
            }
            sm::CssCombinator::AdjacentSibling => {
                if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else if let Some(previous) = previous_sibling(tree, element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        selector_compound_identity(selector_identity, compound_index - 1),
                        tree,
                        previous,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(
                            selector,
                            selector_identity,
                            tree,
                            compound_index - 1,
                            previous,
                            depth + 1,
                        ))
                    }
                } else if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    Tri::No
                }
            }
            sm::CssCombinator::GeneralSibling => {
                if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    let mut out = Tri::No;
                    let mut current = previous_sibling(tree, element_index);
                    while let Some(previous) = current {
                        let left = match_compound(
                            &selector.compounds[compound_index - 1],
                            selector_compound_identity(selector_identity, compound_index - 1),
                            tree,
                            previous,
                            depth + 1,
                        );
                        if left != Tri::No {
                            out = out.or(left.and(rec(
                                selector,
                                selector_identity,
                                tree,
                                compound_index - 1,
                                previous,
                                depth + 1,
                            )));
                            if out == Tri::Yes {
                                break;
                            }
                        }
                        current = previous_sibling(tree, previous);
                    }
                    out
                }
            }
        };
        own.and(rest)
    }
    let state = rec(
        selector,
        selector_identity,
        tree,
        selector.compounds.len() - 1,
        index,
        depth,
    );
    if partially_opaque && state != Tri::No {
        Tri::Maybe
    } else {
        state
    }
}

pub(in crate::cascade) fn match_complex(
    selector: &sm::CssSelectorAst,
    selector_identity: usize,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    // Top-level matches are already memoized by rule or complete state row.
    if depth == 0 {
        return match_complex_uncached(selector, selector_identity, tree, index, depth);
    }
    let key = (
        tree.evaluation_scope,
        selector_identity,
        index,
        depth.min(MAX_SELECTOR_DEPTH + 1),
    );
    if let Some(cached) = COMPLEX_MATCH_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let result = match_complex_uncached(selector, selector_identity, tree, index, depth);
    COMPLEX_MATCH_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result);
    });
    result
}
