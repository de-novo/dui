//! Document background and text proven from plain authored stylesheets.
//!
//! When built CSS is absent and source stylesheets are plain CSS, custom properties are resolved
//! across the import-ordered local graph. Build-time-only at-rules are never emulated. Competing,
//! conditional, missing, and cyclic values stay unresolved instead of being guessed.

use crate::syntax::{File, children};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tree_sitter::Node as Ast;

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

#[derive(Clone)]
struct SolvedVar {
    certain: Option<String>,
    uncertain: bool,
}

enum ResolveError {
    Missing,
    Cyclic,
    DepthLimit,
    FallbackDependencies,
    Competing,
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

struct Variables {
    root: BTreeMap<String, SolvedVar>,
    body: BTreeMap<String, SolvedVar>,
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

fn vars_for(collected: &Collected, target: Target, scheme: Option<Scope>) -> Variables {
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

type Rank = (bool, usize, u32, u32);

fn cascade_rank(important: bool, layer: usize, specificity: u32, order: u32) -> Rank {
    let layer = if important {
        usize::MAX.saturating_sub(layer.saturating_add(1))
    } else {
        layer
    };
    (important, layer, specificity, order)
}

fn resolve_text(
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

fn walk(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    match node.kind() {
        "stylesheet" | "block" => {
            for child in children(node) {
                walk(file, child, frame, out);
            }
        }
        "media_statement" => {
            let text = file.text(node);
            let query = text
                .trim_start()
                .trim_start_matches("@media")
                .split('{')
                .next()
                .unwrap_or("")
                .trim();
            let nested = media_frame(query, frame);
            if let Some(block) = children(node)
                .into_iter()
                .find(|child| child.kind() == "block")
            {
                walk(file, block, &nested, out);
            }
        }
        "supports_statement" | "scope_statement" => walk_uncertain(file, node, frame, out),
        "rule_set" => {
            let kids = children(node);
            let Some(selectors) = kids.iter().find(|child| child.kind() == "selectors") else {
                return;
            };
            let Some(block) = kids.iter().find(|child| child.kind() == "block") else {
                return;
            };
            let mut nested = frame.clone();
            nested.selector = file.text(*selectors).trim().to_owned();
            walk(file, *block, &nested, out);
        }
        "at_rule" | "postcss_statement" => walk_at(file, node, frame, out),
        "declaration" => record_declaration(file, node, frame, out),
        "ERROR" => {}
        "import_statement"
        | "keyframes_statement"
        | "charset_statement"
        | "namespace_statement" => {}
        _ => walk_uncertain(file, node, frame, out),
    }
}

fn walk_uncertain(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let mut nested = frame.clone();
    nested.uncertain = true;
    for child in children(node) {
        walk(file, child, &nested, out);
    }
}

fn walk_at(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    match at_keyword(file, node) {
        Some("@layer") => walk_layer(file, node, frame, out),
        Some(keyword) if keyword_extends(keyword) => {}
        _ => walk_uncertain(file, node, frame, out),
    }
}

fn walk_layer(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let prelude = rule_prelude(file, node);
    let names: Vec<&str> = prelude
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let valid = !names.is_empty() && names.iter().copied().all(css_ident);
    let Some(block) = block_child(node) else {
        // `@layer a, b;` establishes order and does not wrap declarations.
        if frame.layer == usize::MAX && valid {
            for name in names {
                register_layer(name, out);
            }
        }
        return;
    };
    // A block names one layer. `@layer a, b { ... }` applies nothing.
    if !valid || names.len() != 1 {
        return;
    }
    let mut nested = frame.clone();
    if frame.layer != usize::MAX {
        nested.uncertain = true;
    } else {
        nested.layer = register_layer(names[0], out);
    }
    walk(file, block, &nested, out);
}

fn register_layer(name: &str, out: &mut Collected) -> usize {
    out.layers
        .iter()
        .position(|existing| existing == name)
        .unwrap_or_else(|| {
            out.layers.push(name.to_owned());
            out.layers.len() - 1
        })
}

fn at_keyword<'a>(file: &'a File, node: Ast<'_>) -> Option<&'a str> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "at_keyword")
        .map(|child| file.text(child))
}

fn keyword_extends(keyword: &str) -> bool {
    keyword.starts_with("@layer") && keyword.len() > "@layer".len()
}

fn block_child(node: Ast<'_>) -> Option<Ast<'_>> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "block")
}

fn rule_prelude<'a>(file: &'a File, node: Ast<'_>) -> &'a str {
    let Some(keyword) = children(node)
        .into_iter()
        .find(|child| child.kind() == "at_keyword")
    else {
        return "";
    };
    let start = keyword.end_byte();
    let end = block_child(node)
        .map(|block| block.start_byte())
        .unwrap_or(node.end_byte());
    file.src
        .get(start..end)
        .unwrap_or("")
        .trim()
        .trim_end_matches(';')
        .trim()
}

fn media_frame(query: &str, parent: &Frame) -> Frame {
    let mut frame = parent.clone();
    let query = query.trim();
    if let Some(scheme) = exact_scheme(query) {
        if frame.scheme.is_some_and(|current| current != scheme) {
            frame.uncertain = true;
        } else {
            frame.scheme = Some(scheme);
        }
        return frame;
    }
    frame.uncertain = true;
    frame
}

fn exact_scheme(query: &str) -> Option<m::ColorScheme> {
    let query = query.trim();
    let inner = query.strip_prefix('(')?.strip_suffix(')')?.trim();
    let (name, value) = inner.split_once(':')?;
    if name.trim() != "prefers-color-scheme" {
        return None;
    }
    match value.trim() {
        "dark" => Some(m::ColorScheme::Dark),
        "light" => Some(m::ColorScheme::Light),
        _ => None,
    }
}

fn record_declaration(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let parts = children(node);
    let Some(name) = parts.first().map(|part| file.text(*part).trim()) else {
        return;
    };
    let Some((_, raw)) = file.text(node).split_once(':') else {
        return;
    };
    let (value, important) = split_important(raw);
    if value.is_empty() {
        return;
    }
    let important = important || parts.iter().any(|part| part.kind() == "important");
    if name.starts_with("--") {
        if custom_name(name) {
            record_var(name, &value, important, frame, out);
        }
        return;
    }
    let Some(property) = color_property(name) else {
        return;
    };
    for placement in style_placements(&frame.selector) {
        push_decl(
            file,
            node,
            frame,
            out,
            placement,
            (property, value.clone(), important),
        );
    }
}

fn record_var(name: &str, value: &str, important: bool, frame: &Frame, out: &mut Collected) {
    for placement in var_placements(&frame.selector) {
        let uncertain = placement.uncertain || frame.uncertain;
        let scope = if uncertain {
            placement.scope
        } else {
            frame.scheme.map(scope_for).unwrap_or(placement.scope)
        };
        out.order = out.order.saturating_add(1);
        out.vars.push(VarFact {
            name: name.to_owned(),
            value: value.to_owned(),
            important,
            layer: frame.layer,
            order: out.order,
            specificity: placement.specificity,
            uncertain,
            scope,
            element: placement.target,
        });
    }
}

fn push_decl(
    file: &File,
    node: Ast<'_>,
    frame: &Frame,
    out: &mut Collected,
    placement: Placement,
    (property, raw, important): (P, String, bool),
) {
    out.order = out.order.saturating_add(1);
    out.decls.push(DeclFact {
        target: placement.target,
        property,
        raw,
        important,
        layer: frame.layer,
        order: out.order,
        specificity: placement.specificity,
        uncertain: placement.uncertain || frame.uncertain,
        scheme: placement.scheme.or(frame.scheme),
        text: file
            .text(node)
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_owned(),
        location: file.loc(node),
    });
}

/// Record authored `root` and `body` declarations as unresolved when source stylesheets require a
/// build, so affected document properties stay explicit rather than guessed or silently omitted.
pub(crate) fn unresolved_for_build(
    base: Option<m::DocumentStyle>,
    files: &BTreeMap<String, Arc<File>>,
    order: &[String],
    artifact: &[String],
) -> Option<m::DocumentStyle> {
    let mut document = base.unwrap_or_default();
    let mark_unresolved = |part: &mut m::DocumentElementStyle| {
        for declaration in &mut part.style {
            declaration.value = V::Unresolved {
                text: declaration.from.text.clone(),
                reason: crate::css_source::NEEDS_BUILD_REASON.into(),
                refinement: None,
            };
            declaration.cascade = None;
        }
    };
    if let Some(root) = &mut document.root {
        mark_unresolved(root);
    }
    if let Some(body) = &mut document.body {
        mark_unresolved(body);
    }
    let mut append = |target: Target, property: P, text: String, location: m::Location| {
        let slot = match target {
            Target::Root => &mut document.root,
            Target::Body => &mut document.body,
        };
        let element = slot.get_or_insert_with(|| m::DocumentElementStyle { style: Vec::new() });
        if element
            .style
            .iter()
            .any(|existing| existing.property == property)
        {
            return;
        }
        element.style.push(m::StyleDeclaration {
            important: None,
            property,
            value: V::Unresolved {
                text: text.clone(),
                reason: crate::css_source::NEEDS_BUILD_REASON.into(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: m::StyleSource {
                syntax: m::StyleSyntax::Stylesheet,
                text,
                location,
            },
        });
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
        let mut stack = vec![file.tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.kind() == "rule_set" {
                let kids = children(node);
                let Some(selectors) = kids.iter().find(|child| child.kind() == "selectors") else {
                    continue;
                };
                let Some(block) = kids.iter().find(|child| child.kind() == "block") else {
                    continue;
                };
                let placements = style_placements(file.text(*selectors).trim());
                if placements.is_empty() {
                    continue;
                }
                for child in children(*block) {
                    if child.kind() == "declaration" {
                        let parts = children(child);
                        let Some(name) = parts.first().map(|part| file.text(*part).trim()) else {
                            continue;
                        };
                        let props: &[P] = match name {
                            "background-color" | "background" => &[P::Background],
                            "color" => &[P::Color],
                            "color-scheme" => &[P::ColorScheme],
                            "font-family" => &[P::FontFamily],
                            "font-size" => &[P::FontSize],
                            "font-weight" => &[P::FontWeight],
                            "line-height" => &[P::LineHeight],
                            "letter-spacing" => &[P::LetterSpacing],
                            "word-spacing" => &[P::WordSpacing],
                            "text-shadow" => &[P::TextShadow],
                            "font" => &[P::FontFamily, P::FontSize, P::LineHeight],
                            _ => continue,
                        };
                        let text = file.text(child).trim().to_owned();
                        let location = file.loc(child);
                        for placement in &placements {
                            for &property in props {
                                append(placement.target, property, text.clone(), location.clone());
                            }
                        }
                    } else if child.kind() == "at_rule"
                        || child.kind() == "postcss_statement"
                        || child.kind() == "ERROR"
                    {
                        let text = file.text(child).trim().to_owned();
                        if text.starts_with('@') {
                            let location = file.loc(child);
                            for placement in &placements {
                                for property in [P::Background, P::Color] {
                                    append(
                                        placement.target,
                                        property,
                                        text.clone(),
                                        location.clone(),
                                    );
                                }
                            }
                        }
                    }
                }
                continue;
            }
            stack.extend(children(node).into_iter().rev());
        }
    }
    let empty = document.root.is_none()
        && document.body.is_none()
        && document.display_classes.is_empty()
        && document.external_stylesheets.is_empty()
        && document.style_evidence.is_empty()
        && document.font_faces.is_empty()
        && document.mount_ancestors.is_empty();
    (!empty).then_some(document)
}

struct Placement {
    target: Target,
    specificity: u32,
    uncertain: bool,
    scheme: Option<m::ColorScheme>,
    scope: Scope,
}

fn style_placements(selector: &str) -> Vec<Placement> {
    split_selector_list(selector)
        .into_iter()
        .filter_map(style_placement)
        .collect()
}

fn var_placements(selector: &str) -> Vec<Placement> {
    split_selector_list(selector)
        .into_iter()
        .filter_map(var_placement)
        .collect()
}

fn style_placement(selector: &str) -> Option<Placement> {
    let selector = selector.trim();
    if selector.is_empty() {
        return None;
    }
    if let Some(scheme) = theme_scheme(selector) {
        let target = if selector.starts_with("body") {
            Target::Body
        } else if selector == ".dark" || selector == ".light" {
            return None;
        } else {
            Target::Root
        };
        return Some(Placement {
            target,
            specificity: 2048,
            uncertain: false,
            scheme: Some(scheme),
            scope: scope_for(scheme),
        });
    }
    match document_selector(selector) {
        Some((target, true, specificity)) => Some(Placement {
            target,
            specificity,
            uncertain: false,
            scheme: None,
            scope: if target == Target::Body {
                Scope::Body
            } else {
                Scope::Root
            },
        }),
        Some((target, false, specificity)) => Some(Placement {
            target,
            specificity,
            uncertain: true,
            scheme: None,
            scope: if target == Target::Body {
                Scope::Body
            } else {
                Scope::Root
            },
        }),
        None => None,
    }
}

fn var_placement(selector: &str) -> Option<Placement> {
    let selector = selector.trim();
    if let Some(scheme) = theme_scheme(selector) {
        let on_body = selector.starts_with("body");
        return Some(Placement {
            target: if on_body { Target::Body } else { Target::Root },
            specificity: if on_body { 1025 } else { 1024 },
            uncertain: false,
            scheme: Some(scheme),
            scope: scope_for(scheme),
        });
    }
    match document_selector(selector) {
        Some((Target::Body, certain, specificity)) => Some(Placement {
            target: Target::Body,
            specificity,
            uncertain: !certain,
            scheme: None,
            scope: Scope::Body,
        }),
        Some((Target::Root, certain, specificity)) => Some(Placement {
            target: Target::Root,
            specificity,
            uncertain: !certain,
            scheme: None,
            scope: Scope::Root,
        }),
        None => None,
    }
}

fn scope_for(scheme: m::ColorScheme) -> Scope {
    match scheme {
        m::ColorScheme::Dark => Scope::Dark,
        m::ColorScheme::Light => Scope::Light,
    }
}

fn theme_scheme(selector: &str) -> Option<m::ColorScheme> {
    for (name, scheme) in [
        ("dark", m::ColorScheme::Dark),
        ("light", m::ColorScheme::Light),
    ] {
        let variants = [
            format!(".{name}"),
            format!(":root.{name}"),
            format!("html.{name}"),
            format!(":host.{name}"),
            format!("body.{name}"),
            format!("[data-theme={name}]"),
            format!(":root[data-theme={name}]"),
            format!("html[data-theme={name}]"),
            format!("[data-theme=\"{name}\"]"),
            format!("[data-theme='{name}']"),
            format!(":root[data-theme=\"{name}\"]"),
            format!(":root[data-theme='{name}']"),
            format!("html[data-theme=\"{name}\"]"),
            format!("html[data-theme='{name}']"),
        ];
        if variants.iter().any(|variant| variant == selector) {
            return Some(scheme);
        }
    }
    None
}

/// `(target, certain, specificity)`. Unknown extra conditions stay in the cascade as challenges.
fn document_selector(selector: &str) -> Option<(Target, bool, u32)> {
    let selector = selector.trim();
    let certain = |target, specificity| Some((target, true, specificity));
    match selector {
        "body" => return certain(Target::Body, 1),
        "html" => return certain(Target::Root, 1),
        ":root" | ":host" => return certain(Target::Root, 1024),
        "html body" | "html > body" => return certain(Target::Body, 2),
        ":root body" | ":root > body" | ":host body" | ":host > body" => {
            return certain(Target::Body, 1025);
        }
        _ => {}
    }
    let subject = selector.split_whitespace().last().unwrap_or(selector);
    let target = if subject.starts_with("body") {
        Target::Body
    } else if subject.starts_with("html")
        || subject.starts_with(":root")
        || subject.starts_with(":host")
    {
        Target::Root
    } else {
        return None;
    };
    Some((target, false, 2048))
}

fn split_selector_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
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
