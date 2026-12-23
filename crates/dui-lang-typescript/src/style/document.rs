//! Document background and text proven from plain authored stylesheets.
//!
//! When built CSS is absent and source stylesheets are plain CSS, custom properties are resolved
//! across the import-ordered local graph. Build-time-only at-rules are never emulated. Competing,
//! conditional, missing, and cyclic values stay unresolved instead of being guessed.

mod collect;
mod placement;
mod unresolved;
mod variables;

use crate::syntax::File;
use collect::walk;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use placement::scope_for;
use std::collections::BTreeMap;
use std::sync::Arc;
pub(crate) use unresolved::unresolved_for_build;
use variables::{Rank, ResolveError, Variables, cascade_rank, resolve_text, vars_for};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Target {
    Root,
    Body,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Scope {
    Root,
    Body,
    Dark,
    Light,
}

#[derive(Clone)]
struct Frame {
    uncertain: bool,
    scheme: Option<m::ColorScheme>,
    layer: usize,
    selector: String,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            uncertain: false,
            scheme: None,
            layer: usize::MAX,
            selector: String::new(),
        }
    }
}

struct VarFact {
    name: String,
    value: String,
    important: bool,
    layer: usize,
    order: u32,
    specificity: u32,
    uncertain: bool,
    scope: Scope,
    /// Element the custom property is specified on. A root theme value is inherited and must not
    /// replace a custom property specified directly on the body.
    element: Target,
}

struct DeclFact {
    target: Target,
    property: P,
    raw: String,
    important: bool,
    layer: usize,
    order: u32,
    specificity: u32,
    uncertain: bool,
    scheme: Option<m::ColorScheme>,
    text: String,
    location: m::Location,
}

struct Collected {
    vars: Vec<VarFact>,
    decls: Vec<DeclFact>,
    order: u32,
    layers: Vec<String>,
}

pub(crate) fn supplement(
    base: Option<m::DocumentStyle>,
    files: &BTreeMap<String, Arc<File>>,
    order: &[String],
    artifact: &[String],
    bundle: bool,
) -> Option<m::DocumentStyle> {
    let mut collected = Collected {
        vars: Vec::new(),
        decls: Vec::new(),
        order: 0,
        layers: Vec::new(),
    };
    for path in order {
        if artifact.iter().any(|built| built == path)
            || !path.ends_with(".css")
            || path.ends_with(".module.css")
        {
            continue;
        }
        let Some(file) = files.get(path) else {
            continue;
        };
        walk(
            file,
            file.tree.root_node(),
            &Frame::default(),
            &mut collected,
        );
    }
    let proved = prove(&collected);
    if proved.is_empty() {
        return base;
    }
    let mut document = base.unwrap_or_default();
    for target in [Target::Root, Target::Body] {
        for property in [P::Background, P::Color] {
            merge_property(&mut document, target, property, &proved, bundle);
        }
    }
    if document
        .root
        .as_ref()
        .is_some_and(|element| element.style.is_empty())
    {
        document.root = None;
    }
    if document
        .body
        .as_ref()
        .is_some_and(|element| element.style.is_empty())
    {
        document.body = None;
    }
    let empty = document.root.is_none()
        && document.body.is_none()
        && document.display_classes.is_empty()
        && document.external_stylesheets.is_empty()
        && document.font_faces.is_empty();
    (!empty).then_some(document)
}

fn merge_property(
    document: &mut m::DocumentStyle,
    target: Target,
    property: P,
    proved: &[(Target, m::StyleDeclaration)],
    bundle: bool,
) {
    let incoming: Vec<m::StyleDeclaration> = proved
        .iter()
        .filter(|(fact_target, declaration)| {
            *fact_target == target && declaration.property == property
        })
        .map(|(_, declaration)| declaration.clone())
        .collect();
    if incoming.is_empty() {
        return;
    }
    let slot = match target {
        Target::Root => &mut document.root,
        Target::Body => &mut document.body,
    };
    let element = slot.get_or_insert_with(|| m::DocumentElementStyle { style: Vec::new() });
    if bundle
        && element
            .style
            .iter()
            .any(|declaration| declaration.property == property && proven(&declaration.value))
    {
        return;
    }
    if bundle {
        element
            .style
            .retain(|declaration| declaration.property != property || proven(&declaration.value));
        if element
            .style
            .iter()
            .any(|declaration| declaration.property == property)
        {
            return;
        }
    } else {
        element
            .style
            .retain(|declaration| declaration.property != property);
    }
    element.style.extend(incoming);
}

