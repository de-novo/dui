//! Custom properties of the document: the winning fact and its value.

use super::{Collected, Scope, Target, VarFact, custom_name};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub(super) struct SolvedVar {
    pub(super) certain: Option<String>,
    pub(super) uncertain: bool,
}

pub(super) enum ResolveError {
    Missing,
    Cyclic,
    DepthLimit,
    FallbackDependencies,
    Competing,
}

pub(super) struct Variables {
    pub(super) root: BTreeMap<String, SolvedVar>,
    pub(super) body: BTreeMap<String, SolvedVar>,
}

impl Variables {
    fn specified_on(&self, element: Target, name: &str) -> Option<(Target, &SolvedVar)> {
        if element == Target::Body
            && let Some(value) = self.body.get(name)
        {
            return Some((Target::Body, value));
        }
        self.root.get(name).map(|value| (Target::Root, value))
    }
}

pub(super) fn vars_for(collected: &Collected, target: Target, scheme: Option<Scope>) -> Variables {
    Variables {
        root: solve_facts(&facts_on(collected, Target::Root, scheme)),
        body: if target == Target::Body {
            solve_facts(&facts_on(collected, Target::Body, scheme))
        } else {
            BTreeMap::new()
        },
    }
}

fn facts_on(collected: &Collected, element: Target, scheme: Option<Scope>) -> Vec<&VarFact> {
    let base = match element {
        Target::Root => Scope::Root,
        Target::Body => Scope::Body,
    };
    collected
        .vars
        .iter()
        .filter(|fact| {
            fact.element == element
                && (fact.scope == base || scheme.is_some_and(|scope| fact.scope == scope))
        })
        .collect()
}

fn solve_facts(facts: &[&VarFact]) -> BTreeMap<String, SolvedVar> {
    let mut names = BTreeSet::new();
    for fact in facts {
        names.insert(fact.name.as_str());
    }
    let mut solved = BTreeMap::new();
    for name in names {
        let mut best_certain: Option<(Rank, &VarFact)> = None;
        let mut best_possible: Option<(Rank, &VarFact)> = None;
        for fact in facts.iter().copied().filter(|fact| fact.name == name) {
            let rank = cascade_rank(fact.important, fact.layer, fact.specificity, fact.order);
            if fact.uncertain {
                if best_possible.as_ref().is_none_or(|(old, _)| rank > *old) {
                    best_possible = Some((rank, fact));
                }
            } else if best_certain.as_ref().is_none_or(|(old, _)| rank >= *old) {
                best_certain = Some((rank, fact));
            }
        }
        let uncertain = match (best_certain, best_possible) {
            (Some((certain_rank, _)), Some((possible_rank, _))) => possible_rank > certain_rank,
            (None, Some(_)) => true,
            _ => false,
        };
        solved.insert(
            name.to_owned(),
            SolvedVar {
                certain: best_certain.map(|(_, fact)| fact.value.clone()),
                uncertain,
            },
        );
    }
    solved
}

pub(super) type Rank = (bool, usize, u32, u32);

pub(super) fn cascade_rank(important: bool, layer: usize, specificity: u32, order: u32) -> Rank {
    let layer = if important {
        usize::MAX.saturating_sub(layer.saturating_add(1))
    } else {
        layer
    };
    (important, layer, specificity, order)
}

pub(super) fn resolve_text(
    raw: &str,
    element: Target,
    vars: &Variables,
    refinement: bool,
    stack: &mut Vec<(Target, String)>,
    depth: usize,
) -> Result<String, ResolveError> {
    if depth >= 8 {
        return Err(ResolveError::DepthLimit);
    }
    let raw = raw.trim();
    if let Some((name, fallback)) = split_var(raw) {
        // A reference in a custom property's fallback contributes a dependency even
        // when the primary value is present. Avoid treating an unexamined graph as acyclic.
        if let Some((owner, property)) = stack.last()
            && *owner == element
            && let Some(text) = fallback
        {
            if split_var(text).is_some_and(|(dependency, _)| dependency == property.as_str()) {
                return Err(ResolveError::Cyclic);
            }
            if text.contains('\\') || text.to_ascii_lowercase().contains("var(") {
                return Err(ResolveError::FallbackDependencies);
            }
        }
        return resolve_name(name, fallback, element, vars, refinement, stack, depth);
    }
    if raw.contains("var(") {
        return resolve_embedded(raw, element, vars, refinement, stack, depth);
    }
    Ok(raw.to_owned())
}

fn resolve_name(
    name: &str,
    fallback: Option<&str>,
    element: Target,
    vars: &Variables,
    refinement: bool,
    stack: &mut Vec<(Target, String)>,
    depth: usize,
) -> Result<String, ResolveError> {
    let Some((owner, slot)) = vars.specified_on(element, name) else {
        return match fallback {
            Some(fallback) => resolve_text(fallback, element, vars, refinement, stack, depth + 1),
            None => Err(ResolveError::Missing),
        };
    };
    if slot.uncertain && !refinement {
        return Err(ResolveError::Competing);
    }
    if stack
        .iter()
        .any(|(target, seen)| *target == owner && seen == name)
    {
        return Err(ResolveError::Cyclic);
    }
    let Some(value) = slot.certain.as_deref() else {
        return match fallback {
            Some(fallback) => resolve_text(fallback, element, vars, refinement, stack, depth + 1),
            None => Err(ResolveError::Competing),
        };
    };
    // Substitutions in an inherited property use the environment of its declaring element.
    stack.push((owner, name.to_owned()));
    let resolved = resolve_text(value, owner, vars, refinement, stack, depth + 1);
    stack.pop();
    if let Some(fallback) = fallback {
        match &resolved {
            Err(ResolveError::Missing) => {
                return resolve_text(fallback, element, vars, refinement, stack, depth + 1);
            }
            Err(ResolveError::Cyclic) => {
                // On the same element the caller may be part of the cycle. An ordinary
                // declaration, or a reference across inheritance, cannot be a member.
                if element == owner && !stack.is_empty() {
                    return Err(ResolveError::FallbackDependencies);
                }
                return resolve_text(fallback, element, vars, refinement, stack, depth + 1);
            }
            Ok(_)
            | Err(
                ResolveError::DepthLimit
                | ResolveError::FallbackDependencies
                | ResolveError::Competing,
            ) => {}
        }
    }
    resolved
}

fn resolve_embedded(
    raw: &str,
    element: Target,
    vars: &Variables,
    refinement: bool,
    stack: &mut Vec<(Target, String)>,
    depth: usize,
) -> Result<String, ResolveError> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(index) = rest.find("var(") {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let Some(end) = matching_paren(after, 3) else {
            return Err(ResolveError::Missing);
        };
        let call = &after[..=end];
        out.push_str(&resolve_text(
            call,
            element,
            vars,
            refinement,
            stack,
            depth + 1,
        )?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn split_var(raw: &str) -> Option<(&str, Option<&str>)> {
    let raw = raw.trim();
    if !raw.starts_with("var(") || !raw.ends_with(')') {
        return None;
    }
    let end = matching_paren(raw, 3)?;
    if end + 1 != raw.len() {
        return None;
    }
    let inner = raw[4..end].trim();
    let mut depth = 0usize;
    for (index, character) in inner.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let name = inner[..index].trim();
                let fallback = inner[index + 1..].trim();
                if custom_name(name) && !fallback.is_empty() {
                    return Some((name, Some(fallback)));
                }
                return None;
            }
            _ => {}
        }
    }
    custom_name(inner).then_some((inner, None))
}

fn matching_paren(text: &str, open_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in text.char_indices().skip(open_index) {
        match character {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}