fn proven(value: &V) -> bool {
    match value {
        V::Color { .. }
        | V::Keyword { .. }
        | V::Length { .. }
        | V::Number { .. }
        | V::Clamp { .. }
        | V::Token {
            resolved: Some(_), ..
        } => true,
        V::Unresolved {
            refinement: Some(inner),
            ..
        } => matches!(inner.as_ref(), V::Color { .. }),
        _ => false,
    }
}

fn prove(collected: &Collected) -> Vec<(Target, m::StyleDeclaration)> {
    let mut out = Vec::new();
    for target in [Target::Root, Target::Body] {
        let base_vars = vars_for(collected, target, None);
        for property in [P::Background, P::Color] {
            let base: Vec<&DeclFact> = collected
                .decls
                .iter()
                .filter(|fact| {
                    fact.target == target && fact.property == property && fact.scheme.is_none()
                })
                .collect();
            let base_solved = solve_decls(&base);
            if let Some(solved) = &base_solved
                && let Some(declaration) = declaration_from(solved, &base_vars, None)
            {
                out.push((target, declaration));
            }
            for scheme in [m::ColorScheme::Dark, m::ColorScheme::Light] {
                let mut candidates = base.clone();
                candidates.extend(collected.decls.iter().filter(|fact| {
                    fact.target == target
                        && fact.property == property
                        && fact.scheme == Some(scheme)
                }));
                let Some(solved) = solve_decls(&candidates) else {
                    continue;
                };
                let scheme_vars = vars_for(collected, target, Some(scope_for(scheme)));
                let Some(declaration) = declaration_from(&solved, &scheme_vars, Some(scheme))
                else {
                    continue;
                };
                if let Some(base_solved) = &base_solved
                    && let Some(base_declaration) = declaration_from(base_solved, &base_vars, None)
                    && same_outcome(&base_declaration, &declaration)
                {
                    continue;
                }
                out.push((target, declaration));
            }
        }
    }
    out
}

fn same_outcome(base: &m::StyleDeclaration, scheme: &m::StyleDeclaration) -> bool {
    match (&base.value, &scheme.value) {
        (V::Color { value: left, .. }, V::Color { value: right, .. }) => left == right,
        (
            V::Unresolved {
                text: left_text,
                reason: left_reason,
                refinement: left_refinement,
            },
            V::Unresolved {
                text: right_text,
                reason: right_reason,
                refinement: right_refinement,
            },
        ) => {
            left_text == right_text
                && left_reason == right_reason
                && left_refinement == right_refinement
        }
        _ => false,
    }
}

struct SolvedDecl<'a> {
    certain: Option<&'a DeclFact>,
    cited: &'a DeclFact,
    challenger: bool,
}

fn solve_decls<'a>(facts: &[&'a DeclFact]) -> Option<SolvedDecl<'a>> {
    let mut best_certain: Option<(Rank, &'a DeclFact)> = None;
    let mut best_possible: Option<(Rank, &'a DeclFact)> = None;
    for fact in facts {
        let rank = cascade_rank(fact.important, fact.layer, fact.specificity, fact.order);
        if fact.uncertain {
            if best_possible.as_ref().is_none_or(|(old, _)| rank > *old) {
                best_possible = Some((rank, fact));
            }
        } else if best_certain.as_ref().is_none_or(|(old, _)| rank >= *old) {
            best_certain = Some((rank, fact));
        }
    }
    let challenger = match (best_certain, best_possible) {
        (Some((certain_rank, _)), Some((possible_rank, _))) => possible_rank > certain_rank,
        (None, Some(_)) => true,
        _ => false,
    };
    let cited = if challenger {
        best_possible.map(|(_, fact)| fact)
    } else {
        best_certain.map(|(_, fact)| fact)
    };
    cited.map(|cited| SolvedDecl {
        certain: best_certain.map(|(_, fact)| fact),
        cited,
        challenger,
    })
}

fn declaration_from(
    solved: &SolvedDecl<'_>,
    vars: &Variables,
    scheme: Option<m::ColorScheme>,
) -> Option<m::StyleDeclaration> {
    let fact = solved.cited;
    let color = color_of(fact, vars, false);
    let value = if solved.challenger {
        V::Unresolved {
            text: fact.text.clone(),
            reason: "Competing or conditional document value".into(),
            refinement: color_refinement(solved.certain.unwrap_or(fact), vars),
        }
    } else {
        match color {
            Some(value) => value,
            None => V::Unresolved {
                text: fact.text.clone(),
                reason: unresolved_reason(fact, vars),
                refinement: color_refinement(fact, vars),
            },
        }
    };
    Some(style_declaration(
        fact.property,
        value,
        scheme,
        &fact.text,
        fact.location.clone(),
    ))
}

fn unresolved_reason(fact: &DeclFact, vars: &Variables) -> String {
    match trace_error(fact, vars) {
        Some(ResolveError::Cyclic) => "Cyclic custom property".into(),
        Some(ResolveError::Missing) => "Missing custom property".into(),
        Some(ResolveError::DepthLimit) => "Custom property resolution depth exceeded".into(),
        Some(ResolveError::FallbackDependencies) => {
            "Unproven custom property fallback dependencies".into()
        }
        _ => "Competing or conditional document value".into(),
    }
}

fn trace_error(fact: &DeclFact, vars: &Variables) -> Option<ResolveError> {
    let mut stack = Vec::new();
    resolve_text(&fact.raw, fact.target, vars, false, &mut stack, 0).err()
}

fn color_refinement(fact: &DeclFact, vars: &Variables) -> Option<Box<V>> {
    match color_of(fact, vars, true) {
        Some(V::Color { value, css }) => Some(Box::new(V::Color { value, css })),
        _ => None,
    }
}

fn color_of(fact: &DeclFact, vars: &Variables, refinement: bool) -> Option<V> {
    let mut stack = Vec::new();
    let resolved = resolve_text(&fact.raw, fact.target, vars, refinement, &mut stack, 0).ok()?;
    let V::Color { value, css } = super::color(&resolved)? else {
        return None;
    };
    Some(V::Color { value, css })
}

fn style_declaration(
    property: P,
    value: V,
    scheme: Option<m::ColorScheme>,
    text: &str,
    location: m::Location,
) -> m::StyleDeclaration {
    m::StyleDeclaration {
        important: None,
        property,
        value,
        when: scheme.map(|color_scheme| m::Condition {
            min_width: None,
            max_width: None,
            interaction: None,
            color_scheme: Some(color_scheme),
            expr: None,
            equals: None,
            highlight: None,
        }),
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.into(),
            location,
        },
    }
}

fn color_property(name: &str) -> Option<P> {
    match name {
        "color" => Some(P::Color),
        "background" | "background-color" => Some(P::Background),
        _ => None,
    }
}

fn split_important(raw: &str) -> (String, bool) {
    let trimmed = raw.trim().trim_end_matches(';').trim();
    if let Some(rest) = trimmed.strip_suffix("!important") {
        (rest.trim().to_owned(), true)
    } else {
        (trimmed.to_owned(), false)
    }
}

fn custom_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("--") else {
        return false;
    };
    css_ident(rest)
}

fn css_ident(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(character) if character.is_ascii_alphabetic() || character == '_' => {}
        _ => return false,
    }
    chars.all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}
