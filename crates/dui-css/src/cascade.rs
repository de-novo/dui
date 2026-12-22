//! Additive built-CSS cascade data emission. This module only records evidence; it never
//! decides the per-instance cascade.
use crate::declaration::declaration;
use crate::legacy::LegacyValue;
use crate::source::{Stylesheet, children};
use crate::syntax::{
    DottedLayer, LayerTree, is_css_ident_with_escapes, is_layer_name, parse_dotted_layer_at,
    strip_css_comments, unescape_css, unrecoverable_errors,
};
use dui_core::source_model as m;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

mod keyframes;
use keyframes::{trim_intermediate_frame, unread_keyframes};

pub struct CascadeTable {
    pub model: m::BuiltCssCascade,
    /// Declaration file and byte range -> every logical rule participant containing that declaration.
    pub ids: BTreeMap<(String, u32, u32), Vec<String>>,
    /// Declarations dropped at parse time because their value is proven invalid
    /// (CSS Values 4: invalid at parse time, the entire declaration is dropped).
    /// The drop is correct, but it is never silent: each entry is a
    /// diagnostic the extracting adapter copies into the model so the expansion output
    /// records it. Not part of the versioned schema data because these declarations never
    /// participate in the cascade.
    pub drops: Vec<m::Diagnostic>,
}

#[derive(Clone, Default)]
struct Context {
    layer: Option<String>,
    parent_selector: Option<String>,
    when: Vec<m::BuiltCssMediaCondition>,
    containers: Vec<m::BuiltCssContainerCondition>,
    limits: BTreeSet<String>,
}

struct WalkState<'a> {
    layers: LayerTree,
    serial: usize,
    order: u32,
    error_ranges: Vec<(usize, usize)>,
    /// Default namespace from a leading `@namespace <uri>;` statement (CSS Namespaces 3 §2).
    default_namespace: Option<String>,
    /// Top-level byte offsets at which concatenated sheets start. Namespace declarations are
    /// scoped to one sheet, so this state resets at each boundary (CSS Namespaces 3 §3.2).
    sheet_starts: Vec<usize>,
    active_sheet: Option<usize>,
    /// Whether the active sheet has already seen a non-ignored at-rule or style rule.
    namespace_closed: bool,
    out: &'a mut CascadeTable,
}

impl WalkState<'_> {
    fn begin_sheet_for_byte(&mut self, byte: usize) {
        if self.sheet_starts.is_empty() {
            return;
        }
        let index = self
            .sheet_starts
            .partition_point(|start| *start <= byte)
            .checked_sub(1);
        let Some(index) = index else {
            return;
        };
        if self.active_sheet == Some(index) {
            return;
        }
        self.active_sheet = Some(index);
        self.default_namespace = None;
        self.namespace_closed = false;
    }
}

impl WalkState<'_> {
    fn has_unrecoverable_error(&self, start: usize, end: usize) -> bool {
        self.error_ranges
            .iter()
            .any(|(err_start, err_end)| *err_start >= start && *err_end <= end)
    }

    fn into_progress(self) -> (LayerTree, usize, u32) {
        (self.layers, self.serial, self.order)
    }
}

/// One independently parsed stylesheet in document order. Order metadata is cascade evidence
/// supplied by the caller; parsing itself never crosses into another sheet.
pub struct IndependentStylesheet<'a, S: Stylesheet + ?Sized> {
    pub file: &'a S,
    pub order_tied: bool,
    pub order_group: u32,
}

pub fn parse_file<S: Stylesheet + ?Sized>(file: &S) -> CascadeTable {
    parse_file_impl(file, Vec::new())
}

/// Parse concatenated sheets without letting one sheet's `@namespace` scope into the next.
/// `sheet_starts` is the ordered byte offset of every sheet in the concatenated text.
pub fn parse_concatenated_file<S: Stylesheet + ?Sized>(
    file: &S,
    sheet_starts: &[u32],
) -> CascadeTable {
    let mut starts: Vec<usize> = sheet_starts.iter().map(|start| *start as usize).collect();
    starts.sort_unstable();
    starts.dedup();
    parse_file_impl(file, starts)
}

fn empty_cascade_table() -> CascadeTable {
    CascadeTable {
        model: m::BuiltCssCascade {
            version: 1,
            support_baseline: Some(m::BuiltCssSupportBaseline {
                engine: m::BuiltCssSupportEngine::Chromium,
                data_version: crate::supports::SUPPORT_DATA_VERSION.into(),
            }),
            layers: vec![],
            rules: vec![],
            registered_properties: vec![],
            keyframes: vec![],
            candidate_sets: vec![],
            match_limits: vec![],
            unknown_sheets: vec![],
        },
        ids: BTreeMap::new(),
        drops: Vec::new(),
    }
}

fn finish_cascade_table(
    mut out: CascadeTable,
    layers: LayerTree,
    tied_rule_ranges: &[(usize, usize, bool, u32)],
    tied_keyframes_ranges: &[(usize, usize, bool, u32)],
) -> CascadeTable {
    let tied_minimums = |ranges: &[(usize, usize, bool, u32)], order_at: &dyn Fn(usize) -> u32| {
        let mut minimums = BTreeMap::new();
        for (start, end, tied, group) in ranges {
            if !tied {
                continue;
            }
            for index in *start..*end {
                let order = order_at(index);
                minimums
                    .entry(*group)
                    .and_modify(|current: &mut u32| *current = (*current).min(order))
                    .or_insert(order);
            }
        }
        minimums
    };
    let rule_minimums = tied_minimums(tied_rule_ranges, &|index| {
        out.model.rules[index].source_order
    });
    for (start, end, tied, group) in tied_rule_ranges {
        if !tied {
            continue;
        }
        if let Some(order) = rule_minimums.get(group) {
            for rule in &mut out.model.rules[*start..*end] {
                rule.source_order = *order;
            }
        }
    }
    let keyframes_minimums = tied_minimums(tied_keyframes_ranges, &|index| {
        out.model.keyframes[index].source_order
    });
    for (start, end, tied, group) in tied_keyframes_ranges {
        if !tied {
            continue;
        }
        if let Some(order) = keyframes_minimums.get(group) {
            for keyframe in &mut out.model.keyframes[*start..*end] {
                keyframe.source_order = *order;
            }
        }
    }
    let layer_names = layers.ordered_names();
    out.model.layers = layer_names
        .iter()
        .enumerate()
        .map(|(order, name)| m::BuiltCssLayer {
            name: name.clone(),
            order: order as u32,
        })
        .collect();
    let mut all = BTreeSet::new();
    for rule in &out.model.rules {
        all.extend(rule.match_limits.iter().cloned());
    }
    out.model.match_limits = all.into_iter().collect();
    out
}

fn parse_file_impl<S: Stylesheet + ?Sized>(file: &S, sheet_starts: Vec<usize>) -> CascadeTable {
    let mut out = empty_cascade_table();
    let root = file.tree().root_node();
    let error_ranges = unrecoverable_errors(file.src(), root)
        .into_iter()
        .map(|node| (node.start_byte(), node.end_byte()))
        .collect();
    let mut state = WalkState {
        layers: LayerTree::default(),
        serial: 0,
        order: 0,
        error_ranges,
        default_namespace: None,
        sheet_starts,
        active_sheet: None,
        namespace_closed: false,
        out: &mut out,
    };
    walk(file, root, &Context::default(), &mut state);
    let progress = state.into_progress();
    finish_cascade_table(out, progress.0, &[], &[])
}

/// Parse independent sheets as one document-ordered cascade without letting a parse error,
/// unclosed block or unterminated comment consume text from the next sheet. Layer state and
/// source order are document-wide; namespace state stays per sheet because each file has its
/// own tree.
pub fn parse_independent_files<S: Stylesheet + ?Sized>(
    inputs: &[IndependentStylesheet<'_, S>],
) -> CascadeTable {
    let mut out = empty_cascade_table();
    let mut layers = LayerTree::default();
    let mut serial = 0usize;
    let mut order = 0u32;
    let mut rule_ranges = Vec::new();
    let mut keyframes_ranges = Vec::new();
    for input in inputs {
        let file = input.file;
        let rules_start = out.model.rules.len();
        let keyframes_start = out.model.keyframes.len();
        let root = file.tree().root_node();
        let error_ranges = unrecoverable_errors(file.src(), root)
            .into_iter()
            .map(|node| (node.start_byte(), node.end_byte()))
            .collect();
        let mut state = WalkState {
            layers,
            serial,
            order,
            error_ranges,
            default_namespace: None,
            sheet_starts: Vec::new(),
            active_sheet: None,
            namespace_closed: false,
            out: &mut out,
        };
        walk(file, root, &Context::default(), &mut state);
        let progress = state.into_progress();
        layers = progress.0;
        serial = progress.1;
        order = progress.2;
        rule_ranges.push((
            rules_start,
            out.model.rules.len(),
            input.order_tied,
            input.order_group,
        ));
        keyframes_ranges.push((
            keyframes_start,
            out.model.keyframes.len(),
            input.order_tied,
            input.order_group,
        ));
    }
    finish_cascade_table(out, layers, &rule_ranges, &keyframes_ranges)
}

fn walk_children<S: Stylesheet + ?Sized>(
    file: &S,
    kids: &[Ast<'_>],
    context: &Context,
    state: &mut WalkState<'_>,
    stylesheet_root: bool,
) {
    let mut i = 0usize;
    while i < kids.len() {
        if stylesheet_root {
            state.begin_sheet_for_byte(kids[i].start_byte());
        }
        if let Some(dotted) = parse_dotted_layer_at(file.src(), kids, i) {
            if stylesheet_root {
                state.namespace_closed = true;
            }
            match dotted {
                DottedLayer::Statement {
                    names,
                    next_index,
                    trailing_rule,
                    ..
                } => {
                    for name in names {
                        state.layers.register(context.layer.as_deref(), &name);
                    }
                    if let Some((rule_node, selector_start)) = trailing_rule {
                        rule_set_with_start(file, rule_node, selector_start, context, state);
                    }
                    i = next_index;
                }
                DottedLayer::Block {
                    name,
                    block,
                    next_index,
                    ..
                } => {
                    let (_, full) = state.layers.register(context.layer.as_deref(), &name);
                    let mut nested = context.clone();
                    nested.layer = Some(full);
                    walk(file, block, &nested, state);
                    i = next_index;
                }
            }
            continue;
        }
        if stylesheet_root && !namespace_position_is_preserved(file, kids[i]) {
            state.namespace_closed = true;
        }
        walk(file, kids[i], context, state);
        i += 1;
    }
}

/// Whether a top-level node may precede `@namespace` without making it misplaced.
/// CSS Namespaces 3 §3.1 allows only `@charset` and `@import` before it; comments are
/// ignored by CSS syntax. Other at-rules and style rules close the namespace position.
fn namespace_position_is_preserved<S: Stylesheet + ?Sized>(file: &S, node: Ast<'_>) -> bool {
    if matches!(
        node.kind(),
        "charset_statement" | "import_statement" | "namespace_statement" | "comment"
    ) {
        return true;
    }
    if !matches!(node.kind(), "at_rule" | "postcss_statement") {
        return false;
    }
    let keyword = file
        .text(node)
        .trim_start()
        .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
        .next()
        .unwrap_or("");
    matches!(
        keyword.to_ascii_lowercase().as_str(),
        "@charset" | "@import" | "@namespace"
    )
}

fn walk<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    match node.kind() {
        "stylesheet" => {
            let kids = children(node);
            walk_children(file, &kids, context, state, true);
        }
        "block" => {
            let kids = children(node);
            if let Some(parent_selector) = &context.parent_selector {
                emit_block_declarations(
                    file,
                    parent_selector,
                    node,
                    node.start_byte(),
                    context,
                    state,
                );
            }
            walk_children(file, &kids, context, state, false);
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
            let mut nested = context.clone();
            nested.when.push(media_condition(query));
            if let Some(block) = children(node)
                .into_iter()
                .find(|child| child.kind() == "block")
            {
                walk(file, block, &nested, state);
            }
        }
        "supports_statement" => {
            let parts = children(node);
            let state_fact = parts
                .iter()
                .find(|child| child.kind() != "block")
                .map(|query| crate::supports::evaluate_supports(file.text(*query)))
                .unwrap_or(crate::supports::SupportFact::Unknown);
            // A proven-false query contributes no rules. A proven-true query imposes no
            // extra uncertainty. Unknown support facts remain explicit blockers.
            if state_fact == crate::supports::SupportFact::No {
                return;
            }
            let mut nested = context.clone();
            if state_fact == crate::supports::SupportFact::Unknown {
                nested.limits.insert("@supports".into());
            }
            for child in parts {
                if child.kind() == "block" {
                    walk(file, child, &nested, state);
                }
            }
        }
        "scope_statement" | "container_statement" => {
            let mut nested = context.clone();
            if node.kind() == "container_statement" {
                let text = file.text(node);
                let prelude = text
                    .trim_start()
                    .trim_start_matches("@container")
                    .split('{')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                if prelude.is_empty() {
                    // A container query without a condition queries size unconditionally;
                    // that grammar is invalid, so keep the explicit uncertainty.
                    nested.limits.insert("@container".into());
                } else {
                    nested.containers.push(container_condition(prelude));
                }
            } else {
                nested.limits.insert("@scope".into());
            }
            let kids = children(node);
            walk_children(file, &kids, &nested, state, false);
        }
        "rule_set" => rule_set(file, node, context, state),
        "at_rule" | "postcss_statement" => {
            let text = file.text(node);
            let keyword = text
                .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
                .next()
                .unwrap_or("");
            if keyword.eq_ignore_ascii_case("@property") {
                if let Some(registration) = property_registration(file, node) {
                    state.out.model.registered_properties.push(registration);
                }
            } else if keyword.eq_ignore_ascii_case("@layer") {
                let parts = children(node);
                let block = parts.iter().copied().find(|child| child.kind() == "block");
                let before_body = block
                    .map(|b| &file.src()[node.start_byte()..b.start_byte()])
                    .unwrap_or(text);
                let stripped = strip_css_comments(before_body);
                let header = stripped
                    .trim_start()
                    .get(keyword.len()..)
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                let mut nested = context.clone();
                if let Some(block) = block {
                    if header.is_empty() {
                        let (_, full) = state.layers.register_anonymous(context.layer.as_deref());
                        nested.layer = Some(full);
                    } else if is_layer_name(header) {
                        let (_, full) = state.layers.register(context.layer.as_deref(), header);
                        nested.layer = Some(full);
                    } else {
                        nested.limits.insert("@layer".into());
                    }
                    walk(file, block, &nested, state);
                } else {
                    for name in header.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                        if is_layer_name(name) {
                            state.layers.register(context.layer.as_deref(), name);
                        }
                    }
                }
            } else if keyword.eq_ignore_ascii_case("@namespace") {
                namespace_statement(text, context, state);
            } else if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "@keyframes" | "@-webkit-keyframes"
            ) {
                // At-keywords are ASCII case-insensitive (CSS Syntax 3 §5.4.2), but the
                // grammar reads only the lower-case spelling. The rule still defines the
                // name, so record it with unknown contents instead of dropping it.
                unread_keyframes(file, node, keyword, state);
            } else if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "@font-face" | "@property" | "@charset" | "@import"
            ) {
                // Resource or registration blocks do not participate in element style rules.
            } else if keyword.eq_ignore_ascii_case("@container") {
                // tree-sitter-css has no dedicated container node, so the rule arrives here.
                let mut nested = context.clone();
                let stripped = strip_css_comments(text);
                let prelude = stripped
                    .trim_start()
                    .get(keyword.len()..)
                    .unwrap_or("")
                    .split('{')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                if prelude.is_empty() {
                    // The condition is mandatory, so an empty one is invalid syntax whose
                    // matching stays explicitly unproven rather than silently applying.
                    nested.limits.insert("@container".into());
                } else {
                    nested.containers.push(container_condition(prelude));
                }
                let kids = children(node);
                walk_children(file, &kids, &nested, state, false);
            } else {
                let mut nested = context.clone();
                if !keyword.is_empty() {
                    nested.limits.insert(keyword.into());
                }
                let kids = children(node);
                walk_children(file, &kids, &nested, state, false);
            }
        }
        "keyframes_statement" => keyframes_statement(file, node, context, state),
        "namespace_statement" => namespace_statement(file.text(node), context, state),
        "import_statement" | "charset_statement" | "declaration" | "comment" => {}
        _ => {
            let mut nested = context.clone();
            nested.limits.insert(format!("css-syntax:{}", node.kind()));
            if node.is_error() {
                let raw = file.text(node);
                let selector_text = raw.split('{').next().unwrap_or(raw).trim();
                let selector_text = if selector_text.is_empty() {
                    raw.trim()
                } else {
                    selector_text
                };
                if !selector_text.is_empty() {
                    emit_block_declarations(
                        file,
                        selector_text,
                        node,
                        node.start_byte(),
                        &nested,
                        state,
                    );
                }
            }
            let kids = children(node);
            walk_children(file, &kids, &nested, state, false);
        }
    }
}

type CollectedDeclaration = ((u32, u32), m::BuiltCssDeclaration);

/// CSS Overflow 3 §3.1. Reject a malformed literal as a whole before either
/// axis competes. Unknown syntax and substitutions remain cascade evidence.
fn invalid_literal_overflow(property: &str, raw: &str) -> bool {
    let max_axes = match property {
        "overflow" => 2,
        "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block" => 1,
        _ => return false,
    };
    let Some(words) = crate::syntax::declaration_keywords(raw) else {
        return false;
    };
    let mut invalid = words.len() > max_axes;
    for word in &words {
        match word.as_str() {
            "visible" | "hidden" | "clip" | "scroll" | "auto" | "overlay" => {}
            "none" => invalid = true,
            keyword if css_wide_keyword(keyword).is_some() => invalid |= words.len() != 1,
            _ => return false,
        }
    }
    invalid
}

/// Diagnostic code for a declaration dropped at parse time because its value is proven
/// invalid (CSS Values 4: invalid at parse time, the entire declaration is dropped).
pub const INVALID_CSS_DECLARATION_CODE: &str = "invalid-css-declaration";

/// The parse-time drop is correct per CSS Values 4, but it is never silent: the
/// diagnostic records exactly which declaration was dropped and why, so extraction can
/// carry the evidence into the expansion output. The position travels inside the
/// message rather than the structured location because the sheet — a built artifact
/// or a virtual combined document sheet — is generally not a file of the model, and
/// the schema requires every diagnostic location to name one.
pub fn invalid_css_declaration_diagnostic(
    css_property: &str,
    value: &str,
    location: m::Location,
) -> m::Diagnostic {
    m::Diagnostic {
        code: INVALID_CSS_DECLARATION_CODE.into(),
        message: format!(
            "{}:{}:{}: {css_property}: {value} is invalid at parse time; the declaration is dropped",
            location.file, location.line, location.column
        ),
        location: None,
    }
}

fn parse_drop_diagnostic<S: Stylesheet + ?Sized>(
    file: &S,
    declaration: Ast<'_>,
    css_property: &str,
    value: &str,
) -> m::Diagnostic {
    invalid_css_declaration_diagnostic(css_property, value, file.loc(declaration))
}

fn collect_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    block: Ast<'_>,
    state: &mut WalkState<'_>,
) -> (Vec<CollectedDeclaration>, bool) {
    let mut declarations = Vec::new();
    let mut had_parse_error = false;
    let mut cursor = block.walk();
    for raw_child in block.children(&mut cursor) {
        if (raw_child.is_error() || raw_child.is_missing())
            && state.has_unrecoverable_error(raw_child.start_byte(), raw_child.end_byte())
        {
            had_parse_error = true;
        }
    }
    for child in children(block) {
        if child.kind() != "declaration" {
            continue;
        }
        let decl_error = state.has_unrecoverable_error(child.start_byte(), child.end_byte());
        if decl_error {
            had_parse_error = true;
        }
        let text = file.text(child);
        let Some((name, raw)) = text.split_once(':') else {
            continue;
        };
        let important = children(child)
            .iter()
            .any(|part| part.kind() == "important")
            || raw.to_ascii_lowercase().contains("!important");
        let value = raw.trim_end_matches(';').trim();
        let value = value
            .strip_suffix("!important")
            .map(str::trim_end)
            .unwrap_or(value);
        let raw_name = name.trim();
        let Some(parsed_name) = crate::supports::declaration_property_name(raw_name) else {
            continue;
        };
        let (name, legacy) = crate::legacy::standard_declaration(&parsed_name, value);
        let name = name.to_owned();
        let (value, unsupported) = match &legacy {
            LegacyValue::Standard(value) => (value.as_ref(), None),
            LegacyValue::Unsupported(reason) => (value, Some(*reason)),
            LegacyValue::Invalid if decl_error || value.is_empty() => (value, None),
            LegacyValue::Invalid => {
                state
                    .out
                    .drops
                    .push(parse_drop_diagnostic(file, child, &name, value));
                continue;
            }
        };
        if !decl_error && invalid_literal_overflow(&name, raw.trim_end_matches(';')) {
            state
                .out
                .drops
                .push(parse_drop_diagnostic(file, child, &name, value));
            continue;
        }
        // CSS Values 4: a declaration whose value does not match the property
        // grammar is invalid at parse time and dropped with the stylesheet parse; it never
        // participates in the cascade. Only a definite grammar mismatch drops here —
        // unresolved grammar data or matcher limits keep the declaration as-is.
        if !decl_error
            && !name.starts_with("--")
            && !value.is_empty()
            && unsupported.is_none()
            && crate::grammar::invalid_at_parse_time(&name, value)
        {
            state
                .out
                .drops
                .push(parse_drop_diagnostic(file, child, &name, value));
            continue;
        }
        let from = m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.into(),
            location: file.loc(child),
        };
        let expanded = if decl_error || (!name.starts_with("--") && value.is_empty()) {
            let fallback_text = if value.is_empty() { text } else { value };
            let targets: Vec<String> = shorthand_targets(&name)
                .map(|props| props.iter().map(|p| (*p).to_owned()).collect())
                .unwrap_or_else(|| vec![name.clone()]);
            m::BuiltCssDeclaration {
                css_property: name,
                important,
                longhands: targets
                    .into_iter()
                    .map(|css_property| m::BuiltCssLonghand {
                        css_property,
                        value: raw_unresolved(fallback_text, "Unparseable CSS declaration"),
                    })
                    .collect(),
                omitted_longhand_resets: Vec::new(),
                from: from.clone(),
            }
        } else {
            let value = if name.starts_with("--") && value.is_empty() {
                "/**/"
            } else {
                value
            };
            match unsupported {
                Some(reason) => {
                    unresolved_declaration(&name, value, reason, important, from.clone())
                }
                None => expand_declaration(&name, value, important, from.clone()),
            }
        };
        declarations.push(((from.location.start, from.location.end), expanded));
    }
    (declarations, had_parse_error)
}

fn apply_default_namespace(ast: &mut m::CssSelectorAst, namespace: &str) {
    for compound in &mut ast.compounds {
        compound.namespace = Some(namespace.to_owned());
        for pseudo in &mut compound.pseudo_classes {
            for selector in &mut pseudo.selectors {
                apply_default_namespace(selector, namespace);
            }
        }
    }
}

fn emit_block_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    selector_group: &str,
    block: Ast<'_>,
    header_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let (declarations, block_error) = collect_declarations(file, block, state);
    if declarations.is_empty() {
        return;
    }
    state.order += 1;
    let source_order = state.order;
    let header_error = block.start_byte() > header_start
        && state.has_unrecoverable_error(header_start, block.start_byte());
    for selector_text in split_selector_list(selector_group) {
        let (mut ast, specificity, selector_limits) = parse_selector(selector_text);
        if header_error {
            ast.parse_error = true;
        }
        if let Some(namespace) = &state.default_namespace {
            apply_default_namespace(&mut ast, namespace);
        }
        for important in [false, true] {
            let selected: Vec<_> = declarations
                .iter()
                .filter(|(_, declaration)| declaration.important == important)
                .collect();
            if selected.is_empty() {
                continue;
            }
            state.serial += 1;
            let id = format!("r{:06}", state.serial);
            for ((start, end), _) in &selected {
                state
                    .out
                    .ids
                    .entry((file.path().to_owned(), *start, *end))
                    .or_default()
                    .push(id.clone());
            }
            let mut limits = context.limits.clone();
            limits.extend(selector_limits.iter().cloned());
            if header_error || block_error {
                limits.insert("css-parse-error".into());
            }
            if !ast.parse_error {
                if ast.combinators.contains(&m::CssCombinator::AdjacentSibling) {
                    limits.insert("adjacent-sibling-combinator".into());
                }
                if ast.combinators.contains(&m::CssCombinator::GeneralSibling) {
                    limits.insert("general-sibling-combinator".into());
                }
            }
            state.out.model.rules.push(m::BuiltCssRule {
                id,
                selector: selector_text.into(),
                selector_ast: ast.clone(),
                specificity,
                layer: context.layer.clone(),
                source_order,
                important,
                when: context.when.clone(),
                containers: context.containers.clone(),
                match_limits: limits.into_iter().collect(),
                declarations: selected
                    .into_iter()
                    .map(|(_, declaration)| declaration.clone())
                    .collect(),
            });
        }
    }
}

/// Records a default namespace declaration. CSS Namespaces 3 §2: `@namespace` rules must
/// follow any `@charset`/`@import` rules and precede all other non-ignored rules; one placed
/// after a style rule is invalid. A prefixed declaration only binds a prefix and sets no default.
fn namespace_statement(text: &str, context: &Context, state: &mut WalkState<'_>) {
    let top_level = context.layer.is_none()
        && context.parent_selector.is_none()
        && context.when.is_empty()
        && context.limits.is_empty();
    if !top_level || state.namespace_closed {
        return;
    }
    let body = strip_css_comments(text);
    let body = body
        .trim()
        .get("@namespace".len()..)
        .unwrap_or("")
        .trim()
        .trim_end_matches(';')
        .trim();
    let uri = if let Some(rest) = body
        .get(..4)
        .filter(|head| head.eq_ignore_ascii_case("url("))
        .and_then(|_| body.get(4..))
    {
        rest.strip_suffix(')').map(|inner| unquote(inner.trim()))
    } else if body.starts_with('"') || body.starts_with('\'') {
        Some(unquote(body))
    } else {
        None
    };
    if let Some(uri) = uri {
        state.default_namespace = Some(uri);
    }
}

fn unquote(raw: &str) -> String {
    let raw = raw.trim();
    match (raw.chars().next(), raw.chars().last()) {
        (Some(open @ ('"' | '\'')), Some(close)) if open == close && raw.len() >= 2 => {
            css_unescape(&raw[1..raw.len() - 1])
        }
        _ => css_unescape(raw),
    }
}

fn rule_set<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    rule_set_with_start(file, node, node.start_byte(), context, state);
}

fn keyframes_name_text(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() >= 2
        && matches!(raw.chars().next(), Some('"' | '\''))
        && raw.ends_with(raw.chars().next().expect("nonempty keyframes name"))
    {
        css_unescape(&raw[1..raw.len() - 1])
    } else {
        css_unescape(raw)
    }
}

fn shorthand_without_local_longhand_expansion(name: &str) -> bool {
    if shorthand_targets(name).is_some() {
        return false;
    }
    matches!(
        name,
        "all"
            | "animation"
            | "animation-range"
            | "background-position"
            | "background-repeat"
            | "border-block"
            | "border-block-color"
            | "border-block-style"
            | "border-block-width"
            | "border-block-end"
            | "border-block-start"
            | "border-image"
            | "border-inline"
            | "border-inline-color"
            | "border-inline-style"
            | "border-inline-width"
            | "border-inline-end"
            | "border-inline-start"
            | "column-rule"
            | "contain-intrinsic-size"
            | "container"
            | "font-synthesis"
            | "list-style"
            | "mask"
            | "mask-border"
            | "offset"
            | "overscroll-behavior"
            | "position-try"
            | "scroll-margin"
            | "scroll-margin-block"
            | "scroll-margin-inline"
            | "scroll-padding"
            | "scroll-padding-block"
            | "scroll-padding-inline"
            | "scroll-timeline"
            | "text-box"
            | "text-emphasis"
            | "text-spacing"
            | "text-wrap"
            | "transition"
            | "view-timeline"
            | "white-space"
    )
}

/// Shorthand and legacy-alias targets expansion cannot enumerate for a
/// pending-substitution value. Each unprefixed entry is either a legacy alias expansion
/// does not rewrite to the standard property name, or a shorthand current CSS
/// specifications define without a matching local longhand expansion: `animation-delay`
/// (CSS Animations 2), `box-shadow` (CSS Borders 4), the multi-column rule and inset
/// family (CSS Multi-column 2), the corner shape family (CSS Borders 4),
/// `interest-delay`, `marker` (SVG 2), `overflow-clip-margin` (CSS Overflow 4), `size`
/// (CSS Sizing 4), `text-align` (CSS Text 4), the timeline trigger family (CSS
/// Animations 2) and `vertical-align` (CSS Inline 3). Expansion emits only the written
/// name for all of them, which is not the proven write-target set.
fn pending_substitution_unexpanded_targets(name: &str) -> bool {
    if name.starts_with('-') {
        // Prefixed legacy shorthands and aliases have no local expansion. The only
        // prefixed names with a proven target list are in `shorthand_targets`, which
        // the caller checks before this predicate.
        return true;
    }
    matches!(
        name,
        // Legacy aliases expansion does not rewrite to the standard property.
        "grid-column-gap"
            | "grid-row-gap"
            | "page-break-after"
            | "page-break-before"
            // Shorthands in current CSS specifications without a local longhand list.
            | "animation-delay"
            | "box-shadow"
            | "column-rule-inset"
            | "column-rule-inset-cap"
            | "column-rule-inset-end"
            | "column-rule-inset-junction"
            | "column-rule-inset-start"
            | "corner-block-end-shape"
            | "corner-block-start-shape"
            | "corner-bottom-shape"
            | "corner-inline-end-shape"
            | "corner-inline-start-shape"
            | "corner-left-shape"
            | "corner-right-shape"
            | "corner-shape"
            | "corner-top-shape"
            | "interest-delay"
            | "overflow-clip-margin"
            | "row-rule"
            | "row-rule-inset"
            | "row-rule-inset-cap"
            | "row-rule-inset-end"
            | "row-rule-inset-junction"
            | "row-rule-inset-start"
            | "rule"
            | "rule-break"
            | "rule-color"
            | "rule-inset"
            | "rule-inset-cap"
            | "rule-inset-end"
            | "rule-inset-junction"
            | "rule-inset-start"
            | "rule-style"
            | "rule-visibility-items"
            | "rule-width"
            | "size"
            | "text-align"
            | "timeline-trigger"
            | "timeline-trigger-activation-range"
            | "timeline-trigger-active-range"
            | "vertical-align"
    )
}

/// `var()` in a declaration value keeps the value pending until computed-value time,
/// but it never changes which properties the declaration writes: a longhand still
/// writes itself, and a shorthand fills each of its longhands with a
/// pending-substitution value (CSS Variables 1 §3.2). Returns true only when expansion
/// enumerates that full write-target set:
///
/// - a shorthand in `shorthand_targets` must emit every one of its local longhands;
/// - a shorthand without a local longhand list, or a legacy alias expansion does not
///   rewrite, has no proven target set, so the keyframes keep `propertiesUnknown`
///   rather than guess;
/// - a plain longhand expands to exactly its own name.
fn keyframe_pending_substitution_targets_known(declaration: &m::BuiltCssDeclaration) -> bool {
    let name = declaration.css_property.as_str();
    let emitted: BTreeSet<&str> = declaration
        .longhands
        .iter()
        .chain(declaration.omitted_longhand_resets.iter())
        .map(|longhand| longhand.css_property.as_str())
        .collect();
    if let Some(targets) = shorthand_targets(name) {
        return targets.iter().all(|target| emitted.contains(target));
    }
    if shorthand_without_local_longhand_expansion(name)
        || pending_substitution_unexpanded_targets(name)
    {
        return false;
    }
    emitted.len() == 1 && emitted.contains(name)
}

fn keyframes_statement<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let parts = children(node);
    let Some(name_node) = parts.iter().find(|part| part.kind() == "keyframes_name") else {
        return;
    };
    // Chrome reads `@keyframes` and `@-webkit-keyframes`, which ranks below it, and drops
    // every other vendor spelling (CSS Animations 1 §3 defines only the first).
    let keyword = file
        .text(node)
        .split(|c: char| c.is_whitespace() || c == '{')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let webkit_prefixed = match keyword.as_str() {
        "@keyframes" => false,
        "@-webkit-keyframes" => true,
        _ => return,
    };
    let valid_keyframe_offset = |part: Ast<'_>| match part.kind() {
        "from" | "to" => !part.is_missing(),
        "integer_value" | "percentage" => file
            .text(part)
            .strip_suffix('%')
            .and_then(|number| number.parse::<f64>().ok())
            .is_some_and(|value| (0.0..=100.0).contains(&value)),
        _ => false,
    };
    let mut properties = BTreeSet::new();
    let mut properties_unknown = state.has_unrecoverable_error(node.start_byte(), node.end_byte());
    let mut complete = context.when.is_empty()
        && context.containers.is_empty()
        && context.limits.is_empty()
        && context.parent_selector.is_none()
        && context.layer.is_none()
        && !node.has_error()
        && file.text(node).starts_with("@keyframes ");
    let mut endpoint = None;
    let mut start = None;
    let mut start_complete = true;
    let mut seen_start = false;
    let mut seen_end = false;
    // Keyframe blocks are kept only when every block is proven; `complete` above is the
    // narrower transform-endpoint proof.
    let mut frames = Vec::new();
    let mut frames_proven = context.when.is_empty()
        && context.containers.is_empty()
        && context.limits.is_empty()
        && context.parent_selector.is_none()
        && context.layer.is_none()
        && !node.has_error();
    if let Some(list) = parts
        .iter()
        .find(|part| part.kind() == "keyframe_block_list")
    {
        let mut cursor = list.walk();
        for frame in list.children(&mut cursor) {
            if frame.kind() != "keyframe_block" {
                continue;
            }
            // Narrow grammar: reject selector lists, duplicate endpoints and
            // alternate spellings rather than guessing their cascade order.
            let selector = file.text(frame).split_once('{').map(|(s, _)| s.trim());
            let end = matches!(selector, Some("to" | "100%"));
            complete &= matches!(selector, Some("from" | "0%")) || (end && !seen_end);
            if !end {
                start_complete &= !seen_start;
                seen_start = true;
            }
            seen_end |= end;
            let mut frame_record = m::BuiltCssKeyframe {
                offsets: Vec::new(),
                declarations: Vec::new(),
            };
            frames_proven &= !frame.has_error();
            let mut frame_cursor = frame.walk();
            for part in frame.children(&mut frame_cursor) {
                if valid_keyframe_offset(part) {
                    frame_record.offsets.push(match part.kind() {
                        "from" => 0.0,
                        "to" => 1.0,
                        _ => file
                            .text(part)
                            .strip_suffix('%')
                            .and_then(|number| number.parse::<f64>().ok())
                            .map_or(f64::NAN, |percent| percent / 100.0),
                    });
                } else if matches!(part.kind(), "from" | "to" | "integer_value" | "percentage") {
                    frames_proven = false;
                }
                match part.kind() {
                    "block" => {
                        let (declarations, block_error) = collect_declarations(file, part, state);
                        properties_unknown |= block_error;
                        frames_proven &= !block_error;
                        for (_, declaration) in declarations {
                            frame_record.declarations.push(declaration.clone());
                            if !end && declaration.css_property == "transform" {
                                start_complete &= start.is_none() && !declaration.important;
                                if let [lh] = declaration.longhands.as_slice()
                                    && let m::StyleValue::Transforms { operations } = &lh.value
                                    && let [m::TransformOperation::Translate(op)] =
                                        operations.as_slice()
                                    // Depth needs the perspective of an ancestor to project.
                                    && op.translate.z.is_none()
                                    && [&op.translate.x, &op.translate.y].iter().all(|axis| {
                                        matches!(axis.unit, m::LengthUnit::Px | m::LengthUnit::Rem)
                                            && axis.value.is_finite()
                                    })
                                {
                                    start = Some(op.translate.clone());
                                } else {
                                    start_complete = false;
                                }
                            }
                            if end && declaration.css_property == "transform" {
                                complete &= endpoint.is_none() && !declaration.important;
                                if let [lh] = declaration.longhands.as_slice()
                                    && let m::StyleValue::Transforms { operations } = &lh.value
                                    && let [m::TransformOperation::Translate(op)] =
                                        operations.as_slice()
                                    && op.translate.z.is_none()
                                    && [&op.translate.x, &op.translate.y].iter().all(|axis| {
                                        axis.unit == m::LengthUnit::Px && axis.value.is_finite()
                                    })
                                {
                                    endpoint = Some(op.translate.clone());
                                } else {
                                    complete = false;
                                }
                            }
                            // A custom declaration always writes its own name. Even a
                            // pending substitution in its value cannot change the target.
                            // Expansion guards the consumers at var() lookup time.
                            if !declaration.css_property.starts_with("--") {
                                // `var()` changes only the declaration's value, never the
                                // property set it writes (CSS Variables 1 §3.2, CSS
                                // Animations 1 §4). The set is unknown only when expansion
                                // cannot enumerate the pending-substitution targets.
                                let targets_unknown = if declaration
                                    .from
                                    .text
                                    .to_ascii_lowercase()
                                    .contains("var(")
                                {
                                    !keyframe_pending_substitution_targets_known(&declaration)
                                } else {
                                    shorthand_without_local_longhand_expansion(
                                        &declaration.css_property,
                                    )
                                };
                                if targets_unknown {
                                    properties_unknown = true;
                                }
                            }
                            for longhand in declaration
                                .longhands
                                .iter()
                                .chain(declaration.omitted_longhand_resets.iter())
                            {
                                properties.insert(longhand.css_property.clone());
                            }
                        }
                    }
                    // Keyframe selectors. `integer_value` also covers percentage selectors in
                    // the tree-sitter-css grammar.
                    "from" | "to" | "integer_value" | "percentage" => {}
                    // A separator groups offsets with the same declaration block.
                    // It does not establish endpoint order or animation timing.
                    "," if !frame.has_error()
                        && part.prev_sibling().is_some_and(valid_keyframe_offset)
                        && part.next_sibling().is_some_and(valid_keyframe_offset) => {}
                    _ => {
                        properties_unknown = true;
                    }
                }
            }
            frames_proven &= !frame_record.offsets.is_empty()
                && frame_record.offsets.iter().all(|offset| offset.is_finite());
            frames.push(frame_record);
        }
    } else {
        properties_unknown = true;
    }
    state.order += 1;
    state.out.model.keyframes.push(m::BuiltCssKeyframes {
        name: keyframes_name_text(file.text(*name_node)),
        source_order: state.order,
        unconditional_start_translation: start.filter(|_| {
            complete
                && start_complete
                && !properties_unknown
                && endpoint.is_some()
                && properties
                    .iter()
                    .all(|p| matches!(p.as_str(), "opacity" | "transform"))
        }),
        unconditional_end_translation: endpoint.filter(|_| {
            complete
                && !properties_unknown
                && properties
                    .iter()
                    .all(|p| matches!(p.as_str(), "opacity" | "transform"))
        }),
        properties: properties.into_iter().collect(),
        frames: if frames_proven && !properties_unknown {
            frames.into_iter().map(trim_intermediate_frame).collect()
        } else {
            Vec::new()
        },
        webkit_prefixed,
        properties_unknown,
        location: file.loc(node),
    });
}

fn rule_set_with_start<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    selector_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let kids = children(node);
    let Some(block) = kids.iter().copied().find(|child| child.kind() == "block") else {
        return;
    };
    if block.start_byte() <= selector_start {
        return;
    }
    let header = strip_css_comments(&file.src()[selector_start..block.start_byte()]);
    let selector_group = header.trim();
    if selector_group.is_empty() {
        return;
    }
    emit_block_declarations(file, selector_group, block, selector_start, context, state);
    // Nested style rules and nested at-rules are valid modern CSS (CSS Nesting 1) but outside
    // the v1 evaluator contract. Keep walking so their existence is represented with an explicit
    // limit instead of absence.
    let block_kids = children(block);
    let mut nested_context = context.clone();
    nested_context.limits.insert("css-nesting".into());
    nested_context.parent_selector = Some(selector_group.to_owned());
    let mut i = 0usize;
    while i < block_kids.len() {
        if let Some(dotted) = parse_dotted_layer_at(file.src(), &block_kids, i) {
            match dotted {
                DottedLayer::Statement {
                    names,
                    next_index,
                    trailing_rule,
                    ..
                } => {
                    for name in names {
                        state
                            .layers
                            .register(nested_context.layer.as_deref(), &name);
                    }
                    if let Some((rule_node, trailing_start)) = trailing_rule {
                        rule_set_with_start(
                            file,
                            rule_node,
                            trailing_start,
                            &nested_context,
                            state,
                        );
                    }
                    i = next_index;
                }
                DottedLayer::Block {
                    name,
                    block: inner_block,
                    next_index,
                    ..
                } => {
                    let (_, full) = state
                        .layers
                        .register(nested_context.layer.as_deref(), &name);
                    let mut layer_nested = nested_context.clone();
                    layer_nested.layer = Some(full);
                    walk(file, inner_block, &layer_nested, state);
                    i = next_index;
                }
            }
            continue;
        }
        let child = block_kids[i];
        if matches!(
            child.kind(),
            "rule_set"
                | "media_statement"
                | "supports_statement"
                | "scope_statement"
                | "container_statement"
                | "at_rule"
        ) {
            walk(file, child, &nested_context, state);
        }
        i += 1;
    }
}

pub fn split_declarations(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut escaped = false;
    let mut quote = None;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.into_iter().filter(|part| !part.is_empty()).collect()
}

fn string_contents(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let quote = raw.chars().next()?;
    (matches!(quote, '"' | '\'') && raw.ends_with(quote) && raw.len() >= 2)
        .then(|| css_unescape(&raw[1..raw.len() - 1]))
}

fn property_registration<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
) -> Option<m::BuiltCssRegisteredProperty> {
    let text = file.text(node);
    let body_start = text.find('{')?;
    let body_end = text.rfind('}')?;
    if body_end <= body_start {
        return None;
    }
    let name = text["@property".len()..body_start].trim();
    if !name.starts_with("--") {
        return None;
    }
    let mut syntax = None;
    let mut inherits = None;
    let mut initial_value = None;
    for declaration in split_declarations(&text[body_start + 1..body_end]) {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        match property.trim().to_ascii_lowercase().as_str() {
            "syntax" => syntax = string_contents(value),
            "inherits" => {
                inherits = match value.trim().to_ascii_lowercase().as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
            }
            "initial-value" => {
                let value = value.trim();
                if !value.is_empty() {
                    initial_value = Some(value.to_owned());
                }
            }
            _ => {}
        }
    }
    let syntax = syntax?;
    let inherits = inherits?;
    // Outside the universal syntax an omitted initial value invalidates the registration.
    // Consumers validate the initial token stream they rely on; unsupported syntax stays
    // explicit evidence and makes the environment unknown rather than unregistered.
    if syntax != "*" && initial_value.is_none() {
        return None;
    }
    Some(m::BuiltCssRegisteredProperty {
        name: name.to_owned(),
        syntax,
        inherits,
        initial_value,
        location: file.loc(node),
    })
}

/// Media facts for one `@media` prelude or `media` attribute value. Unsupported query
/// syntax stays listed in `unsupported`, so it can never be proven false.
pub fn media_condition(query: &str) -> m::BuiltCssMediaCondition {
    let compact = query.trim();
    let mut out = m::BuiltCssMediaCondition {
        query: compact.into(),
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        color_scheme: None,
        hover: None,
        pointer: None,
        prefers_reduced_motion: None,
        prefers_contrast: None,
        forced_colors: None,
        boolean_features: vec![],
        unsupported: vec![],
    };
    let lower = compact.to_ascii_lowercase();
    if lower.contains(',') || lower.contains(" or ") || lower.starts_with("not ") {
        out.unsupported.push(format!("media-logic:{compact}"));
        return out;
    }
    for feature in lower.split(" and ").map(str::trim) {
        let feature = feature.strip_prefix("screen").unwrap_or(feature).trim();
        if feature.is_empty() || feature == "only" {
            continue;
        }
        let inner = feature
            .strip_prefix('(')
            .and_then(|f| f.strip_suffix(')'))
            .unwrap_or(feature)
            .trim();
        if matches!(
            inner,
            "width"
                | "height"
                | "hover"
                | "pointer"
                | "prefers-reduced-motion"
                | "prefers-contrast"
                | "forced-colors"
                | "prefers-color-scheme"
        ) {
            out.boolean_features.push(inner.to_owned());
            continue;
        }
        if let Some((name, value)) = inner.split_once(':') {
            let name = name.trim();
            let value = value.trim();
            if matches!(
                name,
                "min-width" | "max-width" | "width" | "min-height" | "max-height" | "height"
            ) {
                if let Some(m::Length { value, unit }) = crate::value::length(value).into_length() {
                    let length = Some(m::Length { value, unit });
                    match name {
                        "min-width" => out.min_width = length,
                        "max-width" => out.max_width = length,
                        "width" => {
                            out.min_width = length.clone();
                            out.max_width = length;
                        }
                        "min-height" => out.min_height = length,
                        "max-height" => out.max_height = length,
                        _ => {
                            out.min_height = length.clone();
                            out.max_height = length;
                        }
                    }
                } else {
                    out.unsupported.push(format!("media-feature:{inner}"));
                }
            } else if name == "prefers-color-scheme" {
                let selected = match value {
                    "light" => Some(m::ColorScheme::Light),
                    "dark" => Some(m::ColorScheme::Dark),
                    _ => None,
                };
                if selected.is_none()
                    || (out.color_scheme.is_some() && out.color_scheme != selected)
                {
                    // Conflicting conjuncts cannot be reduced to the last one.
                    out.unsupported.push(format!("media-feature:{inner}"));
                } else {
                    out.color_scheme = selected;
                }
            } else if name == "hover" {
                match value {
                    "none" => out.hover = Some(m::MediaHover::None),
                    "hover" => out.hover = Some(m::MediaHover::Hover),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "pointer" {
                match value {
                    "none" => out.pointer = Some(m::MediaPointer::None),
                    "coarse" => out.pointer = Some(m::MediaPointer::Coarse),
                    "fine" => out.pointer = Some(m::MediaPointer::Fine),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "forced-colors" {
                match m::MediaForcedColors::from_keyword(value) {
                    Some(choice) if out.forced_colors.is_none_or(|prior| prior == choice) => {
                        out.forced_colors = Some(choice);
                    }
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "prefers-contrast" {
                match m::MediaContrast::from_keyword(value) {
                    Some(choice) if out.prefers_contrast.is_none_or(|prior| prior == choice) => {
                        out.prefers_contrast = Some(choice);
                    }
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "prefers-reduced-motion" {
                match value {
                    "no-preference" => {
                        out.prefers_reduced_motion = Some(m::MediaReducedMotion::NoPreference)
                    }
                    "reduce" => out.prefers_reduced_motion = Some(m::MediaReducedMotion::Reduce),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else {
                out.unsupported.push(format!("media-feature:{inner}"));
            }
        } else if let Some((feature, range)) = inner
            .strip_prefix("width")
            .map(|range| ("width", range))
            .or_else(|| inner.strip_prefix("height").map(|range| ("height", range)))
        {
            let range = range.trim_start();
            let parsed = [">=", "<=", ">", "<", "="].into_iter().find_map(|op| {
                range.strip_prefix(op).and_then(|raw| {
                    crate::value::length(raw.trim())
                        .into_length()
                        .map(|l| (op, l))
                })
            });
            if let Some((op, length)) = parsed {
                let (min, max) = if feature == "width" {
                    (&mut out.min_width, &mut out.max_width)
                } else {
                    (&mut out.min_height, &mut out.max_height)
                };
                match op {
                    ">=" => *min = Some(length),
                    "<=" => *max = Some(length),
                    ">" => {
                        *min = Some(m::Length {
                            value: length.value.next_up(),
                            unit: length.unit,
                        })
                    }
                    "<" => {
                        *max = Some(m::Length {
                            value: length.value.next_down(),
                            unit: length.unit,
                        })
                    }
                    _ => {
                        *min = Some(m::Length {
                            value: length.value,
                            unit: length.unit,
                        });
                        *max = Some(length);
                    }
                }
            } else {
                out.unsupported.push(format!("media-feature:{inner}"));
            }
        } else {
            out.unsupported.push(format!("media-feature:{inner}"));
        }
    }
    out.boolean_features.sort();
    out.boolean_features.dedup();
    out
}

fn container_length(raw: &str) -> Option<m::Length> {
    crate::value::length(raw).into_length()
}

type ContainerWidthBound = (m::Length, bool);

/// Merge one lower or upper width bound when both bounds use the same unit. Mixed units
/// cannot be ordered before the cascade knows the root font size and viewport, so the
/// caller keeps the structured Boolean leaves instead of inventing one tighter bound.
fn merge_width_bound(
    existing: &mut Option<ContainerWidthBound>,
    next: m::Length,
    exclusive: bool,
    lower: bool,
) -> bool {
    let Some((current, current_exclusive)) = existing else {
        *existing = Some((next, exclusive));
        return true;
    };
    if current.unit != next.unit {
        return false;
    }
    let tighter = if lower {
        next.value > current.value
    } else {
        next.value < current.value
    };
    if tighter {
        *existing = Some((next, exclusive));
    } else if next.value == current.value {
        *current_exclusive |= exclusive;
    }
    true
}

/// Apply one `width <op> length` or `length <op> width` comparison, where `length_left`
/// records which side of the operator the length token was on. Returns false for an
/// operator outside the CSS range-syntax comparison set.
fn container_range_bound(
    min_width: &mut Option<ContainerWidthBound>,
    max_width: &mut Option<ContainerWidthBound>,
    op: &str,
    length: m::Length,
    length_left: bool,
) -> bool {
    // Flip the operator direction when the length is the left operand.
    let op = if length_left {
        match op {
            "<" => ">",
            ">" => "<",
            "<=" => ">=",
            ">=" => "<=",
            _ => return false,
        }
    } else {
        op
    };
    match op {
        ">=" => merge_width_bound(min_width, length, false, true),
        ">" => merge_width_bound(min_width, length, true, true),
        "<=" => merge_width_bound(max_width, length, false, false),
        "<" => merge_width_bound(max_width, length, true, false),
        "=" => {
            merge_width_bound(min_width, length.clone(), false, true)
                && merge_width_bound(max_width, length, false, false)
        }
        _ => false,
    }
}

/// Parse one parenthesized size feature of a container query. Width and inline-size share
/// the width measurement in a horizontal writing mode; the distinction stays recorded on
/// the condition because the logical feature requires that proof.
fn container_size_feature(
    inner: &str,
    min_width: &mut Option<ContainerWidthBound>,
    max_width: &mut Option<ContainerWidthBound>,
    inline_size: &mut bool,
) -> bool {
    let lower = inner.trim().to_ascii_lowercase();
    let width_feature = |name: &str| matches!(name, "width" | "min-width" | "max-width");
    let inline_feature =
        |name: &str| matches!(name, "inline-size" | "min-inline-size" | "max-inline-size");
    if matches!(lower.as_str(), "width" | "inline-size") {
        if lower == "inline-size" {
            *inline_size = true;
        }
        return merge_width_bound(
            min_width,
            m::Length {
                value: 0.0,
                unit: m::LengthUnit::Px,
            },
            true,
            true,
        );
    }
    if let Some((name, value)) = lower.split_once(':') {
        let name = name.trim();
        let value = value.trim();
        let inline = name.starts_with("min-inline")
            || name.starts_with("max-inline")
            || name == "inline-size";
        if !(width_feature(name) || inline_feature(name)) {
            return false;
        }
        let Some(length) = container_length(value) else {
            return false;
        };
        if inline {
            *inline_size = true;
        }
        return match name {
            "min-width" | "min-inline-size" => merge_width_bound(min_width, length, false, true),
            "max-width" | "max-inline-size" => merge_width_bound(max_width, length, false, false),
            _ => {
                merge_width_bound(min_width, length.clone(), false, true)
                    && merge_width_bound(max_width, length, false, false)
            }
        };
    }
    // Range syntax: `width <op> length`, `length <op> width` or a two-sided range.
    // Pad comparison operators with spaces for tokenization, keeping two-character
    // operators together. Container range values are lengths, so `<=`/`>=` are the only
    // multi-character operators and signs inside numbers are unaffected.
    let mut spaced = String::with_capacity(lower.len() + 16);
    let chars: Vec<char> = lower.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let c = chars[index];
        if matches!(c, '<' | '>' | '=') {
            spaced.push(' ');
            spaced.push(c);
            if matches!(c, '<' | '>') && chars.get(index + 1) == Some(&'=') {
                spaced.push('=');
                index += 1;
            }
            spaced.push(' ');
        } else {
            spaced.push(c);
        }
        index += 1;
    }
    let tokens: Vec<&str> = spaced.split_ascii_whitespace().collect();
    let comparison = |token: &str| matches!(token, "<" | "<=" | ">" | ">=" | "=");
    let feature_index = tokens
        .iter()
        .position(|token| matches!(*token, "width" | "inline-size"));
    let Some(feature_index) = feature_index else {
        return false;
    };
    let inline = inline_feature(tokens[feature_index]);
    if inline {
        *inline_size = true;
    }
    match (feature_index, tokens.len()) {
        (0, 3) => {
            // width <op> length
            let Some(length) = container_length(tokens[2]) else {
                return false;
            };
            comparison(tokens[1])
                && container_range_bound(min_width, max_width, tokens[1], length, false)
        }
        (2, 3) => {
            // length <op> width
            let Some(length) = container_length(tokens[0]) else {
                return false;
            };
            comparison(tokens[1])
                && container_range_bound(min_width, max_width, tokens[1], length, true)
        }
        (2, 5) => {
            // length <op> width <op> length. Both comparisons must belong to
            // the same less-than or greater-than range grammar branch.
            let less_than = matches!(tokens[1], "<" | "<=") && matches!(tokens[3], "<" | "<=");
            let greater_than = matches!(tokens[1], ">" | ">=") && matches!(tokens[3], ">" | ">=");
            if !(less_than || greater_than) {
                return false;
            }
            let (Some(left), Some(right)) =
                (container_length(tokens[0]), container_length(tokens[4]))
            else {
                return false;
            };
            container_range_bound(min_width, max_width, tokens[1], left, true)
                && container_range_bound(min_width, max_width, tokens[3], right, false)
        }
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ContainerQueryTokenKind {
    Open,
    Close,
    Word,
}

#[derive(Clone, Copy, Debug)]
struct ContainerQueryToken {
    kind: ContainerQueryTokenKind,
    start: usize,
    end: usize,
}

fn container_query_tokens(text: &str) -> Vec<ContainerQueryToken> {
    let mut tokens = Vec::new();
    let mut word_start = None;
    for (index, character) in text.char_indices() {
        match character {
            '(' | ')' => {
                if let Some(start) = word_start.take() {
                    tokens.push(ContainerQueryToken {
                        kind: ContainerQueryTokenKind::Word,
                        start,
                        end: index,
                    });
                }
                tokens.push(ContainerQueryToken {
                    kind: if character == '(' {
                        ContainerQueryTokenKind::Open
                    } else {
                        ContainerQueryTokenKind::Close
                    },
                    start: index,
                    end: index + character.len_utf8(),
                });
            }
            _ if character.is_whitespace() => {
                if let Some(start) = word_start.take() {
                    tokens.push(ContainerQueryToken {
                        kind: ContainerQueryTokenKind::Word,
                        start,
                        end: index,
                    });
                }
            }
            _ => {
                word_start.get_or_insert(index);
            }
        }
    }
    if let Some(start) = word_start {
        tokens.push(ContainerQueryToken {
            kind: ContainerQueryTokenKind::Word,
            start,
            end: text.len(),
        });
    }
    tokens
}

struct ContainerQueryParser<'a> {
    text: &'a str,
    tokens: Vec<ContainerQueryToken>,
    at: usize,
}

impl<'a> ContainerQueryParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            tokens: container_query_tokens(text),
            at: 0,
        }
    }

    fn token(&self) -> Option<ContainerQueryToken> {
        self.tokens.get(self.at).copied()
    }

    fn word(&self, token: ContainerQueryToken) -> Option<&'a str> {
        (token.kind == ContainerQueryTokenKind::Word).then_some(&self.text[token.start..token.end])
    }

    fn peek_word(&self) -> Option<&'a str> {
        self.token().and_then(|token| self.word(token))
    }

    fn accept_close(&mut self) -> Option<()> {
        (self
            .token()
            .is_some_and(|token| token.kind == ContainerQueryTokenKind::Close))
        .then(|| self.at += 1)
    }

    /// Parse one parenthesized query or leaf. A leaf can itself contain function
    /// parentheses (for example in an unsupported calc value), so leaf fallback consumes
    /// to the matching close instead of splitting on the first close.
    fn parenthesized(&mut self) -> Option<m::BuiltCssContainerLogic> {
        let open = self.token()?;
        if open.kind != ContainerQueryTokenKind::Open {
            return None;
        };
        self.at += 1;
        let content_start = open.end;
        let nested = self.token().is_some_and(|token| {
            token.kind == ContainerQueryTokenKind::Open
                || self.word(token).is_some_and(|word| word == "not")
        });
        if nested {
            let query = self.query()?;
            self.accept_close()?;
            return Some(query);
        }
        let mut depth = 1usize;
        while let Some(token) = self.token() {
            self.at += 1;
            match token.kind {
                ContainerQueryTokenKind::Open => depth += 1,
                ContainerQueryTokenKind::Close => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(container_logic_leaf(
                            self.text[content_start..token.start].trim(),
                        ));
                    }
                }
                ContainerQueryTokenKind::Word => {}
            }
        }
        None
    }

    /// CSS Containment 3 §4.4 query logic. `and` and `or` cannot mix at one
    /// unparenthesized level; `not` applies to one parenthesized query.
    fn query(&mut self) -> Option<m::BuiltCssContainerLogic> {
        if self.peek_word() == Some("not") {
            self.at += 1;
            return Some(m::BuiltCssContainerLogic::Not {
                query: Box::new(self.parenthesized()?),
            });
        }
        let first = self.parenthesized()?;
        let mut queries = vec![first];
        let mut operator = None;
        while let Some(word) = self.peek_word() {
            if !matches!(word, "and" | "or") {
                break;
            }
            if operator.is_some_and(|current| current != word) {
                return None;
            }
            operator = Some(word);
            self.at += 1;
            queries.push(self.parenthesized()?);
        }
        if queries.len() == 1 {
            return queries.pop();
        }
        match operator {
            Some("and") => Some(m::BuiltCssContainerLogic::And { queries }),
            Some("or") => Some(m::BuiltCssContainerLogic::Or { queries }),
            _ => None,
        }
    }

    fn parse(mut self) -> Option<m::BuiltCssContainerLogic> {
        let query = self.query()?;
        (self.at == self.tokens.len()).then_some(query)
    }
}

fn container_logic_leaf(inner: &str) -> m::BuiltCssContainerLogic {
    if inner.starts_with("style(") || inner.starts_with("style (") {
        return m::BuiltCssContainerLogic::Unsupported {
            reason: format!("container-feature:style:({inner})"),
        };
    }
    let mut min_width = None;
    let mut max_width = None;
    let mut inline_size = false;
    if container_size_feature(inner, &mut min_width, &mut max_width, &mut inline_size) {
        let (min_width, min_width_exclusive) = min_width
            .map(|(length, exclusive)| (Some(length), exclusive))
            .unwrap_or((None, false));
        let (max_width, max_width_exclusive) = max_width
            .map(|(length, exclusive)| (Some(length), exclusive))
            .unwrap_or((None, false));
        m::BuiltCssContainerLogic::Width {
            min_width,
            min_width_exclusive,
            max_width,
            max_width_exclusive,
            inline_size,
        }
    } else {
        m::BuiltCssContainerLogic::Unsupported {
            reason: format!("container-feature:{inner}"),
        }
    }
}

fn collect_container_logic_unsupported(
    logic: &m::BuiltCssContainerLogic,
    unsupported: &mut Vec<String>,
) {
    match logic {
        m::BuiltCssContainerLogic::Width { .. } => {}
        m::BuiltCssContainerLogic::Unsupported { reason } => unsupported.push(reason.clone()),
        m::BuiltCssContainerLogic::Not { query } => {
            collect_container_logic_unsupported(query, unsupported);
        }
        m::BuiltCssContainerLogic::And { queries } | m::BuiltCssContainerLogic::Or { queries } => {
            for query in queries {
                collect_container_logic_unsupported(query, unsupported);
            }
        }
    }
}

/// Copy the legacy conjunctive representation when the tree is exactly a conjunction.
/// Negation, disjunction and parentheses that change grouping need the structured tree.
fn plain_container_conjunction(
    logic: &m::BuiltCssContainerLogic,
    out: &mut m::BuiltCssContainerCondition,
) -> bool {
    let mut width_leaves = Vec::new();
    let mut stack = vec![logic];
    while let Some(current) = stack.pop() {
        match current {
            m::BuiltCssContainerLogic::Width { .. } => width_leaves.push(current),
            // An unsupported conjunct is still part of the Boolean value. Collapsing the
            // width leaves into the legacy fields would silently drop it.
            m::BuiltCssContainerLogic::Unsupported { .. } => return false,
            m::BuiltCssContainerLogic::And { queries } => stack.extend(queries.iter()),
            m::BuiltCssContainerLogic::Not { .. } | m::BuiltCssContainerLogic::Or { .. } => {
                return false;
            }
        }
    }
    let mut min_width = None;
    let mut max_width = None;
    let mut legacy_inline_size = false;
    for leaf in width_leaves {
        let m::BuiltCssContainerLogic::Width {
            min_width: leaf_min,
            min_width_exclusive,
            max_width: leaf_max,
            max_width_exclusive,
            inline_size,
        } = leaf
        else {
            continue;
        };
        // The legacy fields have inclusive semantics. Keep strict range comparisons in
        // the typed tree rather than approximating them with floating-point neighbors.
        if *min_width_exclusive || *max_width_exclusive {
            return false;
        }
        legacy_inline_size |= *inline_size;
        if let Some(min) = leaf_min
            && !merge_width_bound(&mut min_width, min.clone(), false, true)
        {
            return false;
        }
        if let Some(max) = leaf_max
            && !merge_width_bound(&mut max_width, max.clone(), false, false)
        {
            return false;
        }
    }
    out.inline_size = legacy_inline_size;
    out.min_width = min_width.map(|(length, _)| length);
    out.max_width = max_width.map(|(length, _)| length);
    true
}

fn container_name_token_end(query: &str) -> usize {
    let mut end = 0usize;
    while let Some(c) = query.get(end..).and_then(|rest| rest.chars().next()) {
        if c.is_ascii_whitespace() || c == '(' {
            break;
        }
        if c != '\\' {
            end += c.len_utf8();
            continue;
        }
        end += 1;
        let mut hex_digits = 0usize;
        while hex_digits < 6
            && query
                .get(end..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|next| next.is_ascii_hexdigit())
        {
            end += query[end..].chars().next().map_or(0, char::len_utf8);
            hex_digits += 1;
        }
        if hex_digits > 0 {
            if query[end..].starts_with("\r\n") {
                end += 2;
            } else if let Some(next) = query.get(end..).and_then(|rest| rest.chars().next())
                && next.is_whitespace()
            {
                end += next.len_utf8();
            }
        } else if let Some(next) = query.get(end..).and_then(|rest| rest.chars().next())
            && !matches!(next, '\n' | '\r' | '\u{000c}')
        {
            end += next.len_utf8();
        }
    }
    end
}

/// Decoded custom identifiers in a `container-name` value (CSS Containment 3 §4.1).
/// Returns `None` when the value is not exactly a whitespace-separated ident list;
/// `none` and CSS-wide keywords are keywords rather than name lists and are handled
/// by the typed value parser.
pub fn container_name_idents(raw: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut position = 0usize;
    while position < raw.len() {
        while let Some(c) = raw
            .get(position..)
            .and_then(|rest| rest.chars().next())
            .filter(|c| c.is_ascii_whitespace())
        {
            position += c.len_utf8();
        }
        if position >= raw.len() {
            break;
        }
        let end = position + container_name_token_end(&raw[position..]);
        if end == position {
            return None;
        }
        out.push(container_name_ident(&raw[position..end])?);
        position = end;
        if position < raw.len()
            && !raw[position..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_whitespace())
        {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The decoded names and container type in a `container` shorthand value
/// (CSS Containment 3 §4.3). An empty name vector is the `none` name value.
/// CSS-wide keywords are not shorthand component values here; callers handle
/// them before using this decomposition.
pub fn container_shorthand_parts(raw: &str) -> Option<(Vec<String>, String)> {
    let (names, type_) = match raw.split_once('/') {
        Some((left, right)) => (left.trim(), Some(right.trim())),
        None => (raw.trim(), None),
    };
    let type_value = match type_ {
        None => "normal",
        Some(keyword) => {
            let keyword = keyword.to_ascii_lowercase();
            match keyword.as_str() {
                "normal" => "normal",
                "size" => "size",
                "inline-size" => "inline-size",
                _ => return None,
            }
        }
    };
    if names.is_empty() {
        return None;
    }
    let names = if names.eq_ignore_ascii_case("none") {
        Vec::new()
    } else {
        container_name_idents(names)?
    };
    Some((names, type_value.to_owned()))
}

/// Container facts for one `@container` prelude (CSS Containment 3 §4.4). Width and
/// inline-size leaves are structured. Boolean combinations over those leaves keep a
/// typed tree for tri-state evaluation; non-width and style features stay explicit
/// unsupported leaves rather than becoming false.
pub fn container_condition(prelude: &str) -> m::BuiltCssContainerCondition {
    let compact = prelude.trim();
    let mut out = m::BuiltCssContainerCondition {
        query: compact.into(),
        name: None,
        min_width: None,
        max_width: None,
        inline_size: false,
        logic: None,
        unsupported: vec![],
    };
    let mut query = compact.trim_start();
    if !query.starts_with('(') {
        let token_end = container_name_token_end(query);
        let token = &query[..token_end];
        if let Some(name) = container_name_ident(token) {
            // Container names are custom identifiers and therefore case-sensitive;
            // only the query operators and feature spelling are ASCII-insensitive.
            out.name = Some(name);
            query = query[token_end..].trim_start();
        }
    }
    let lower = query.to_ascii_lowercase();
    let rest = lower.as_str().trim_start();
    if rest.is_empty() {
        out.unsupported.push(format!("container-logic:{compact}"));
        return out;
    }
    let Some(logic) = ContainerQueryParser::new(rest).parse() else {
        out.unsupported.push(format!("container-logic:{compact}"));
        return out;
    };
    collect_container_logic_unsupported(&logic, &mut out.unsupported);
    if !plain_container_conjunction(&logic, &mut out) {
        out.logic = Some(logic);
    }
    out.unsupported.sort();
    out.unsupported.dedup();
    out
}

trait IntoLength {
    fn into_length(self) -> Option<m::Length>;
}
impl IntoLength for Option<m::StyleValue> {
    fn into_length(self) -> Option<m::Length> {
        match self? {
            m::StyleValue::Length { value, unit } => Some(m::Length { value, unit }),
            m::StyleValue::Clamp { .. }
            | m::StyleValue::LengthExpression { .. }
            | m::StyleValue::Color { .. }
            | m::StyleValue::Number { .. }
            | m::StyleValue::Keyword { .. }
            | m::StyleValue::Tracks { .. }
            | m::StyleValue::GridAreas { .. }
            | m::StyleValue::GridLine { .. }
            | m::StyleValue::Transforms { .. }
            | m::StyleValue::FillLayers { .. }
            | m::StyleValue::Filters { .. }
            | m::StyleValue::Image { .. }
            | m::StyleValue::ClipShape { .. }
            | m::StyleValue::ScrollbarColor { .. }
            | m::StyleValue::FontFeatures { .. }
            | m::StyleValue::FontVariationAxes { .. }
            | m::StyleValue::DashPattern { .. }
            | m::StyleValue::NineSlice { .. }
            | m::StyleValue::ImageSlice { .. }
            | m::StyleValue::Reflection { .. }
            | m::StyleValue::TextShadows { .. }
            | m::StyleValue::BorderSpacing { .. }
            | m::StyleValue::Position { .. }
            | m::StyleValue::Token { .. }
            | m::StyleValue::Unresolved { .. } => None,
        }
    }
}

pub fn split_selector_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut escaped = false;
    let mut quote = None;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn css_unescape(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(first) = chars.next() else { break };
        if first.is_ascii_hexdigit() {
            let mut digits = String::from(first);
            while digits.len() < 6 && chars.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                digits.push(chars.next().unwrap_or_default());
            }
            if let Ok(value) = u32::from_str_radix(&digits, 16)
                && let Some(c) = char::from_u32(if value == 0 { 0xfffd } else { value })
            {
                out.push(c);
            }
            if chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
        } else if !matches!(first, '\n' | '\r' | '\x0c') {
            out.push(first);
        }
    }
    out
}

fn ident(text: &str, pos: usize) -> (String, usize) {
    let mut end = pos;
    while end < text.len() {
        let c = text[end..].chars().next().unwrap_or('\0');
        if c == '\\' {
            if let Some(next) = crate::syntax::consume_css_escape(text, end) {
                end = next;
            } else {
                break;
            }
        } else if c.is_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii() {
            end += c.len_utf8();
        } else {
            break;
        }
    }
    (text[pos..end].into(), end)
}

fn balanced(text: &str, pos: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in text[pos..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            c if c == open => depth += 1,
            c if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(pos + index);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_attribute(content: &str) -> (m::CssAttributeSelector, bool) {
    let content = content.trim();
    let mut operator = None;
    let mut op_pos = None;
    for op in ["~=", "|=", "^=", "$=", "*=", "="] {
        if let Some(pos) = content.find(op) {
            operator = Some(match op {
                "~=" => m::CssAttributeOperator::Includes,
                "|=" => m::CssAttributeOperator::DashMatch,
                "^=" => m::CssAttributeOperator::Prefix,
                "$=" => m::CssAttributeOperator::Suffix,
                "*=" => m::CssAttributeOperator::Substring,
                _ => m::CssAttributeOperator::Equals,
            });
            op_pos = Some((pos, op.len()));
            break;
        }
    }
    let (name, rest) = if let Some((pos, len)) = op_pos {
        (content[..pos].trim(), Some(content[pos + len..].trim()))
    } else {
        (content, None)
    };
    let name_valid = !name.is_empty()
        && name
            .split('|')
            .all(|part| part == "*" || part.is_empty() || is_css_ident_with_escapes(part))
        && !name.ends_with('|');
    let mut insensitive = false;
    let mut valid = name_valid;
    let value = if let Some(raw) = rest {
        if raw.is_empty() {
            valid = false;
            None
        } else if raw.starts_with(['"', '\'']) {
            let quote = raw.as_bytes()[0];
            let mut pos = 1usize;
            let mut escaped = false;
            let mut close = None;
            while pos < raw.len() {
                let b = raw.as_bytes()[pos];
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == quote {
                    close = Some(pos);
                    break;
                }
                pos += 1;
            }
            if let Some(end) = close {
                let tail = raw[end + 1..].trim();
                if tail.is_empty() {
                    // no modifier
                } else if matches!(tail, "i" | "I" | "s" | "S") {
                    insensitive = matches!(tail, "i" | "I");
                } else {
                    valid = false;
                }
                Some(css_unescape(&raw[1..end]))
            } else {
                valid = false;
                None
            }
        } else {
            let (raw_ident, end) = ident(raw, 0);
            let tail = raw[end..].trim();
            if raw_ident.is_empty() || !is_css_ident_with_escapes(&raw_ident) {
                valid = false;
            } else if tail.is_empty() {
                // no modifier
            } else if end < raw.len()
                && raw[end..].starts_with(|c: char| c.is_ascii_whitespace())
                && matches!(tail, "i" | "I" | "s" | "S")
            {
                insensitive = matches!(tail, "i" | "I");
            } else {
                valid = false;
            }
            Some(css_unescape(&raw_ident))
        }
    } else {
        None
    };
    (
        m::CssAttributeSelector {
            name: css_unescape(name),
            operator,
            value,
            case_insensitive: insensitive,
        },
        valid,
    )
}

fn parse_compound(text: &str) -> (m::CssSelectorCompound, BTreeSet<String>, bool) {
    let mut out = m::CssSelectorCompound::default();
    let mut limits = BTreeSet::new();
    let mut pos = 0usize;
    let mut ok = true;
    if text.starts_with('*') {
        out.universal = true;
        pos = 1;
    } else {
        let (raw, end) = ident(text, 0);
        if !raw.is_empty() {
            out.tag = Some(css_unescape(&raw).to_ascii_lowercase());
            pos = end;
        }
    }
    while pos < text.len() {
        let c = text[pos..].chars().next().unwrap_or('\0');
        if matches!(c, '.' | '#') {
            let (raw, end) = ident(text, pos + 1);
            if raw.is_empty() {
                ok = false;
                break;
            }
            let value = css_unescape(&raw);
            if c == '.' {
                out.classes.push(value);
            } else {
                out.ids.push(value);
            }
            pos = end;
        } else if c == '[' {
            let Some(end) = balanced(text, pos, '[', ']') else {
                ok = false;
                break;
            };
            let (attr, valid) = parse_attribute(&text[pos + 1..end]);
            ok &= valid;
            out.attributes.push(attr);
            pos = end + 1;
        } else if c == ':' {
            let element = text[pos..].starts_with("::");
            pos += if element { 2 } else { 1 };
            let (raw, end) = ident(text, pos);
            if raw.is_empty() {
                ok = false;
                break;
            }
            let name = css_unescape(&raw).to_ascii_lowercase();
            pos = end;
            let mut argument = None;
            let mut selectors = Vec::new();
            if text[pos..].starts_with('(') {
                let Some(close) = balanced(text, pos, '(', ')') else {
                    ok = false;
                    break;
                };
                let arg = text[pos + 1..close].trim();
                argument = Some(arg.into());
                if matches!(name.as_str(), "is" | "where" | "not") {
                    selectors = split_selector_list(arg)
                        .into_iter()
                        .map(|part| parse_selector(part).0)
                        .collect();
                } else if name == "has" {
                    selectors = split_selector_list(arg)
                        .into_iter()
                        .map(|part| parse_relative_selector(part).0)
                        .collect();
                }
                pos = close + 1;
            }
            if name == "has" {
                limits.insert(":has()".into());
            }
            if element && !supported_pseudo_element_name(&name) {
                limits.insert(format!("pseudo-element::{name}"));
            }
            out.pseudo_classes.push(m::CssPseudoClass {
                name,
                argument,
                element,
                selectors,
            });
        } else {
            ok = false;
            break;
        }
    }
    (out, limits, ok)
}

fn parse_relative_selector(selector: &str) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
    let trimmed = selector.trim_start();
    let (leading, rest) = match trimmed.chars().next() {
        Some('>') => (Some(m::CssCombinator::Child), &trimmed[1..]),
        Some('+') => (Some(m::CssCombinator::AdjacentSibling), &trimmed[1..]),
        Some('~') => (Some(m::CssCombinator::GeneralSibling), &trimmed[1..]),
        _ => (None, trimmed),
    };
    let (mut ast, weight, limits) = parse_selector(rest);
    ast.relative_combinator = leading;
    (ast, weight, limits)
}

pub fn parse_selector(selector: &str) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
    // Tokenize at top level, treating whitespace as descendant unless an explicit combinator follows.
    let mut pieces: Vec<(bool, String)> = Vec::new(); // true compound, false combinator text
    let mut start = 0usize;
    let mut pos = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    while pos < selector.len() {
        let c = selector[pos..].chars().next().unwrap_or('\0');
        if c == '\\' {
            pos = crate::syntax::consume_css_escape(selector, pos).unwrap_or(pos + 1);
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 && c.is_whitespace() => {
                if !selector[start..pos].trim().is_empty() {
                    pieces.push((true, selector[start..pos].trim().into()));
                }
                while pos < selector.len()
                    && selector[pos..]
                        .chars()
                        .next()
                        .is_some_and(char::is_whitespace)
                {
                    pos += selector[pos..].chars().next().unwrap_or('\0').len_utf8();
                }
                if !pieces.is_empty()
                    && pieces.last().is_some_and(|p| p.0)
                    && !selector[pos..].starts_with(['>', '+', '~'])
                    && pos < selector.len()
                {
                    pieces.push((false, " ".into()));
                }
                start = pos;
                continue;
            }
            '>' | '+' | '~' if depth == 0 => {
                if !selector[start..pos].trim().is_empty() {
                    pieces.push((true, selector[start..pos].trim().into()));
                }
                pieces.push((false, c.into()));
                pos += 1;
                while pos < selector.len()
                    && selector[pos..]
                        .chars()
                        .next()
                        .is_some_and(char::is_whitespace)
                {
                    pos += selector[pos..].chars().next().unwrap_or('\0').len_utf8();
                }
                start = pos;
                continue;
            }
            _ => {}
        }
        pos += c.len_utf8();
    }
    if !selector[start..].trim().is_empty() {
        pieces.push((true, selector[start..].trim().into()));
    }
    let compounds_text: Vec<_> = pieces
        .iter()
        .filter(|p| p.0)
        .map(|p| p.1.as_str())
        .collect();
    let combinators: Vec<_> = pieces
        .iter()
        .filter(|p| !p.0)
        .map(|p| match p.1.as_str() {
            ">" => m::CssCombinator::Child,
            "+" => m::CssCombinator::AdjacentSibling,
            "~" => m::CssCombinator::GeneralSibling,
            _ => m::CssCombinator::Descendant,
        })
        .collect();
    let mut compounds = Vec::new();
    let mut limits = BTreeSet::new();
    let mut valid = !compounds_text.is_empty() && combinators.len() + 1 == compounds_text.len();
    for text in compounds_text {
        let (compound, mut one, ok) = parse_compound(text);
        valid &= ok;
        limits.append(&mut one);
        compounds.push(compound);
    }
    let ast = m::CssSelectorAst {
        compounds,
        combinators,
        relative_combinator: None,
        parse_error: !valid,
    };
    if !valid {
        limits.insert("selector-parse-error".into());
    }
    let weight = specificity(&ast);
    (ast, weight, limits)
}

/// Standard pseudo-element names the selector machinery recognizes as pseudo-element
/// subjects. Their rules never participate in element-property candidate sets; unknown
/// pseudo-element names stay explicit match limits rather than being silently recognized.
fn supported_pseudo_element_name(name: &str) -> bool {
    matches!(
        name,
        "before" | "after" | "first-line" | "first-letter" | "selection" | "backdrop"
    )
}

/// Returns whether the rightmost subject compound is explicitly a pseudo-element.
/// Pseudo-element boxes are not the originating element's own box, so these rules must
/// not participate in element-property candidate sets. Legacy single-colon spellings of
/// the original pseudo-elements are included; unrecognised or nested forms stay
/// conservative element candidates rather than being silently dropped.
pub fn selector_subject_is_pseudo_element(ast: &m::CssSelectorAst) -> bool {
    ast.compounds.last().is_some_and(|compound| {
        compound
            .pseudo_classes
            .iter()
            .any(|pseudo| pseudo.element || supported_pseudo_element_name(&pseudo.name))
    })
}

/// Returns whether one cascade rule's subject is a pseudo-element rather than an element.
pub fn rule_targets_pseudo_element(rule: &m::BuiltCssRule) -> bool {
    selector_subject_is_pseudo_element(&rule.selector_ast)
}

fn specificity(ast: &m::CssSelectorAst) -> [u32; 3] {
    fn compound(c: &m::CssSelectorCompound) -> [u32; 3] {
        let mut out = [
            c.ids.len() as u32,
            (c.classes.len() + c.attributes.len()) as u32,
            u32::from(c.tag.is_some()),
        ];
        for pseudo in &c.pseudo_classes {
            if pseudo.element {
                out[2] += 1;
            } else if pseudo.name == "where" {
            } else if matches!(pseudo.name.as_str(), "is" | "not" | "has")
                && !pseudo.selectors.is_empty()
            {
                let best = pseudo
                    .selectors
                    .iter()
                    .map(specificity)
                    .max()
                    .unwrap_or([0, 0, 0]);
                out[0] += best[0];
                out[1] += best[1];
                out[2] += best[2];
            } else {
                out[1] += 1;
            }
        }
        out
    }
    ast.compounds
        .iter()
        .map(compound)
        .fold([0, 0, 0], |mut sum, part| {
            sum[0] += part[0];
            sum[1] += part[1];
            sum[2] += part[2];
            sum
        })
}

fn raw_unresolved(text: &str, reason: &str) -> m::StyleValue {
    m::StyleValue::Unresolved {
        text: text.into(),
        reason: reason.into(),
        refinement: None,
    }
}

/// How a property's grammar consumes dimensionless numbers in math functions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MathNumberKind {
    /// `<integer>` only: number-typed calculations are valid and round to the
    /// nearest integer at the end of the conversion (CSS Values 4 §10.9).
    Integer,
    /// `<number>` only: number-typed calculations are valid as written.
    Number,
    /// The grammar accepts both a dimensionless number and a length or
    /// percentage, so either math result type is valid.
    NumberOrLength,
}

fn math_number_kind(css_property: &str) -> Option<MathNumberKind> {
    Some(match css_property {
        "z-index" | "order" | "orphans" | "widows" | "column-count" => MathNumberKind::Integer,
        "opacity" | "flex-grow" | "flex-shrink" | "font-weight" | "font-size-adjust" => {
            MathNumberKind::Number
        }
        "line-height" | "tab-size" => MathNumberKind::NumberOrLength,
        _ => return None,
    })
}

/// CSS Values and Units 4 §5.2: rounding to the nearest integer rounds in the
/// direction of +∞ when the fractional portion is exactly 0.5.
fn round_math_integer(value: f64) -> f64 {
    let rounded = (value + 0.5).floor();
    if rounded == 0.0 { 0.0 } else { rounded }
}

pub fn typed_value(css_property: &str, raw: &str) -> m::StyleValue {
    let raw = raw.trim();
    if raw.to_ascii_lowercase().contains("var(") {
        return raw_unresolved(
            raw,
            "CSS custom property depends on the element cascade environment",
        );
    }
    if css_property == "display"
        && let Some((_, value)) = crate::declaration::declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return value;
    }
    // A logical corner shape has the grammar of the physical corner it competes with.
    let simple_property = crate::simple::logical_corner_shape(css_property).unwrap_or(css_property);
    if let Some((_, value)) = crate::simple::declaration(simple_property, raw) {
        return value;
    }
    if matches!(
        css_property,
        "grid-template-areas"
            | "text-indent"
            | "text-wrap-style"
            | "field-sizing"
            | "zoom"
            | "clip-path"
            | "clip"
            | "font-feature-settings"
            | "font-kerning"
            | "font-optical-sizing"
            | "font-stretch"
            | "font-variant-alternates"
            | "font-variant-caps"
            | "font-variant-east-asian"
            | "font-variant-emoji"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-position"
            | "font-variation-settings"
            | "font-width"
            | "text-decoration-line"
            | "text-decoration-color"
            | "text-decoration-style"
            | "text-decoration-thickness"
            | "text-underline-offset"
            | "text-underline-position"
            | "text-decoration-skip-ink"
            | "outline-width"
            | "outline-style"
            | "outline-color"
            | "outline-offset"
            | "fill"
            | "fill-opacity"
            | "stroke"
            | "stroke-width"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "stroke-opacity"
            | "text-shadow"
            | "border-spacing"
            | "object-fit"
            | "object-position"
            | "mask-image"
            | "filter"
    ) && let Some((_, value)) = declaration(css_property, raw)
    {
        return value;
    }
    if css_property == "word-break" {
        let value = raw.to_ascii_lowercase();
        return if matches!(
            value.as_str(),
            "normal" | "break-all" | "keep-all" | "break-word"
        ) || css_wide_keyword(raw).is_some()
        {
            m::StyleValue::Keyword { value }
        } else {
            raw_unresolved(raw, "Unsupported word-break value")
        };
    }
    if css_property == "text-overflow" {
        if let Some(keyword) = css_wide_keyword(raw) {
            return m::StyleValue::Keyword {
                value: keyword.into(),
            };
        }
        let lower = raw.to_ascii_lowercase();
        if matches!(lower.as_str(), "clip" | "ellipsis") {
            return m::StyleValue::Keyword { value: lower };
        }
        let parts = crate::value::css_components(raw).unwrap_or_default();
        if parts.len() > 1 {
            return raw_unresolved(
                raw,
                "text-overflow two-edge values are not representable in the model",
            );
        }
        if raw.starts_with('\'') || raw.starts_with('"') {
            return raw_unresolved(
                raw,
                "text-overflow string requires proof that the fonts cover its glyphs",
            );
        }
        if lower == "fade" || lower.starts_with("fade(") {
            return raw_unresolved(raw, "text-overflow fade is not representable in the model");
        }
        return raw_unresolved(raw, "Unsupported text-overflow value");
    }
    if css_property == "container-type" {
        let value = raw.to_ascii_lowercase();
        return if matches!(value.as_str(), "normal" | "size" | "inline-size")
            || css_wide_keyword(raw).is_some()
        {
            m::StyleValue::Keyword { value }
        } else {
            raw_unresolved(raw, "Unsupported container-type value")
        };
    }
    if css_property == "container-name" {
        let lower = raw.to_ascii_lowercase();
        if lower == "none" || css_wide_keyword(raw).is_some() {
            return m::StyleValue::Keyword { value: lower };
        }
        return if let Some(names) = container_name_idents(raw) {
            m::StyleValue::Keyword {
                value: names.join(" "),
            }
        } else {
            raw_unresolved(raw, "Unsupported container-name value")
        };
    }
    if css_property == "box-shadow" {
        return box_shadow_typed_value(raw);
    }
    // The cascade composes these parts with the winning source; keep their checked text.
    if matches!(
        css_property,
        "border-image-slice" | "border-image-width" | "border-image-outset" | "border-image-repeat"
    ) {
        use crate::border_image as b;
        let valid = css_wide_keyword(raw).is_some()
            || match css_property {
                "border-image-slice" => b::parse_slice(raw).is_some(),
                "border-image-width" => b::parse_width(raw).is_some(),
                "border-image-outset" => b::parse_outset(raw).is_some(),
                _ => b::parse_repeat(raw).is_some(),
            };
        return if valid {
            m::StyleValue::Keyword {
                value: raw.trim().to_ascii_lowercase(),
            }
        } else {
            raw_unresolved(raw, &format!("Unsupported {css_property} value"))
        };
    }
    if matches!(
        css_property,
        "-webkit-mask-box-image-slice"
            | "-webkit-mask-box-image-width"
            | "-webkit-mask-box-image-outset"
            | "-webkit-mask-box-image-repeat"
    ) {
        use crate::border_image as b;
        let valid = css_wide_keyword(raw).is_some()
            || match css_property {
                "-webkit-mask-box-image-slice" => b::parse_slice(raw).is_some(),
                "-webkit-mask-box-image-width" => b::parse_width(raw).is_some(),
                "-webkit-mask-box-image-outset" => b::parse_outset(raw).is_some(),
                _ => b::parse_repeat(raw).is_some(),
            };
        return if valid {
            m::StyleValue::Keyword {
                value: raw.trim().to_ascii_lowercase(),
            }
        } else {
            raw_unresolved(raw, &format!("Unsupported {css_property} value"))
        };
    }
    let implicit_grid = matches!(
        css_property,
        "grid-auto-flow" | "grid-auto-columns" | "grid-auto-rows"
    );
    if implicit_grid && let Some(keyword) = css_wide_keyword(raw) {
        return m::StyleValue::Keyword {
            value: keyword.into(),
        };
    }
    let grid_line_property = matches!(
        css_property,
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    );
    let whole_math_function = crate::math::complete_math_function_value(raw);
    // The value of an individual transform property is an operation, so a lone math function
    // is not the plain length the generic path below makes of it.
    if whole_math_function && matches!(css_property, "translate" | "rotate" | "scale") {
        return declaration(css_property, raw)
            .map(|(_, value)| value)
            .filter(|value| !matches!(value, m::StyleValue::Unresolved { .. }))
            .unwrap_or_else(|| {
                raw_unresolved(
                    raw,
                    &format!("CSS {css_property} math does not reduce to one value and unit"),
                )
            });
    }
    if let Some((_, value)) = declaration(css_property, raw)
        && (!matches!(value, m::StyleValue::Unresolved { .. }) && !whole_math_function
            || grid_line_property
            || implicit_grid)
    {
        return value;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("calc(")
        || lower.contains("clamp(")
        || lower.contains("min(")
        || lower.contains("max(")
    {
        let number_kind = math_number_kind(css_property);
        if (raw.starts_with("calc(")
            || raw.starts_with("min(")
            || raw.starts_with("max(")
            || raw.starts_with("clamp("))
            && let Some(value) =
                crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new())
        {
            match value {
                crate::evaluation::CalcValue::Length(length) => {
                    // A length-typed calculation is only valid where the property's
                    // grammar accepts a length. On `<integer>`/`<number>`-only
                    // properties fall through to the property-appropriate error.
                    if !matches!(
                        number_kind,
                        Some(MathNumberKind::Integer | MathNumberKind::Number)
                    ) {
                        return m::StyleValue::Length {
                            value: length.value,
                            unit: length.unit,
                        };
                    }
                }
                crate::evaluation::CalcValue::Number(value) => match number_kind {
                    Some(MathNumberKind::Integer) => {
                        return m::StyleValue::Number {
                            value: round_math_integer(value),
                        };
                    }
                    Some(MathNumberKind::Number | MathNumberKind::NumberOrLength) => {
                        return m::StyleValue::Number { value };
                    }
                    None => {}
                },
            }
        }
        // `<integer>`/`<number>`-only grammars reject length math outright; parsing
        // the text as a length here would invent a value the property cannot take.
        if !matches!(
            number_kind,
            Some(MathNumberKind::Integer | MathNumberKind::Number)
        ) && let Some(value) = crate::value::length(raw)
        {
            return value;
        }
        let reason = if whole_math_function {
            let expectation = match number_kind {
                Some(MathNumberKind::Integer | MathNumberKind::Number) => {
                    crate::math::MathTypeExpectation::Number
                }
                Some(MathNumberKind::NumberOrLength) | None => {
                    crate::math::MathTypeExpectation::LengthPercentage
                }
            };
            crate::math::typed_expression(raw, expectation)
                .err()
                .map_or(m::PENDING_CSS_CALCULATION.into(), |error| {
                    error.reason().to_owned()
                })
        } else {
            m::PENDING_CSS_CALCULATION.into()
        };
        return raw_unresolved(raw, &reason);
    }
    if css_property == "backdrop-filter"
        && let Some(inner) = raw.strip_prefix("blur(").and_then(|v| v.strip_suffix(')'))
        && let Some(value) = crate::value::length(inner)
    {
        return value;
    }
    if let Some(value) = crate::value::length(raw) {
        return value;
    }
    // A bare identifier such as "red" can also be a font family, an animation
    // name or an untyped custom property. Interpret it at the consuming property.
    let color_property = matches!(css_property, "color" | "fill" | "stroke")
        || (!css_property.starts_with("--") && css_property.ends_with("-color"));
    if (color_property
        || raw.eq_ignore_ascii_case("transparent")
        || raw.starts_with('#')
        || raw.contains('('))
        && let Some(value) = crate::value::color(raw)
    {
        return value;
    }
    if matches!(css_property, "font-family")
        && let Some(value) = crate::value::font_family_list(raw)
    {
        return m::StyleValue::Keyword { value };
    }
    if let Ok(value) = raw.parse::<f64>()
        && value.is_finite()
    {
        return m::StyleValue::Number { value };
    }
    if !raw.is_empty()
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return m::StyleValue::Keyword { value: raw.into() };
    }
    raw_unresolved(raw, "Cannot determine style value locally from built CSS")
}

/// Type a complete `box-shadow` list (CSS Backgrounds 3 §7.1) written in a built rule.
///
/// The model keeps `boxShadow` as the canonical serialized list documented in the source
/// model: every layer is an optional `inset`, two to four pixel lengths and one explicit
/// hex color, or the whole value is `none`. A layer outside that grammar keeps the whole
/// declaration unresolved, because dropping it would change the painted shadow stack:
/// an omitted color is `currentcolor` and font- or viewport-relative lengths depend on the
/// element, so neither is decided without the element cascade.
fn box_shadow_typed_value(raw: &str) -> m::StyleValue {
    if let Some(keyword) = css_wide_keyword(raw) {
        return m::StyleValue::Keyword {
            value: keyword.into(),
        };
    }
    let canonical = crate::evaluation::parse_box_shadow(raw, &std::collections::BTreeMap::new());
    let Some(canonical) = canonical else {
        return raw_unresolved(raw, "Unsupported box-shadow value");
    };
    if canonical == "none" {
        return m::StyleValue::Keyword { value: canonical };
    }
    let local_layer = |layer: &str| {
        let mut tokens = layer.split_ascii_whitespace().peekable();
        tokens.next_if_eq(&"inset");
        let tokens = tokens.collect::<Vec<_>>();
        let Some((color, lengths)) = tokens.split_last() else {
            return false;
        };
        color.starts_with('#')
            && (2..=4).contains(&lengths.len())
            && lengths.iter().all(|length| length.ends_with("px"))
    };
    if canonical.split(", ").all(local_layer) {
        m::StyleValue::Keyword { value: canonical }
    } else {
        raw_unresolved(
            raw,
            "box-shadow layer needs pixel lengths and an explicit color to resolve locally",
        )
    }
}

fn longhand(css_property: &str, raw: &str) -> m::BuiltCssLonghand {
    m::BuiltCssLonghand {
        css_property: css_property.into(),
        value: typed_value(css_property, raw),
    }
}

pub(crate) fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

fn four_sides(raw: &str) -> Option<[&str; 4]> {
    match css_words(raw).as_slice() {
        [a] => Some([a, a, a, a]),
        [a, b] => Some([a, b, a, b]),
        [a, b, c] => Some([a, b, c, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => None,
    }
}

fn var_references_stay_inside_functions(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    if !lower.contains("var(") {
        return false;
    }
    let bytes = lower.as_bytes();
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if escaped {
            escaped = false;
            index += 1;
            continue;
        }
        if byte == b'\\' {
            escaped = true;
            index += 1;
            continue;
        }
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            index += 1;
            continue;
        }
        if matches!(byte, b'"' | b'\'') {
            quote = Some(byte);
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"var(") && depth == 0 {
            return false;
        }
        match byte {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        index += 1;
    }
    true
}

fn fixed_shape_var_shorthand(name: &str, value: &str) -> bool {
    matches!(
        name,
        "padding"
            | "margin"
            | "inset"
            | "padding-inline"
            | "margin-inline"
            | "padding-block"
            | "margin-block"
            | "inset-inline"
            | "inset-block"
    ) && css_words(value).iter().all(|word| {
        !word.to_ascii_lowercase().contains("var(") || var_references_stay_inside_functions(word)
    })
}

pub(crate) fn css_wide_keyword(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
}

fn container_name_ident(raw: &str) -> Option<String> {
    if !is_css_ident_with_escapes(raw) {
        return None;
    }
    let decoded = unescape_css(raw);
    let lower = decoded.to_ascii_lowercase();
    (!matches!(
        lower.as_str(),
        "none"
            | "and"
            | "not"
            | "or"
            | "default"
            | "initial"
            | "inherit"
            | "unset"
            | "revert"
            | "revert-layer"
    ))
    .then_some(decoded)
}

fn shorthand_targets(name: &str) -> Option<Vec<&'static str>> {
    let sides = ["top", "right", "bottom", "left"];
    let border_sides: Vec<&'static str> = sides
        .iter()
        .flat_map(|side| {
            [
                match *side {
                    "top" => "border-top-width",
                    "right" => "border-right-width",
                    "bottom" => "border-bottom-width",
                    _ => "border-left-width",
                },
                match *side {
                    "top" => "border-top-style",
                    "right" => "border-right-style",
                    "bottom" => "border-bottom-style",
                    _ => "border-left-style",
                },
                match *side {
                    "top" => "border-top-color",
                    "right" => "border-right-color",
                    "bottom" => "border-bottom-color",
                    _ => "border-left-color",
                },
            ]
        })
        .collect();
    match name {
        "padding" => Some(vec![
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ]),
        "margin" => Some(vec![
            "margin-top",
            "margin-right",
            "margin-bottom",
            "margin-left",
        ]),
        "inset" => Some(vec!["top", "right", "bottom", "left"]),
        "padding-inline" => Some(vec!["padding-inline-start", "padding-inline-end"]),
        "padding-block" => Some(vec!["padding-block-start", "padding-block-end"]),
        "margin-inline" => Some(vec!["margin-inline-start", "margin-inline-end"]),
        "margin-block" => Some(vec!["margin-block-start", "margin-block-end"]),
        "inset-inline" => Some(vec!["inset-inline-start", "inset-inline-end"]),
        "inset-block" => Some(vec!["inset-block-start", "inset-block-end"]),
        "gap" | "grid-gap" => Some(vec!["row-gap", "column-gap"]),
        "columns" => Some(vec!["column-width", "column-count"]),
        "text-wrap" => Some(vec!["text-wrap-mode", "text-wrap-style"]),
        "page-break-inside" | "-webkit-column-break-inside" => Some(vec!["break-inside"]),
        "list-style" => Some(vec![
            "list-style-type",
            "list-style-position",
            "list-style-image",
        ]),
        "container" => Some(vec!["container-name", "container-type"]),
        "overflow" => Some(vec!["overflow-x", "overflow-y"]),
        // SVG 2 §13.7.2: `marker` sets the three marker longhands to one value.
        "marker" => Some(vec!["marker-start", "marker-mid", "marker-end"]),
        "border-radius" => Some(vec![
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-right-radius",
            "border-bottom-left-radius",
        ]),
        "border-inline-width" => Some(vec!["border-inline-start-width", "border-inline-end-width"]),
        "border-block-width" => Some(vec!["border-block-start-width", "border-block-end-width"]),
        "border-inline-style" => Some(vec!["border-inline-start-style", "border-inline-end-style"]),
        "border-block-style" => Some(vec!["border-block-start-style", "border-block-end-style"]),
        "border-inline-color" => Some(vec!["border-inline-start-color", "border-inline-end-color"]),
        "border-block-color" => Some(vec!["border-block-start-color", "border-block-end-color"]),
        "border-inline-start" => Some(vec![
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
        ]),
        "border-inline-end" => Some(vec![
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ]),
        "border-block-start" => Some(vec![
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
        ]),
        "border-block-end" => Some(vec![
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ]),
        "border-inline" => Some(vec![
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ]),
        "border-block" => Some(vec![
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ]),
        "border-width" => Some(vec![
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ]),
        "border-style" => Some(vec![
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ]),
        "border-color" => Some(vec![
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ]),
        // CSS Backgrounds 3 §4.4: `border` also resets every border-image longhand.
        "border" => Some(
            border_sides
                .into_iter()
                .chain(crate::border_image::LONGHANDS.map(|(name, _)| name))
                .collect(),
        ),
        "border-top" => Some(vec![
            "border-top-width",
            "border-top-style",
            "border-top-color",
        ]),
        "border-right" => Some(vec![
            "border-right-width",
            "border-right-style",
            "border-right-color",
        ]),
        "border-bottom" => Some(vec![
            "border-bottom-width",
            "border-bottom-style",
            "border-bottom-color",
        ]),
        "border-left" => Some(vec![
            "border-left-width",
            "border-left-style",
            "border-left-color",
        ]),
        "outline" => Some(vec!["outline-width", "outline-style", "outline-color"]),
        "flex" => Some(vec!["flex-grow", "flex-shrink", "flex-basis"]),
        "flex-flow" => Some(vec!["flex-direction", "flex-wrap"]),
        "place-items" => Some(vec!["align-items", "justify-items"]),
        "place-self" => Some(vec!["align-self", "justify-self"]),
        "place-content" => Some(vec!["align-content", "justify-content"]),
        "font" => Some(vec![
            "font-style",
            "font-variant-caps",
            "font-weight",
            "font-width",
            "font-size",
            "line-height",
            "font-family",
            "font-feature-settings",
            "font-kerning",
            "font-language-override",
            "font-optical-sizing",
            "font-size-adjust",
            "font-variant-alternates",
            "font-variant-east-asian",
            "font-variant-emoji",
            "font-variant-ligatures",
            "font-variant-numeric",
            "font-variant-position",
            "font-variation-settings",
        ]),
        "font-variant" => Some(vec![
            "font-variant-ligatures",
            "font-variant-caps",
            "font-variant-alternates",
            "font-variant-numeric",
            "font-variant-east-asian",
            "font-variant-position",
            "font-variant-emoji",
        ]),
        "text-decoration" => Some(vec![
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ]),
        "mask" => Some(crate::mask::LONGHANDS.to_vec()),
        "border-image" => Some(
            crate::border_image::LONGHANDS
                .map(|(name, _)| name)
                .to_vec(),
        ),
        "-webkit-mask-box-image" => {
            Some(crate::mask_border::LONGHANDS.map(|(name, _)| name).to_vec())
        }
        "background" => Some(vec![
            "background-color",
            "background-image",
            "background-position",
            "background-size",
            "background-repeat",
            "background-origin",
            "background-clip",
        ]),
        "grid" => Some(vec![
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
            "grid-auto-flow",
            "grid-auto-columns",
            "grid-auto-rows",
        ]),
        "grid-template" => Some(vec![
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
        ]),
        "grid-column" => Some(vec!["grid-column-start", "grid-column-end"]),
        "grid-row" => Some(vec!["grid-row-start", "grid-row-end"]),
        "grid-area" => Some(vec![
            "grid-row-start",
            "grid-column-start",
            "grid-row-end",
            "grid-column-end",
        ]),
        _ => crate::simple_shorthand::targets(name).map(<[_]>::to_vec),
    }
}

pub(crate) fn color_like(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    if lower == "currentcolor" || crate::value::system_color_keyword(word).is_some() {
        return true;
    }
    if crate::value::color(word).is_some() {
        return true;
    }
    for prefix in [
        "rgb(",
        "rgba(",
        "hsl(",
        "hsla(",
        "hwb(",
        "lab(",
        "lch(",
        "oklab(",
        "oklch(",
        "color(",
        "color-mix(",
        "contrast-color(",
        "device-cmyk(",
        "light-dark(",
    ] {
        if lower.starts_with(prefix) && lower.ends_with(')') && lower.len() > prefix.len() {
            return true;
        }
    }
    false
}

pub(crate) struct BorderParts<'a> {
    pub(crate) width: Option<&'a str>,
    pub(crate) style: Option<&'a str>,
    pub(crate) color: Option<&'a str>,
}

pub(crate) fn parse_border_parts(raw: &str) -> Option<BorderParts<'_>> {
    let mut out = BorderParts {
        width: None,
        style: None,
        color: None,
    };
    let words = css_words(raw);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "none"
                | "hidden"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ) {
            if out.style.replace(word).is_some() {
                return None;
            }
        } else if crate::value::border_width_keyword_px(&lower).is_some()
            || crate::value::length(word).is_some()
        {
            if out.width.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) {
            if out.color.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(out)
}

struct OutlineParts<'a> {
    width: Option<&'a str>,
    style: Option<&'a str>,
    color: Option<&'a str>,
}

/// CSS Basic User Interface 4 §3.1: `<'outline-width'> || <'outline-style'> ||
/// <'outline-color'>`. The shorthand deliberately does not write `outline-offset`.
/// `auto` is ambiguous between the style and the color: a lone `auto`, or `auto` with
/// a width but no explicit color, sets both outline-style and outline-color; `auto`
/// with an explicit color sets only the style. `auto` together with an explicit line
/// style cannot mean anything and the declaration is invalid, matching the reference
/// engine.
fn parse_outline_parts(raw: &str) -> Option<OutlineParts<'_>> {
    let mut width = None;
    let mut style = None;
    let mut color = None;
    let mut auto = None;
    let words = css_words(raw);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        if lower == "auto" {
            if auto.replace(word).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "none"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ) {
            if style.replace(word).is_some() {
                return None;
            }
        } else if crate::value::border_width_keyword_px(&lower).is_some()
            || crate::value::length(word).is_some()
        {
            if width.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) || lower == "-webkit-focus-ring-color" {
            if color.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    if let Some(auto_word) = auto {
        if style.is_some() {
            return None;
        }
        style = Some(auto_word);
        if color.is_none() {
            color = Some(auto_word);
        }
    }
    Some(OutlineParts {
        width,
        style,
        color,
    })
}

fn flex_basis_word(word: &str) -> bool {
    let css_dimension = word
        .strip_suffix('%')
        .unwrap_or(word)
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .parse::<f64>()
        .is_ok();
    matches!(
        word.to_ascii_lowercase().as_str(),
        "auto" | "content" | "min-content" | "max-content" | "fit-content"
    ) || crate::value::length(word).is_some()
        || css_dimension
        || word.starts_with("calc(")
        || word.starts_with("clamp(")
        || word.starts_with("min(")
        || word.starts_with("max(")
}

fn parse_flex(raw: &str) -> Option<[&str; 3]> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(["0", "0", "auto"]);
    }
    let words = css_words(trimmed);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    let mut grow = None;
    let mut shrink = None;
    let mut basis = None;
    for word in words {
        if word.parse::<f64>().is_ok() {
            // CSS Flexbox 1 §7.1.1: a unitless zero is a flex factor unless two flex
            // factors already precede it; only then can it be the zero length basis.
            let zero_basis = word.parse::<f64>().ok() == Some(0.0)
                && grow.is_some()
                && shrink.is_some()
                && basis.is_none();
            if zero_basis {
                basis = Some(word);
            } else if grow.is_none() {
                grow = Some(word);
            } else if shrink.is_none() {
                shrink = Some(word);
            } else {
                return None;
            }
        } else if flex_basis_word(word) && basis.is_none() {
            basis = Some(word);
        } else {
            return None;
        }
    }
    if grow.is_none() && basis.is_none() {
        return None;
    }
    Some([
        grow.unwrap_or("1"),
        shrink.unwrap_or("1"),
        basis.unwrap_or("0%"),
    ])
}

fn font_size_word(word: &str) -> bool {
    let lower = word.split('/').next().unwrap_or(word).to_ascii_lowercase();
    crate::value::length(&lower).is_some()
        || matches!(
            lower.as_str(),
            "xx-small"
                | "x-small"
                | "small"
                | "medium"
                | "large"
                | "x-large"
                | "xx-large"
                | "xxx-large"
                | "smaller"
                | "larger"
        )
}

fn parse_font(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.len() < 2 {
        return None;
    }
    if matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "caption" | "icon" | "menu" | "message-box" | "small-caption" | "status-bar"
    ) {
        return None;
    }
    let mut style: Option<String> = None;
    let mut variant_caps: Option<&str> = None;
    let mut weight: Option<&str> = None;
    let mut width: Option<&str> = None;
    let mut size_index = None;
    let mut index = 0usize;
    while index < words.len() {
        let word = words[index];
        let first = word.split('/').next().unwrap_or(word);
        if font_size_word(first) {
            size_index = Some(index);
            break;
        }
        let lower = word.to_ascii_lowercase();
        match lower.as_str() {
            "italic" | "oblique" => {
                if style.is_some() {
                    return None;
                }
                let mut parsed_style = lower.clone();
                if lower == "oblique"
                    && let Some(angle) = words.get(index + 1)
                    && let Some(degrees) = angle
                        .strip_suffix("deg")
                        .and_then(|number| number.parse::<f64>().ok())
                    && degrees.is_finite()
                    && (-90.0..=90.0).contains(&degrees)
                {
                    parsed_style.push(' ');
                    parsed_style.push_str(angle);
                    index += 1;
                }
                style = Some(parsed_style);
            }
            "small-caps" => {
                if variant_caps.replace(word).is_some() {
                    return None;
                }
            }
            "ultra-condensed" | "extra-condensed" | "condensed" | "semi-condensed"
            | "semi-expanded" | "expanded" | "extra-expanded" | "ultra-expanded" => {
                if width.replace(word).is_some() {
                    return None;
                }
            }
            "normal" => {
                // `normal` is legal for several optional prefix longhands. All of those
                // initial values are `normal`, so the shorthand need not disambiguate it.
            }
            _ if matches!(lower.as_str(), "bold" | "bolder" | "lighter")
                || word
                    .parse::<f64>()
                    .is_ok_and(|number| number.is_finite() && (1.0..=1000.0).contains(&number)) =>
            {
                if weight.replace(word).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
        index += 1;
    }
    let size_index = size_index?;
    if size_index + 1 >= words.len() {
        return None;
    }
    let size_word = words[size_index];
    let (size, mut line_height) = if let Some((size, line)) = size_word.split_once('/') {
        if line.is_empty() || line.contains('/') {
            return None;
        }
        (size, Some(line.to_owned()))
    } else {
        (size_word, None)
    };
    if !font_size_word(size) {
        return None;
    }
    let mut family_start = size_index + 1;
    if line_height.is_none() && words.get(family_start) == Some(&"/") {
        line_height = words.get(family_start + 1).map(|v| (*v).to_owned());
        family_start += 2;
    }
    if family_start >= words.len() || line_height.as_deref() == Some("") {
        return None;
    }
    let family = words[family_start..].join(" ");
    if family.is_empty() || family.ends_with(',') {
        return None;
    }
    let mut out = vec![
        ("font-style", style.unwrap_or_else(|| "normal".to_owned())),
        (
            "font-variant-caps",
            variant_caps.unwrap_or("normal").to_owned(),
        ),
        ("font-weight", weight.unwrap_or("normal").to_owned()),
        ("font-width", width.unwrap_or("normal").to_owned()),
        ("font-size", size.to_owned()),
        (
            "line-height",
            line_height.unwrap_or_else(|| "normal".into()),
        ),
        ("font-family", family),
    ];
    out.sort_by_key(|(name, _)| *name);
    Some(out)
}

fn font_variant_token_category(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    if [
        "common-ligatures",
        "no-common-ligatures",
        "discretionary-ligatures",
        "no-discretionary-ligatures",
        "historical-ligatures",
        "no-historical-ligatures",
        "contextual",
        "no-contextual",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-ligatures");
    }
    if [
        "small-caps",
        "all-small-caps",
        "petite-caps",
        "all-petite-caps",
        "unicase",
        "titling-caps",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-caps");
    }
    if lower == "historical-forms"
        || [
            "stylistic(",
            "styleset(",
            "character-variant(",
            "swash(",
            "ornaments(",
            "annotation(",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix) && lower.ends_with(')'))
    {
        return Some("font-variant-alternates");
    }
    if [
        "lining-nums",
        "oldstyle-nums",
        "proportional-nums",
        "tabular-nums",
        "diagonal-fractions",
        "stacked-fractions",
        "ordinal",
        "slashed-zero",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-numeric");
    }
    if [
        "jis78",
        "jis83",
        "jis90",
        "jis04",
        "simplified",
        "traditional",
        "full-width",
        "proportional-width",
        "ruby",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-east-asian");
    }
    if matches!(lower.as_str(), "sub" | "super") {
        return Some("font-variant-position");
    }
    if matches!(lower.as_str(), "text" | "emoji" | "unicode") {
        return Some("font-variant-emoji");
    }
    None
}

fn parse_font_variant(raw: &str) -> Option<Vec<(&'static str, String)>> {
    const LONGHANDS: [&str; 7] = [
        "font-variant-ligatures",
        "font-variant-caps",
        "font-variant-alternates",
        "font-variant-numeric",
        "font-variant-east-asian",
        "font-variant-position",
        "font-variant-emoji",
    ];
    let words = css_words(raw.trim());
    if words.is_empty() {
        return None;
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("normal") {
        return Some(
            LONGHANDS
                .iter()
                .map(|property| (*property, "normal".to_owned()))
                .collect(),
        );
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("none") {
        return Some(
            LONGHANDS
                .iter()
                .map(|property| {
                    (
                        *property,
                        if *property == "font-variant-ligatures" {
                            "none".to_owned()
                        } else {
                            "normal".to_owned()
                        },
                    )
                })
                .collect(),
        );
    }
    let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for word in words {
        let category = font_variant_token_category(word)?;
        groups.entry(category).or_default().push(word);
    }
    let mut out = Vec::new();
    for property in LONGHANDS {
        let value = groups
            .get(property)
            .map(|tokens| tokens.join(" "))
            .unwrap_or_else(|| "normal".to_owned());
        if groups.contains_key(property) {
            let parsed = declaration(property, &value)?;
            if matches!(parsed.1, m::StyleValue::Unresolved { .. }) {
                // When one component cannot even be decomposed locally, keep the whole
                // shorthand unresolved instead of accidentally applying only part of it.
                // Valid but font-dependent alternates use the same conservative path.
                return None;
            }
        }
        out.push((property, value));
    }
    Some(out)
}

/// Expand a list marker shorthand to its three component values, including
/// resets for omitted components. Callers handle CSS-wide keywords first.
pub fn parse_list_style(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.is_empty() {
        return None;
    }
    let mut type_ = None::<String>;
    let mut image = None::<String>;
    let mut position = None::<String>;
    let mut none_count = 0usize;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "inside" | "outside") {
            if position.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if lower == "none" {
            none_count += 1;
            if none_count > 2 {
                return None;
            }
        } else if lower.starts_with("url(")
            || lower.starts_with("image(")
            || lower.starts_with("image-set(")
            || lower.starts_with("-webkit-image-set(")
            || lower.contains("gradient(")
        {
            if image.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if (lower.contains('(') && !lower.starts_with("symbols("))
            || type_.replace(word.to_owned()).is_some()
        {
            return None;
        }
    }
    match none_count {
        0 => {}
        1 => {
            if type_.is_some() && image.is_none() {
                image = Some("none".to_owned());
            } else if image.is_some() && type_.is_none() {
                type_ = Some("none".to_owned());
            } else if type_.is_none() && image.is_none() {
                type_ = Some("none".to_owned());
                image = Some("none".to_owned());
            } else {
                return None;
            }
        }
        2 => {
            if type_.is_some() || image.is_some() {
                return None;
            }
            type_ = Some("none".to_owned());
            image = Some("none".to_owned());
        }
        _ => return None,
    }
    Some(vec![
        (
            "list-style-type",
            type_.unwrap_or_else(|| "disc".to_owned()),
        ),
        (
            "list-style-position",
            position.unwrap_or_else(|| "outside".to_owned()),
        ),
        (
            "list-style-image",
            image.unwrap_or_else(|| "none".to_owned()),
        ),
    ])
}

fn text_decoration_thickness_token(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    lower == "auto"
        || lower == "from-font"
        || lower == "hairline"
        || crate::value::border_width_keyword_px(&lower).is_some()
        || crate::value::length(word).is_some()
        || lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
}

fn parse_text_decoration(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.is_empty() || words.len() > 7 {
        return None;
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("none") {
        return Some(vec![
            ("text-decoration-line", "none".into()),
            ("text-decoration-style", "solid".into()),
            ("text-decoration-color", "currentcolor".into()),
            ("text-decoration-thickness", "auto".into()),
        ]);
    }
    let mut line = Vec::new();
    let mut style = None;
    let mut color = None;
    let mut thickness = None;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "spelling-error" | "grammar-error") {
            if !line.is_empty() {
                return None;
            }
            line.push(lower);
        } else if matches!(
            lower.as_str(),
            "underline" | "overline" | "line-through" | "blink"
        ) {
            if line
                .iter()
                .any(|part| matches!(part.as_str(), "spelling-error" | "grammar-error"))
                || line.contains(&lower)
            {
                return None;
            }
            line.push(lower);
        } else if matches!(
            lower.as_str(),
            "solid" | "double" | "dotted" | "dashed" | "wavy"
        ) {
            if style.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) {
            if color.replace(word).is_some() {
                return None;
            }
        } else if text_decoration_thickness_token(word) {
            if thickness.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    if line.len() != 1
        && line
            .iter()
            .any(|part| matches!(part.as_str(), "spelling-error" | "grammar-error"))
    {
        return None;
    }
    if line.len() != 1 {
        line.sort_by_key(|part| {
            ["underline", "overline", "line-through", "blink"]
                .iter()
                .position(|keyword| keyword == part)
                .unwrap_or(usize::MAX)
        });
    }
    let line_value = if line.is_empty() {
        "none".to_owned()
    } else {
        line.join(" ")
    };
    Some(vec![
        ("text-decoration-line", line_value),
        ("text-decoration-style", style.unwrap_or("solid").into()),
        (
            "text-decoration-color",
            color.unwrap_or("currentcolor").into(),
        ),
        (
            "text-decoration-thickness",
            thickness.unwrap_or("auto").into(),
        ),
    ])
}

#[derive(Default)]
struct BackgroundLayer {
    color: Option<String>,
    image: Option<String>,
    position: Vec<String>,
    size: Vec<String>,
    repeat: Vec<String>,
    boxes: Vec<String>,
    attachment: Option<String>,
}

fn parse_background_layer(raw: &str) -> Option<BackgroundLayer> {
    let mut layer = BackgroundLayer::default();
    let mut in_size = false;
    let words = crate::fill::components(raw);
    if words.is_empty() {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        let length = || crate::value::length(word).is_some();
        if word == "/" {
            // A size only follows a position.
            if in_size || layer.position.is_empty() {
                return None;
            }
            in_size = true;
        } else if in_size
            && layer.size.len() < 2
            && (length() || matches!(lower.as_str(), "auto" | "cover" | "contain"))
        {
            layer.size.push(word.to_owned());
        } else if color_like(word) {
            if layer.color.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if lower == "none" || lower.starts_with("url(") || lower.contains("gradient(") {
            if layer.image.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "repeat" | "no-repeat" | "repeat-x" | "repeat-y" | "space" | "round"
        ) {
            layer.repeat.push(word.to_owned());
        } else if matches!(
            lower.as_str(),
            "border-box" | "padding-box" | "content-box" | "text"
        ) {
            layer.boxes.push(word.to_owned());
        } else if matches!(lower.as_str(), "scroll" | "fixed" | "local") {
            if layer.attachment.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if !in_size
            && (length()
                || matches!(
                    lower.as_str(),
                    "left" | "right" | "top" | "bottom" | "center"
                ))
        {
            layer.position.push(word.to_owned());
        } else {
            return None;
        }
    }
    let complete = !(in_size && layer.size.is_empty())
        && layer.position.len() <= 4
        && layer.repeat.len() <= 2
        && layer.boxes.len() <= 2;
    complete.then_some(layer)
}

/// The longhands of `background`, one comma-separated entry per layer. A longhand no layer
/// writes is left out, so the caller can reset it.
fn parse_background(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let parts = crate::evaluation::split_top_level(raw.trim(), ',')?;
    let mut layers = parts
        .into_iter()
        .map(parse_background_layer)
        .collect::<Option<Vec<_>>>()?;
    // Only the bottom layer takes a colour.
    let color = layers.last_mut()?.color.take();
    if layers.iter().any(|layer| layer.color.is_some()) {
        return None;
    }
    let mut out = Vec::new();
    if let Some(color) = color {
        out.push(("background-color", color));
    }
    let mut push = |property: &'static str,
                    initial: &str,
                    read: &dyn Fn(&BackgroundLayer) -> Option<String>| {
        let values = layers.iter().map(read).collect::<Vec<_>>();
        if values.iter().any(Option::is_some) {
            let values = values
                .into_iter()
                .map(|value| value.unwrap_or_else(|| initial.to_owned()))
                .collect::<Vec<_>>();
            out.push((property, values.join(", ")));
        }
    };
    let joined = |words: &[String]| (!words.is_empty()).then(|| words.join(" "));
    push("background-image", "none", &|layer| layer.image.clone());
    push("background-position", "0% 0%", &|layer| {
        joined(&layer.position)
    });
    push("background-size", "auto", &|layer| joined(&layer.size));
    push("background-repeat", "repeat", &|layer| {
        joined(&layer.repeat)
    });
    // One box sets both areas; two are the origin and then the clip.
    push("background-origin", "padding-box", &|layer| {
        layer.boxes.first().cloned()
    });
    push("background-clip", "border-box", &|layer| {
        layer.boxes.last().cloned()
    });
    push("background-attachment", "scroll", &|layer| {
        layer.attachment.clone()
    });
    Some(out)
}

#[derive(Default)]
pub struct BackgroundInput<'a> {
    shorthand: Option<Cow<'a, str>>,
    image: Option<Cow<'a, str>>,
    size: Option<Cow<'a, str>>,
    position: Option<Cow<'a, str>>,
    position_x: Option<Cow<'a, str>>,
    position_y: Option<Cow<'a, str>>,
    repeat: Option<Cow<'a, str>>,
    origin: Option<Cow<'a, str>>,
    clip: Option<Cow<'a, str>>,
    // Not part of the `background` shorthand (Compositing and Blending 1 §3.2).
    blend_mode: Option<Cow<'a, str>>,
}

impl<'a> BackgroundInput<'a> {
    pub fn push(&mut self, css_property: &str, raw: &'a str) -> bool {
        let (name, legacy) = crate::legacy::standard_declaration(css_property, raw);
        let raw = match legacy {
            LegacyValue::Standard(value) => value,
            // Neither text is a value of the standard grammar, so the layers stay unresolved.
            LegacyValue::Unsupported(_) | LegacyValue::Invalid => Cow::Borrowed(raw),
        };
        match name {
            "background" => {
                self.shorthand = Some(raw);
                self.image = None;
                self.size = None;
                self.position = None;
                self.position_x = None;
                self.position_y = None;
                self.repeat = None;
                self.origin = None;
                self.clip = None;
            }
            "background-image" => self.image = Some(raw),
            "background-size" => self.size = Some(raw),
            "background-position" => {
                self.position = Some(raw);
                self.position_x = None;
                self.position_y = None;
            }
            "background-position-x" => self.position_x = Some(raw),
            "background-position-y" => self.position_y = Some(raw),
            "background-repeat" => self.repeat = Some(raw),
            "background-origin" => self.origin = Some(raw),
            "background-clip" => self.clip = Some(raw),
            "background-blend-mode" => self.blend_mode = Some(raw),
            _ => return false,
        }
        true
    }

    pub fn present(&self) -> bool {
        self.shorthand.is_some()
            || self.image.is_some()
            || self.size.is_some()
            || self.position.is_some()
            || self.position_x.is_some()
            || self.position_y.is_some()
            || self.repeat.is_some()
            || self.origin.is_some()
            || self.clip.is_some()
            || self.blend_mode.is_some()
    }
}

/// The reason of an inline background value whose block declares layer longhands but no
/// image: the stylesheet still supplies the image layers and the undeclared longhands.
pub const BACKGROUND_INLINE_PENDING: &str =
    "inline background longhands compose with the stylesheet background layers";

impl BackgroundInput<'_> {
    /// The declared layer longhands as `name: value` text, in a fixed order.
    fn geometry_text(&self) -> String {
        [
            ("background-size", &self.size),
            ("background-position", &self.position),
            ("background-position-x", &self.position_x),
            ("background-position-y", &self.position_y),
            ("background-repeat", &self.repeat),
            ("background-origin", &self.origin),
            ("background-clip", &self.clip),
            ("background-blend-mode", &self.blend_mode),
        ]
        .iter()
        .filter_map(|(name, value)| value.as_deref().map(|value| format!("{name}: {value}")))
        .collect::<Vec<_>>()
        .join("; ")
    }
}

pub fn background_input_property(css_property: &str) -> bool {
    matches!(
        crate::properties::canonical_property_name(css_property),
        "background"
            | "background-image"
            | "background-size"
            | "background-position"
            | "background-position-x"
            | "background-position-y"
            | "background-repeat"
            | "background-origin"
            | "background-clip"
            | "background-blend-mode"
    )
}

pub fn background_composed_model_property(property: m::StyleProperty) -> bool {
    matches!(
        property,
        m::StyleProperty::FillLayers
            | m::StyleProperty::DotRadius
            | m::StyleProperty::DotColor
            | m::StyleProperty::TileWidth
            | m::StyleProperty::TileHeight
    )
}

fn unresolved_background(text: &str, reason: impl Into<String>) -> m::StyleValue {
    m::StyleValue::Unresolved {
        text: text.into(),
        reason: reason.into(),
        refinement: None,
    }
}

pub fn compose_background(input: &BackgroundInput<'_>) -> Vec<(m::StyleProperty, m::StyleValue)> {
    use m::StyleProperty as P;
    let mut image = None;
    let mut size = None;
    let mut position = None;
    let mut repeat = None;
    let mut origin = None;
    let mut clip = None;
    let mut shorthand_error = None;
    if let Some(raw) = input.shorthand.as_deref() {
        if let Some(parts) = parse_background(raw) {
            image = Some("none".to_owned());
            size = Some("auto".to_owned());
            position = Some("0% 0%".to_owned());
            repeat = Some("repeat".to_owned());
            origin = Some("padding-box".to_owned());
            clip = Some("border-box".to_owned());
            for (property, value) in parts {
                match property {
                    "background-image" => image = Some(value),
                    "background-size" => size = Some(value),
                    "background-position" => position = Some(value),
                    "background-repeat" => repeat = Some(value),
                    "background-origin" => origin = Some(value),
                    "background-clip" => clip = Some(value),
                    _ => {}
                }
            }
        } else {
            shorthand_error = Some(unresolved_background(
                raw,
                "Cannot decompose CSS shorthand locally",
            ));
        }
    }
    if let Some(raw) = input.image.as_deref() {
        image = Some(raw.to_owned());
    }
    if let Some(raw) = input.size.as_deref() {
        size = Some(raw.to_owned());
    }
    if let Some(raw) = input.position.as_deref() {
        position = Some(raw.to_owned());
    }
    if let Some(raw) = input.repeat.as_deref() {
        repeat = Some(raw.to_owned());
    }
    if let Some(raw) = input.origin.as_deref() {
        origin = Some(raw.to_owned());
    }
    if let Some(raw) = input.clip.as_deref() {
        clip = Some(raw.to_owned());
    }

    let mut out = Vec::new();
    if let Some(error) = shorthand_error {
        out.push((P::FillLayers, error.clone()));
        out.push((P::DotRadius, error.clone()));
        out.push((P::DotColor, error.clone()));
        out.push((P::TileWidth, error.clone()));
        out.push((P::TileHeight, error));
        return out;
    }

    let mut dot_layers = None;
    if let Some(raw) = image.as_deref() {
        match crate::fill::parse_layers(raw) {
            Some(layers) => {
                dot_layers = Some(layers);
                let geometry = crate::fill::LayerGeometry {
                    size: size.as_deref(),
                    position: position.as_deref(),
                    position_x: input.position_x.as_deref(),
                    position_y: input.position_y.as_deref(),
                    repeat: repeat.as_deref(),
                    origin: origin.as_deref(),
                    clip: clip.as_deref(),
                    blend_mode: input.blend_mode.as_deref(),
                };
                match crate::fill::compose_layers(raw, geometry) {
                    Ok(layers) => out.push((P::FillLayers, m::StyleValue::FillLayers { layers })),
                    Err(error) => {
                        let css_property = error.css_property();
                        let raw_value = match error {
                            crate::fill::FillCompositionError::Image => raw,
                            crate::fill::FillCompositionError::Size => {
                                size.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Position => {
                                position.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Repeat => {
                                repeat.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Origin => {
                                origin.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Clip => {
                                clip.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::BlendMode => {
                                input.blend_mode.as_deref().unwrap_or_default()
                            }
                        };
                        let reason =
                            format!("{css_property} requires unsupported layered-fill evaluation");
                        out.push((
                            P::FillLayers,
                            unresolved_background(&format!("{css_property}: {raw_value}"), reason),
                        ));
                    }
                }
            }
            None => {
                let reason = "background-image requires unsupported layered-fill evaluation";
                let error = unresolved_background(raw, reason);
                out.push((P::FillLayers, error.clone()));
                out.push((P::DotRadius, error.clone()));
                out.push((P::DotColor, error));
            }
        }
    }
    if image.is_none() {
        let text = input.geometry_text();
        if !text.is_empty() {
            out.push((
                P::FillLayers,
                unresolved_background(&text, BACKGROUND_INLINE_PENDING),
            ));
        }
    }
    if let Some(layers) = dot_layers.as_deref() {
        for property in [P::DotRadius, P::DotColor] {
            match crate::fill::scalar_from_layers(property, layers) {
                Some(Some(value)) => out.push((property, value)),
                Some(None) => {}
                None => out.push((
                    property,
                    unresolved_background(
                        image.as_deref().unwrap_or_default(),
                        "background-image requires unsupported layered-fill evaluation",
                    ),
                )),
            }
        }
    }
    if let Some(raw) = size.as_deref() {
        for property in [P::TileWidth, P::TileHeight] {
            let scalar = if matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "initial" | "unset" | "revert" | "revert-layer"
            ) {
                Some(None)
            } else {
                crate::fill::size_scalar_text(property, raw)
            };
            match scalar {
                Some(Some(value)) => out.push((property, value)),
                Some(None) => {}
                None => out.push((
                    property,
                    unresolved_background(
                        &format!("background-size: {raw}"),
                        "background-size requires unsupported layered-fill evaluation",
                    ),
                )),
            }
        }
    }
    out
}

/// Every property the declaration writes, with no value proven for any of them.
fn unresolved_declaration(
    name: &str,
    text: &str,
    reason: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let targets = shorthand_targets(name).unwrap_or_else(|| vec![name]);
    m::BuiltCssDeclaration {
        css_property: name.into(),
        important,
        longhands: targets
            .into_iter()
            .map(|css_property| m::BuiltCssLonghand {
                css_property: css_property.into(),
                value: raw_unresolved(text, reason),
            })
            .collect(),
        omitted_longhand_resets: Vec::new(),
        from,
    }
}

pub fn expand_declaration(
    name: &str,
    value: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let (name, legacy) = crate::legacy::standard_declaration(name, value);
    let value = match &legacy {
        LegacyValue::Standard(value) => value.as_ref(),
        LegacyValue::Unsupported(reason) => {
            return unresolved_declaration(name, value, reason, important, from);
        }
        LegacyValue::Invalid => {
            return unresolved_declaration(
                name,
                value,
                "Invalid value for a legacy CSS property",
                important,
                from,
            );
        }
    };
    // An empty value never matches a standard property's grammar, so the declaration is
    // invalid at parse time (CSS Syntax 3 §5.4.6, CSS Cascade 4 §3). Keep the evidence
    // as unresolved with the declaration text, never as an empty value.
    if !name.starts_with("--") && value.trim().is_empty() {
        let text = if from.text.trim().is_empty() {
            format!("{name}:")
        } else {
            from.text.clone()
        };
        return unresolved_declaration(
            name,
            &text,
            "Empty CSS declaration value is invalid",
            important,
            from,
        );
    }
    let mut longhands = Vec::new();
    let mut resets = Vec::new();
    let sides = ["top", "right", "bottom", "left"];
    let push_shorthand_failure = |longhands: &mut Vec<_>, properties: &[String]| {
        for property in properties {
            longhands.push(m::BuiltCssLonghand {
                css_property: property.clone(),
                value: raw_unresolved(value, "Cannot decompose CSS shorthand locally"),
            });
        }
    };
    if let Some(targets) = shorthand_targets(name) {
        // `font` resets `font-size-adjust` and `font-language-override` per CSS Fonts 4
        // §3.1, but no part of the pipeline can consume those properties at any value:
        // emitting their undecomposed entries only falsely degraded every element whose
        // font shorthand cannot be expanded locally. A direct author declaration still
        // surfaces through the ordinary unmodeled-evidence path.
        let consumable = |property: &str| {
            name != "font" || !matches!(property, "font-size-adjust" | "font-language-override")
        };
        let opaque = css_wide_keyword(value).is_none() && value.contains("var(");
        if let Some(keyword) = css_wide_keyword(value) {
            for property in targets.iter().copied().filter(|p| consumable(p)) {
                longhands.push(longhand(property, keyword));
            }
            return m::BuiltCssDeclaration {
                css_property: name.into(),
                important,
                longhands,
                omitted_longhand_resets: resets,
                from,
            };
        }
        if opaque && !fixed_shape_var_shorthand(name, value) {
            let reason =
                "CSS custom property substitution is required before shorthand decomposition";
            // CSS Backgrounds 3 §4.4: whatever the variable holds, `border` resets the border
            // image. A lone `var()` can still become a CSS-wide keyword, which would not.
            let resets_border_image = name == "border" && css_words(value).len() > 1;
            for property in targets.iter().copied().filter(|p| consumable(p)) {
                if resets_border_image
                    && let Some((_, initial)) = crate::border_image::LONGHANDS
                        .iter()
                        .find(|(longhand, _)| *longhand == property)
                {
                    resets.push(longhand(property, initial));
                    continue;
                }
                longhands.push(m::BuiltCssLonghand {
                    css_property: property.into(),
                    value: raw_unresolved(value, reason),
                });
            }
            return m::BuiltCssDeclaration {
                css_property: name.into(),
                important,
                longhands,
                omitted_longhand_resets: resets,
                from,
            };
        }
    }
    match name {
        "padding" | "margin" | "inset" => {
            if let Some(values) = four_sides(value) {
                for (index, side) in sides.iter().enumerate() {
                    let property = match name {
                        "inset" => side.to_string(),
                        _ => format!("{name}-{side}"),
                    };
                    longhands.push(longhand(&property, values[index]));
                }
            } else {
                let properties: Vec<String> = sides
                    .iter()
                    .map(|side| {
                        if name == "inset" {
                            side.to_string()
                        } else {
                            format!("{name}-{side}")
                        }
                    })
                    .collect();
                push_shorthand_failure(&mut longhands, &properties);
            }
        }
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block" | "inset-inline"
        | "inset-block" => {
            let words = css_words(value);
            let logical = if name.contains("inline") {
                ["inline-start", "inline-end"]
            } else if name.starts_with("inset") {
                ["block-start", "block-end"]
            } else {
                ["top", "bottom"]
            };
            let base = if name.starts_with("padding") {
                "padding"
            } else if name.starts_with("margin") {
                "margin"
            } else {
                "inset"
            };
            for (index, part) in logical.iter().enumerate() {
                let property = format!("{base}-{part}");
                let token = words
                    .get(index)
                    .copied()
                    .or_else(|| words.first().copied())
                    .unwrap_or(value);
                longhands.push(longhand(&property, token));
            }
        }
        "grid-template" => match crate::value::grid_template_shorthand(value) {
            Ok(parts) => {
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-columns".into(),
                    value: parts.columns,
                });
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-rows".into(),
                    value: parts.rows,
                });
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-areas".into(),
                    value: parts.areas,
                });
            }
            Err(reason) => {
                for property in [
                    "grid-template-columns",
                    "grid-template-rows",
                    "grid-template-areas",
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: raw_unresolved(value, reason),
                    });
                }
            }
        },
        "grid" => match crate::value::grid_shorthand(value) {
            Ok(parts) => {
                for (property, typed) in [
                    ("grid-template-columns", parts.columns),
                    ("grid-template-rows", parts.rows),
                    ("grid-template-areas", parts.areas),
                    ("grid-auto-flow", parts.auto_flow),
                    ("grid-auto-columns", parts.auto_columns),
                    ("grid-auto-rows", parts.auto_rows),
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed,
                    });
                }
            }
            Err(reason) => {
                for property in [
                    "grid-template-columns",
                    "grid-template-rows",
                    "grid-template-areas",
                    "grid-auto-flow",
                    "grid-auto-columns",
                    "grid-auto-rows",
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: raw_unresolved(value, reason),
                    });
                }
            }
        },
        "grid-column" | "grid-row" => {
            let (start_property, end_property) = if matches!(name, "grid-column") {
                ("grid-column-start", "grid-column-end")
            } else {
                ("grid-row-start", "grid-row-end")
            };
            if let Some([start, end]) = crate::value::grid_line_pair(value) {
                longhands.push(longhand(start_property, start));
                longhands.push(longhand(end_property, end));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[start_property.into(), end_property.into()],
                );
            }
        }
        "grid-area" => {
            if let Some(lines) = crate::value::grid_area_lines(value) {
                for (property, token) in [
                    ("grid-row-start", lines[0]),
                    ("grid-column-start", lines[1]),
                    ("grid-row-end", lines[2]),
                    ("grid-column-end", lines[3]),
                ] {
                    longhands.push(longhand(property, token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "grid-row-start".into(),
                        "grid-column-start".into(),
                        "grid-row-end".into(),
                        "grid-column-end".into(),
                    ],
                );
            }
        }
        "columns" => {
            if let Some(parts) = crate::value::columns_shorthand(name, value) {
                for (property, typed) in parts {
                    let css = css_property(property).unwrap_or("column-width");
                    longhands.push(m::BuiltCssLonghand {
                        css_property: css.into(),
                        value: typed,
                    });
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["column-width".into(), "column-count".into()],
                );
            }
        }
        // CSS Fragmentation 3 §3.4: `page-break-inside` is a legacy shorthand of
        // `break-inside` that accepts only `auto | avoid`; engines parse
        // `-webkit-column-break-inside` with the same grammar. Any other value is not a
        // `break-inside` value of this declaration, so it never becomes one.
        "page-break-inside" | "-webkit-column-break-inside" => {
            let keyword = value.trim().to_ascii_lowercase();
            if matches!(keyword.as_str(), "auto" | "avoid") {
                longhands.push(longhand("break-inside", &keyword));
            } else {
                longhands.push(m::BuiltCssLonghand {
                    css_property: "break-inside".into(),
                    value: raw_unresolved(
                        value,
                        "A legacy break-inside shorthand accepts only auto | avoid",
                    ),
                });
            }
        }
        "gap" | "grid-gap" => {
            let words = css_words(value);
            if (1..=2).contains(&words.len()) {
                let row = words[0];
                let column = words.get(1).copied().unwrap_or(row);
                longhands.push(longhand("row-gap", row));
                longhands.push(longhand("column-gap", column));
            } else {
                push_shorthand_failure(&mut longhands, &["row-gap".into(), "column-gap".into()]);
            }
        }
        "marker" => {
            for property in ["marker-start", "marker-mid", "marker-end"] {
                longhands.push(longhand(property, value.trim()));
            }
        }
        "overflow" => {
            let words = css_words(value);
            if (1..=2).contains(&words.len()) {
                let x = words[0];
                let y = words.get(1).copied().unwrap_or(x);
                longhands.push(longhand("overflow-x", x));
                longhands.push(longhand("overflow-y", y));
            } else {
                push_shorthand_failure(&mut longhands, &["overflow-x".into(), "overflow-y".into()]);
            }
        }
        "border-radius" => {
            if let Some(values) = four_sides(value.split('/').next().unwrap_or(value).trim()) {
                for (index, corner) in ["top-left", "top-right", "bottom-right", "bottom-left"]
                    .iter()
                    .enumerate()
                {
                    longhands.push(longhand(&format!("border-{corner}-radius"), values[index]));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "border-top-left-radius".into(),
                        "border-top-right-radius".into(),
                        "border-bottom-right-radius".into(),
                        "border-bottom-left-radius".into(),
                    ],
                );
            }
        }
        "border-width" | "border-style" | "border-color" => {
            if let Some(values) = four_sides(value) {
                let part = name.strip_prefix("border-").unwrap_or(name);
                longhands.push(longhand(name, value));
                for (index, side) in sides.iter().enumerate() {
                    longhands.push(longhand(&format!("border-{side}-{part}"), values[index]));
                }
            } else {
                longhands.push(longhand(name, value));
            }
        }
        name if name == "border"
            || matches!(
                name,
                "border-top" | "border-right" | "border-bottom" | "border-left"
            ) =>
        {
            let parts = parse_border_parts(value);
            let Some(parts) = parts else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let (width, style, color) = (parts.width, parts.style, parts.color);
            let side = if name == "border" {
                None
            } else {
                name.strip_prefix("border-").map(str::to_owned)
            };
            let target_sides: Vec<String> = side.map_or_else(
                || sides.iter().map(|s| s.to_string()).collect(),
                |s| vec![s],
            );
            let explicit = [
                ("width", width, "medium"),
                ("style", style, "none"),
                ("color", color, "currentcolor"),
            ];
            for side in target_sides {
                for (part, found, initial) in explicit {
                    let property = format!("border-{side}-{part}");
                    if let Some(token) = found {
                        longhands.push(longhand(&property, token));
                    } else {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property,
                            value: typed_value(part, initial),
                        });
                    }
                }
            }
            if name == "border" {
                for (property, initial) in crate::border_image::LONGHANDS {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            }
        }
        name if matches!(
            name,
            "border-inline-width"
                | "border-block-width"
                | "border-inline-style"
                | "border-block-style"
                | "border-inline-color"
                | "border-block-color"
        ) =>
        {
            let axis = if name.contains("-inline-") {
                "inline"
            } else {
                "block"
            };
            let part = name.rsplit('-').next().unwrap_or(name);
            let valid = |word: &str| {
                let lower = word.to_ascii_lowercase();
                match part {
                    "width" => {
                        crate::value::border_width_keyword_px(&lower).is_some()
                            || crate::value::length(word).is_some()
                    }
                    "style" => matches!(
                        lower.as_str(),
                        "none"
                            | "hidden"
                            | "dotted"
                            | "dashed"
                            | "solid"
                            | "double"
                            | "groove"
                            | "ridge"
                            | "inset"
                            | "outset"
                    ),
                    _ => color_like(word),
                }
            };
            let words = css_words(value);
            if (1..=2).contains(&words.len()) && words.iter().all(|word| valid(word)) {
                let start = words[0];
                let end = words.get(1).copied().unwrap_or(start);
                longhands.push(longhand(&format!("border-{axis}-start-{part}"), start));
                longhands.push(longhand(&format!("border-{axis}-end-{part}"), end));
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
            }
        }
        name if matches!(
            name,
            "border-inline-start"
                | "border-inline-end"
                | "border-block-start"
                | "border-block-end"
                | "border-inline"
                | "border-block"
        ) =>
        {
            let parts = parse_border_parts(value);
            let Some(parts) = parts else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let target_sides: Vec<&str> = match name {
                "border-inline-start" => vec!["inline-start"],
                "border-inline-end" => vec!["inline-end"],
                "border-block-start" => vec!["block-start"],
                "border-block-end" => vec!["block-end"],
                "border-inline" => vec!["inline-start", "inline-end"],
                _ => vec!["block-start", "block-end"],
            };
            let explicit = [
                ("width", parts.width, "medium"),
                ("style", parts.style, "none"),
                ("color", parts.color, "currentcolor"),
            ];
            for side in target_sides {
                for (part, found, initial) in explicit {
                    let property = format!("border-{side}-{part}");
                    if let Some(token) = found {
                        longhands.push(longhand(&property, token));
                    } else {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property,
                            value: typed_value(part, initial),
                        });
                    }
                }
            }
        }
        "outline" => {
            let targets = ["outline-width", "outline-style", "outline-color"];
            let Some(parts) = parse_outline_parts(value) else {
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let explicit = [
                ("outline-width", parts.width, "medium"),
                ("outline-style", parts.style, "none"),
                ("outline-color", parts.color, "auto"),
            ];
            for (property, found, initial) in explicit {
                if let Some(token) = found {
                    longhands.push(longhand(property, token));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            }
        }
        "flex" => {
            if let Some([grow, shrink, basis]) = parse_flex(value) {
                longhands.push(longhand("flex-grow", grow));
                longhands.push(longhand("flex-shrink", shrink));
                longhands.push(longhand("flex-basis", basis));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "flex-grow".into(),
                        "flex-shrink".into(),
                        "flex-basis".into(),
                    ],
                );
            }
        }
        "flex-flow" => {
            if let Some((direction, wrap)) = crate::value::flex_flow(value) {
                if let Some(v) = direction {
                    longhands.push(longhand("flex-direction", v));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "flex-direction".into(),
                        value: typed_value("flex-direction", "row"),
                    });
                }
                if let Some(v) = wrap {
                    longhands.push(longhand("flex-wrap", v));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "flex-wrap".into(),
                        value: typed_value("flex-wrap", "nowrap"),
                    });
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["flex-direction".into(), "flex-wrap".into()],
                );
            }
        }
        "place-items" | "place-self" | "place-content" => {
            let (first, second) = match name {
                "place-items" => ("align-items", "justify-items"),
                "place-self" => ("align-self", "justify-self"),
                _ => ("align-content", "justify-content"),
            };
            let words = css_words(value);
            let parsed: Option<(&str, &str)> = match words.as_slice() {
                [one] => Some((*one, *one)),
                [first_value, second_value] => Some((*first_value, *second_value)),
                _ => None,
            }
            .filter(|(first_value, second_value)| {
                crate::value::alignment_keyword(first, first_value).is_some()
                    && crate::value::alignment_keyword(second, second_value).is_some()
            });
            if let Some((first_value, second_value)) = parsed {
                longhands.push(longhand(first, first_value));
                longhands.push(longhand(second, second_value));
            } else {
                push_shorthand_failure(&mut longhands, &[first.into(), second.into()]);
            }
        }
        "font-variant" => {
            if let Some(parts) = parse_font_variant(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
            }
        }
        "font" => {
            if let Some(parts) = parse_font(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
                // CSS Fonts 4 §3.1 resets every font sub-property not written by the
                // shorthand. The reset evidence stays for the properties this model
                // consumes; font-size-adjust and font-language-override resets are
                // not emitted because no part of the pipeline can consume those
                // properties at any value: at their initial values the entries only
                // falsely degraded every font-shorthand element as unmodeled, while
                // a direct author declaration still surfaces through the ordinary
                // unmodeled-evidence path.
                for (property, initial) in [
                    ("font-feature-settings", "normal"),
                    ("font-kerning", "auto"),
                    ("font-optical-sizing", "auto"),
                    ("font-variant-alternates", "normal"),
                    ("font-variant-east-asian", "normal"),
                    ("font-variant-emoji", "normal"),
                    ("font-variant-ligatures", "normal"),
                    ("font-variant-numeric", "normal"),
                    ("font-variant-position", "normal"),
                    ("font-variation-settings", "normal"),
                ] {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets
                        .iter()
                        .filter(|property| {
                            !matches!(**property, "font-size-adjust" | "font-language-override")
                        })
                        .map(|v| (*v).to_owned())
                        .collect::<Vec<_>>(),
                );
            }
        }
        // CSS Containment 3 §4.3: `<'container-name'> [ / <'container-type'> ]?` where the
        // omitted longhand resets to its initial value like every shorthand expansion.
        "container" => {
            if let Some(keyword) = css_wide_keyword(value) {
                longhands.push(longhand("container-name", keyword));
                longhands.push(longhand("container-type", keyword));
            } else if let Some((names, type_)) = container_shorthand_parts(value) {
                let names = if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(" ")
                };
                longhands.push(longhand("container-name", &names));
                longhands.push(longhand("container-type", &type_));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["container-name".into(), "container-type".into()],
                );
            }
        }
        "list-style" => {
            if let Some(parts) = parse_list_style(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "list-style-type".into(),
                        "list-style-position".into(),
                        "list-style-image".into(),
                    ],
                );
            }
        }
        "text-decoration" => {
            if let Some(parts) = parse_text_decoration(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "text-decoration-line".into(),
                        "text-decoration-style".into(),
                        "text-decoration-color".into(),
                        "text-decoration-thickness".into(),
                    ],
                );
            }
        }
        "border-image" => {
            if let Some(parts) = crate::border_image::split_shorthand(value) {
                for ((property, initial), part) in crate::border_image::LONGHANDS.iter().zip(parts)
                {
                    match part {
                        Some(token) => longhands.push(longhand(property, &token)),
                        None => resets.push(m::BuiltCssLonghand {
                            css_property: (*property).into(),
                            value: typed_value(property, initial),
                        }),
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &crate::border_image::LONGHANDS.map(|(name, _)| name.to_owned()),
                );
            }
        }
        "-webkit-mask-box-image" => {
            if let Some(parts) = crate::border_image::split_shorthand(value) {
                for (index, ((property, initial), part)) in
                    crate::mask_border::LONGHANDS.iter().zip(parts).enumerate()
                {
                    match part {
                        // The shorthand keeps the middle slice.
                        Some(token)
                            if index == 1 && !token.to_ascii_lowercase().contains("fill") =>
                        {
                            longhands.push(longhand(property, &format!("{token} fill")))
                        }
                        Some(token) => longhands.push(longhand(property, &token)),
                        None => resets.push(m::BuiltCssLonghand {
                            css_property: (*property).into(),
                            value: typed_value(property, initial),
                        }),
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &crate::mask_border::LONGHANDS.map(|(name, _)| name.to_owned()),
                );
            }
        }
        "background" => {
            if let Some(parts) = parse_background(value) {
                let explicit: BTreeSet<String> = parts
                    .iter()
                    .map(|(property, _)| (*property).to_owned())
                    .collect();
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
                for (property, initial) in [
                    ("background-color", "transparent"),
                    ("background-image", "none"),
                    ("background-size", "auto"),
                    ("background-position", "0% 0%"),
                    ("background-repeat", "repeat"),
                    ("background-origin", "padding-box"),
                    ("background-clip", "border-box"),
                ] {
                    if !explicit.contains(property) {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property.into(),
                            value: typed_value(property, initial),
                        });
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "background-color".into(),
                        "background-image".into(),
                        "background-position".into(),
                        "background-size".into(),
                        "background-repeat".into(),
                        "background-origin".into(),
                        "background-clip".into(),
                    ],
                );
            }
        }
        "mask" => {
            if let Some(parts) = crate::mask::shorthand_longhands(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(&mut longhands, &crate::mask::LONGHANDS.map(str::to_owned));
            }
        }
        "text-wrap" => {
            let mut mode: Option<String> = None;
            let mut wrap_style: Option<String> = None;
            let mut valid = true;
            for word in css_words(value) {
                let keyword = word.to_ascii_lowercase();
                match keyword.as_str() {
                    "wrap" | "nowrap" => {
                        if mode.replace(keyword).is_some() {
                            valid = false;
                            break;
                        }
                    }
                    "auto" | "balance" | "stable" | "pretty" | "avoid-short-last-line" => {
                        if wrap_style.replace(keyword).is_some() {
                            valid = false;
                            break;
                        }
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid || (mode.is_none() && wrap_style.is_none()) {
                push_shorthand_failure(
                    &mut longhands,
                    &["text-wrap-mode".into(), "text-wrap-style".into()],
                );
            } else {
                if let Some(mode) = mode {
                    longhands.push(longhand("text-wrap-mode", &mode));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-mode".into(),
                        value: m::StyleValue::Keyword {
                            value: "wrap".into(),
                        },
                    });
                }
                if let Some(wrap_style) = wrap_style {
                    let value = if wrap_style == "avoid-short-last-line" {
                        m::StyleValue::Unresolved {
                            text: wrap_style.clone(),
                            reason: "text-wrap-style line selection is not representable".into(),
                            refinement: None,
                        }
                    } else {
                        typed_value("text-wrap-style", &wrap_style)
                    };
                    longhands.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-style".into(),
                        value,
                    });
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-style".into(),
                        value: m::StyleValue::Keyword {
                            value: "greedy".into(),
                        },
                    });
                }
            }
        }
        "transform-origin" => {
            // Two model longhands share this one CSS declaration. Keep the declaration
            // atomically as cascade evidence; expansion projects it into each axis only
            // after the winning declaration and custom properties are known.
            let reason = if value.contains("var(") && css_wide_keyword(value).is_none() {
                "CSS custom property substitution is required before shorthand decomposition"
            } else {
                "CSS multi-model property requires cascade-time axis projection"
            };
            longhands.push(m::BuiltCssLonghand {
                css_property: "transform-origin".into(),
                value: raw_unresolved(value, reason),
            });
        }
        "-webkit-appearance" => longhands.push(longhand("appearance", value)),
        _ if crate::simple_shorthand::targets(name).is_some() => {
            match crate::simple_shorthand::expand(name, value) {
                Some(parts) => {
                    for (property, part) in parts {
                        if let Some(part) = part {
                            longhands.push(longhand(property, &part));
                        } else if let Some(facts) = crate::property_values::facts(property) {
                            resets.push(longhand(property, &facts.initial));
                        }
                    }
                }
                None => {
                    let properties: Vec<String> = crate::simple_shorthand::targets(name)
                        .unwrap_or_default()
                        .iter()
                        .map(|target| (*target).to_owned())
                        .collect();
                    push_shorthand_failure(&mut longhands, &properties);
                }
            }
        }
        _ => longhands.push(longhand(name, value)),
    }
    if longhands.is_empty() {
        longhands.push(m::BuiltCssLonghand {
            css_property: name.into(),
            value: raw_unresolved(value, "Cannot decompose CSS shorthand locally"),
        });
    }
    m::BuiltCssDeclaration {
        css_property: name.into(),
        important,
        longhands,
        omitted_longhand_resets: resets,
        from,
    }
}

pub fn css_property(property: m::StyleProperty) -> Option<&'static str> {
    use m::StyleProperty as P;
    Some(match property {
        P::Order => "order",
        P::TextAlign => "text-align",
        P::BorderCollapse => "border-collapse",
        P::TableLayout => "table-layout",
        P::BorderSpacing => "border-spacing",
        P::CaptionSide => "caption-side",
        P::VerticalAlign => "vertical-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
        P::WordBreak => "word-break",
        P::OverflowWrap => "overflow-wrap",
        P::BackdropBlur => "backdrop-filter",
        P::BorderStyle => "border-style",
        P::BorderTopWidth => "border-top-width",
        P::BorderTopColor => "border-top-color",
        P::BorderTopStyle => "border-top-style",
        P::BorderRightWidth => "border-right-width",
        P::BorderRightColor => "border-right-color",
        P::BorderRightStyle => "border-right-style",
        P::BorderBottomWidth => "border-bottom-width",
        P::BorderBottomColor => "border-bottom-color",
        P::BorderBottomStyle => "border-bottom-style",
        P::BorderLeftWidth => "border-left-width",
        P::BorderLeftColor => "border-left-color",
        P::BorderLeftStyle => "border-left-style",
        P::Position => "position",
        P::Top => "top",
        P::Right => "right",
        P::Bottom => "bottom",
        P::Left => "left",
        P::ZIndex => "z-index",
        P::Display => "display",
        P::Float => "float",
        P::Clear => "clear",
        P::OverflowX => "overflow-x",
        P::OverflowY => "overflow-y",
        P::Gap => "gap",
        P::RowGap => "row-gap",
        P::ColumnGap => "column-gap",
        P::ColumnCount => "column-count",
        P::ColumnWidth => "column-width",
        P::ColumnFill => "column-fill",
        P::ColumnSpan => "column-span",
        P::BreakInside => "break-inside",
        P::Shrink => "flex-shrink",
        P::FlexBasis => "flex-basis",
        P::Grow => "flex-grow",
        P::Direction => "flex-direction",
        P::Wrap => "flex-wrap",
        P::AlignItems => "align-items",
        P::JustifyItems => "justify-items",
        P::JustifySelf => "justify-self",
        P::AlignSelf => "align-self",
        P::AlignContent => "align-content",
        P::JustifyContent => "justify-content",
        P::Color => "color",
        P::Background => "background-color",
        P::ColorScheme => "color-scheme",
        P::BorderColor => "border-color",
        P::BorderWidth => "border-width",
        P::BorderRadius => "border-radius",
        P::BorderTopLeftRadius => "border-top-left-radius",
        P::BorderTopRightRadius => "border-top-right-radius",
        P::BorderBottomRightRadius => "border-bottom-right-radius",
        P::BorderBottomLeftRadius => "border-bottom-left-radius",
        P::Opacity => "opacity",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontWeight => "font-weight",
        P::FontStyle => "font-style",
        P::FontFeatures => "font-feature-settings",
        P::FontVariationAxes => "font-variation-settings",
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::TextDecorationLine => "text-decoration-line",
        P::TextDecorationColor => "text-decoration-color",
        P::TextDecorationStyle => "text-decoration-style",
        P::TextDecorationThickness => "text-decoration-thickness",
        P::TextUnderlineOffset => "text-underline-offset",
        P::TextUnderlinePosition => "text-underline-position",
        P::TextDecorationSkipInk => "text-decoration-skip-ink",
        P::Width => "width",
        P::Height => "height",
        P::MinWidth => "min-width",
        P::MaxWidth => "max-width",
        P::MinHeight => "min-height",
        P::MaxHeight => "max-height",
        P::AspectRatio => "aspect-ratio",
        P::PaddingTop => "padding-top",
        P::PaddingBottom => "padding-bottom",
        P::PaddingStart => "padding-inline-start",
        P::PaddingEnd => "padding-inline-end",
        P::MarginTop => "margin-top",
        P::MarginBottom => "margin-bottom",
        P::MarginStart => "margin-inline-start",
        P::MarginEnd => "margin-inline-end",
        P::GridColumnMinimum | P::GridTemplateColumns => "grid-template-columns",
        P::GridTemplateRows => "grid-template-rows",
        P::GridTemplateAreas => "grid-template-areas",
        P::GridAutoFlow => "grid-auto-flow",
        P::GridAutoColumns => "grid-auto-columns",
        P::GridAutoRows => "grid-auto-rows",
        P::GridColumnStart => "grid-column-start",
        P::GridColumnEnd => "grid-column-end",
        P::GridRowStart => "grid-row-start",
        P::GridRowEnd => "grid-row-end",
        P::BoxShadow
        | P::ShadowX
        | P::ShadowY
        | P::ShadowBlur
        | P::ShadowSpread
        | P::ShadowColor => "box-shadow",
        P::FillLayers | P::DotRadius | P::DotColor => "background-image",
        P::BackgroundClip => "background-clip",
        P::MaskLayers => "mask-image",
        P::Filter => "filter",
        P::OffsetPath => "offset-path",
        P::WrapShape => "shape-outside",
        P::ImageCrop => "object-view-box",
        P::BoxShape => "border-shape",
        P::TileWidth | P::TileHeight => "background-size",
        P::BoxSizing => "box-sizing",
        P::Appearance => "appearance",
        P::ContainerType => "container-type",
        P::Visibility => "visibility",
        P::TabSize => "tab-size",
        P::TextIndent => "text-indent",
        P::LineBreakStrategy => "text-wrap-style",
        P::FieldSizing => "field-sizing",
        P::Zoom => "zoom",
        P::ClipShape => "clip-path",
        P::ScrollbarWidth => "scrollbar-width",
        P::ScrollbarColor => "scrollbar-color",
        P::ScrollbarGutter => "scrollbar-gutter",
        P::FillPaint => "fill",
        P::FillOpacity => "fill-opacity",
        P::StrokePaint => "stroke",
        P::StrokeWidth => "stroke-width",
        P::StrokeLineCap => "stroke-linecap",
        P::StrokeLineJoin => "stroke-linejoin",
        P::StrokeMiterlimit => "stroke-miterlimit",
        P::StrokeDashArray => "stroke-dasharray",
        P::StrokeDashOffset => "stroke-dashoffset",
        P::StrokeOpacity => "stroke-opacity",
        P::ReplacedContentFit => "object-fit",
        P::ReplacedContentPosition => "object-position",
        P::InlineTruncation => "text-overflow",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        P::WritingDirection => "direction",
        P::Isolation => "isolation",
        P::Transform => "transform",
        P::TransformOriginX | P::TransformOriginY | P::TransformOriginZ => "transform-origin",
        P::OutlineColor => "outline-color",
        P::OutlineStyle => "outline-style",
        P::OutlineWidth => "outline-width",
        P::OutlineOffset => "outline-offset",
        P::BorderImage => "border-image-source",
        P::MaskBorder => "-webkit-mask-box-image-source",
        P::Reflection => "-webkit-box-reflect",
        // Line clamping comes only from the `-webkit-line-clamp` / `line-clamp` shorthands
        // together with the box's display (CSS Overflow 4 §line-clamp), never from one
        // CSS longhand of the reference engine.
        P::GridColumnSpan
        | P::GridRowSpan
        | P::FontOpticalSize
        | P::LineSpacing
        | P::MaxLines
        | P::BlockEllipsis => return None,
        // A content image's nine-part cut is native input (UIKit cap insets, Flutter
        // `centerSlice`); CSS has no property for it.
        P::ImageSlice => return None,
        // Paint over a box's content is native input (Android `foreground`, Flutter
        // `foregroundDecoration`); CSS has no property for it.
        P::ForegroundLayers => return None,
        dui_core::simple_style_properties!() => return crate::simple::css_property(property),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyword(value: &str) -> m::StyleValue {
        m::StyleValue::Keyword {
            value: value.into(),
        }
    }

    #[test]
    fn built_box_shadow_lists_resolve_to_the_canonical_model_keyword() {
        // Values copied from a compiled Astro stylesheet (`.site-header`, `.card`,
        // `.btn.ghost`) and common built-CSS spellings.
        for (raw, expected) in [
            ("0px 1px 3px 0px #0f172a1a", "0px 1px 3px #0f172a1a"),
            (
                "0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a",
                "0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a",
            ),
            (
                "inset 0px 1px 2px 0px #0f172a14",
                "inset 0px 1px 2px #0f172a14",
            ),
            (
                "0 4px 12px rgba(15, 23, 42, 0.08)",
                "0px 4px 12px #0f172a14",
            ),
            ("#336699 1px 2px", "1px 2px #336699"),
            ("0 0 0 2px transparent", "0px 0px 0px 2px #00000000"),
            ("none", "none"),
            ("NONE", "none"),
            ("inherit", "inherit"),
        ] {
            assert_eq!(typed_value("box-shadow", raw), keyword(expected), "{raw}");
        }
    }

    #[test]
    fn text_shadows_are_atomic_and_keep_the_first_css_layer_on_top() {
        let m::StyleValue::TextShadows { layers } = typed_value(
            "text-shadow",
            "rgba(15, 23, 42, 0.08) -1px 2px 3px, 4px -1em currentColor, 0 0",
        ) else {
            panic!("typed list")
        };
        assert_eq!(layers.len(), 3);
        assert_eq!(layers[0].color, None);
        assert_eq!(layers[1].color, None);
        assert_eq!(layers[1].x.value, 4.);
        assert_eq!(layers[1].y.unit, m::LengthUnit::Em);
        assert_eq!(layers[1].blur.value, 0.);
        assert_eq!(layers[2].color.as_deref(), Some("#0f172a14"));
        assert_eq!(layers[2].x.value, -1.);
        assert_eq!(layers[2].blur.value, 3.);
        assert_eq!(
            typed_value("text-shadow", "NONE"),
            m::StyleValue::TextShadows { layers: vec![] }
        );
        assert_eq!(typed_value("text-shadow", "inherit"), keyword("inherit"));
        for raw in [
            "red",
            "1px",
            "0 0 -1px",
            "0 0 1px 2px",
            "0 2%",
            "2px red 0",
            "inset 0 0",
            "red 0 0 blue",
            "0 1px, 2px",
            "0 1px,",
            "0 0 var(--color)",
            &vec!["0 0"; m::MAX_TEXT_SHADOWS + 1].join(","),
        ] {
            assert!(
                matches!(
                    typed_value("text-shadow", raw),
                    m::StyleValue::Unresolved { .. }
                ),
                "{raw}"
            );
        }
    }

    #[test]
    fn built_box_shadow_outside_the_local_grammar_stays_unresolved() {
        for raw in [
            // An omitted color is `currentcolor`, an element property.
            "0 0 0 2px",
            "1px 2px currentcolor",
            // Font-relative lengths depend on the element.
            "0 0.25rem 0.5rem #000",
            // Negative blur and too many lengths are invalid.
            "0 0 -1px #000",
            "1px 2px 3px 4px 5px #000",
            // One unsupported layer keeps the whole list unresolved.
            "0 1px 2px #000, 0 0 1em #000",
            "1px",
            "",
        ] {
            assert!(
                matches!(
                    typed_value("box-shadow", raw),
                    m::StyleValue::Unresolved { .. }
                ),
                "{raw}: {:?}",
                typed_value("box-shadow", raw)
            );
        }
    }

    #[test]
    fn compiled_stylesheet_box_shadow_rules_write_one_resolved_longhand() {
        // Rules copied from the compiled Astro stylesheet of the desktop evidence fixture.
        let css = ".site-header{height:64px;box-shadow:0px 1px 3px 0px #0f172a1a}\n\
            .card{width:340px;box-shadow:0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a;overflow:hidden}\n\
            .btn.ghost{background:#ffffff;box-shadow:inset 0px 1px 2px 0px #0f172a14}";
        let file = crate::StylesheetFile::parse("dist/_astro/site.css", css.to_owned())
            .expect("parse compiled stylesheet");
        let table = parse_file(&file).model;
        let shadows = table
            .rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .filter(|declaration| declaration.css_property == "box-shadow")
            .map(|declaration| {
                assert_eq!(declaration.longhands.len(), 1, "{declaration:#?}");
                assert_eq!(declaration.longhands[0].css_property, "box-shadow");
                declaration.longhands[0].value.clone()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            shadows,
            [
                keyword("0px 1px 3px #0f172a1a"),
                keyword("0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a"),
                keyword("inset 0px 1px 2px #0f172a14"),
            ]
        );
    }

    #[test]
    fn empty_standard_declaration_value_keeps_declaration_text_as_unresolved() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let from = |text: &str| m::StyleSource {
            syntax: m::StyleSyntax::Inline,
            text: text.into(),
            location: location.clone(),
        };
        for (name, value, text, expected, targets) in [
            ("width", "", "width: ;", "width: ;", 1),
            ("height", "  ", "", "height:", 1),
            ("padding", "", "padding: ;", "padding: ;", 4),
        ] {
            let declaration = expand_declaration(name, value, false, from(text));
            assert_eq!(declaration.longhands.len(), targets, "{name}");
            assert!(declaration.omitted_longhand_resets.is_empty());
            for longhand in &declaration.longhands {
                match &longhand.value {
                    m::StyleValue::Unresolved { text, reason, .. } => {
                        assert_eq!(text, expected);
                        assert_eq!(reason, "Empty CSS declaration value is invalid");
                    }
                    other => panic!("{name}: expected unresolved, got {other:?}"),
                }
            }
        }
    }

    #[test]
    fn default_namespace_qualifies_every_compound_of_later_rules() {
        let sheet = |css: &str| {
            crate::StylesheetFile::parse("ns.css", css.to_owned()).expect("parse namespace sheet")
        };
        let table = parse_file(&sheet(
            "@namespace url(http://www.w3.org/2000/svg);\ntext, g > [fill] { display: block; }",
        ));
        assert_eq!(table.model.rules.len(), 2);
        for rule in &table.model.rules {
            assert!(
                rule.selector_ast
                    .compounds
                    .iter()
                    .all(|compound| compound.namespace.as_deref()
                        == Some("http://www.w3.org/2000/svg")),
                "{rule:#?}"
            );
        }
        let quoted = parse_file(&sheet(
            "@namespace \"http://www.w3.org/1999/xhtml\";\np { margin: 0; }",
        ));
        assert_eq!(
            quoted.model.rules[0].selector_ast.compounds[0]
                .namespace
                .as_deref(),
            Some("http://www.w3.org/1999/xhtml")
        );
        // A prefixed declaration binds only its prefix, and a declaration after a style rule
        // is invalid (CSS Namespaces 3 §2); neither sets a default namespace.
        for css in [
            "@namespace svg url(http://www.w3.org/2000/svg);\ntext { display: block; }",
            "p { margin: 0; }\n@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }",
            "@media print { @namespace url(http://www.w3.org/2000/svg); }\ntext { display: block; }",
        ] {
            let table = parse_file(&sheet(css));
            assert!(
                table.model.rules.iter().all(|rule| rule
                    .selector_ast
                    .compounds
                    .iter()
                    .all(|compound| compound.namespace.is_none())),
                "{css}: {:#?}",
                table.model.rules
            );
        }
    }

    #[test]
    fn concatenated_sheets_keep_namespace_scopes_separate() {
        let first = "@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }";
        let second = "text { margin: 0; }";
        let third = "@namespace url(http://www.w3.org/1999/xhtml);\np { margin: 0; }";
        let sources = [
            crate::StylesheetSource {
                path: "first.css",
                src: first,
                order_tied: false,
                order_group: 0,
            },
            crate::StylesheetSource {
                path: "second.css",
                src: second,
                order_tied: false,
                order_group: 1,
            },
            crate::StylesheetSource {
                path: "third.css",
                src: third,
                order_tied: false,
                order_group: 2,
            },
        ];
        let combined = crate::combine_sources(&sources).expect("combine namespace sheets");
        let file = crate::StylesheetFile::parse("combined.css", combined.src)
            .expect("parse concatenated namespace sheets");
        let starts: Vec<u32> = combined
            .segments
            .iter()
            .map(|segment| segment.start)
            .collect();
        let table = parse_concatenated_file(&file, &starts);
        let namespaces: Vec<Option<&str>> = table
            .model
            .rules
            .iter()
            .map(|rule| rule.selector_ast.compounds[0].namespace.as_deref())
            .collect();
        assert_eq!(
            namespaces,
            vec![
                Some("http://www.w3.org/2000/svg"),
                None,
                Some("http://www.w3.org/1999/xhtml"),
            ],
            "{:#?}",
            table.model.rules
        );
        let orders: Vec<u32> = table
            .model
            .rules
            .iter()
            .map(|rule| rule.source_order)
            .collect();
        assert!(
            orders.windows(2).all(|pair| pair[0] < pair[1]),
            "{orders:?}"
        );
    }

    #[test]
    fn independent_sheets_keep_an_unclosed_block_from_hiding_the_next_file() {
        let first = crate::StylesheetFile::parse("first.css", ".first{color:red".to_owned())
            .expect("parse first sheet");
        let second = crate::StylesheetFile::parse("second.css", ".second{color:blue}".to_owned())
            .expect("parse second sheet");
        let table = parse_independent_files(&[
            IndependentStylesheet {
                file: &first,
                order_tied: false,
                order_group: 0,
            },
            IndependentStylesheet {
                file: &second,
                order_tied: false,
                order_group: 1,
            },
        ]);
        let selectors: Vec<_> = table
            .model
            .rules
            .iter()
            .map(|rule| rule.selector.as_str())
            .collect();
        assert!(
            selectors.contains(&".second"),
            "the second sheet's rule must survive the first sheet's unclosed block: {selectors:?}"
        );
        let second_rule = table
            .model
            .rules
            .iter()
            .find(|rule| rule.selector == ".second")
            .expect("second sheet rule");
        assert_eq!(second_rule.declarations[0].from.location.file, "second.css");
        let orders: Vec<u32> = table
            .model
            .rules
            .iter()
            .map(|rule| rule.source_order)
            .collect();
        assert_eq!(orders, {
            let mut sorted = orders.clone();
            sorted.sort_unstable();
            sorted.dedup();
            sorted
        });
    }

    #[test]
    fn default_namespace_reaches_functional_selector_arguments() {
        let file = crate::StylesheetFile::parse(
            "ns.css",
            "@namespace url(http://www.w3.org/2000/svg);\n:is(text, g) [fill] { display: block; }"
                .to_owned(),
        )
        .expect("parse namespace sheet");
        let table = parse_file(&file);
        let nested = &table.model.rules[0].selector_ast.compounds[0].pseudo_classes[0].selectors;
        assert!(
            nested.iter().all(|selector| selector
                .compounds
                .iter()
                .all(
                    |compound| compound.namespace.as_deref() == Some("http://www.w3.org/2000/svg")
                )),
            "{nested:#?}"
        );
    }

    #[test]
    fn namespace_after_a_non_import_at_rule_is_ignored() {
        let file = crate::StylesheetFile::parse(
            "ns.css",
            "@layer reset;\n@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }"
                .to_owned(),
        )
        .expect("parse namespace sheet");
        let table = parse_file(&file);
        assert!(
            table.model.rules.iter().all(|rule| rule
                .selector_ast
                .compounds
                .iter()
                .all(|compound| compound.namespace.is_none())),
            "{:#?}",
            table.model.rules
        );
    }

    #[test]
    fn escaped_attribute_identifiers_preserve_the_sheet_and_following_rules() {
        for (selector, value) in [
            (r"span[data-tone=\#abc]", "#abc"),
            (r"[data-label^=\!notice]", "!notice"),
            (r"span[data-name=\23 abc]", "#abc"),
        ] {
            let css = format!("{selector}{{color:red}}.control{{display:block}}");
            let file = crate::StylesheetFile::parse("bundle.css", css).expect("stylesheet");
            let root = file.tree.root_node();
            assert!(
                !crate::syntax::has_structural_error(&file.src, root),
                "{selector}: {}",
                root.to_sexp()
            );
            let (ast, _, _) = parse_selector(selector);
            assert!(!ast.parse_error, "{selector}");
            assert_eq!(ast.compounds[0].attributes[0].value.as_deref(), Some(value));
            assert_eq!(parse_file(&file).model.rules.len(), 2);
        }
    }

    #[test]
    fn escaped_id_selectors_keep_rule_structure_and_clean_ast() {
        for selector in [
            r"#\# .probe",
            r"#\31 23 .probe",
            r":is(*,#\#) .probe",
            r":where(#\#) .probe",
            r":not(#\#) .probe",
            r":has(#\#) .probe",
        ] {
            let css = format!("{selector}{{display:flex}}.after{{display:grid}}");
            let file = crate::StylesheetFile::parse("bundle.css", css).expect("stylesheet");
            assert!(
                !crate::syntax::has_structural_error(&file.src, file.tree.root_node()),
                "{selector}: {}",
                file.tree.root_node().to_sexp()
            );
            let table = parse_file(&file).model;
            assert_eq!(table.rules.len(), 2, "{selector}: {:#?}", table.rules);
            assert_eq!(table.rules[0].selector, selector);
            assert!(
                !table.rules[0].selector_ast.parse_error,
                "{selector}: {:?}",
                table.rules[0].selector_ast
            );
            assert!(
                !table.rules[0]
                    .match_limits
                    .iter()
                    .any(|limit| limit == "css-parse-error"),
                "{selector}: {:?}",
                table.rules[0].match_limits
            );
            assert_eq!(table.rules[1].selector, ".after");
        }
    }

    #[test]
    fn escaped_hex_ids_stay_inside_their_selector_compound() {
        let (ast, _, _) = parse_selector(r"#\31 23 .probe");
        assert!(!ast.parse_error, "{ast:?}");
        assert_eq!(ast.compounds.len(), 2, "{ast:?}");
        assert_eq!(ast.combinators, vec![m::CssCombinator::Descendant]);
        assert_eq!(ast.compounds[0].ids, vec!["123"]);
        assert_eq!(ast.compounds[1].classes, vec!["probe"]);

        let (ast, _, _) = parse_selector(r":is(#\31 23) .probe");
        assert!(!ast.parse_error, "{ast:?}");
        let nested = &ast.compounds[0].pseudo_classes[0].selectors[0];
        assert_eq!(nested.compounds.len(), 1, "{nested:?}");
        assert!(nested.combinators.is_empty(), "{nested:?}");
        assert_eq!(nested.compounds[0].ids, vec!["123"]);
    }

    #[test]
    fn malformed_escaped_attribute_values_still_mark_the_sheet_incomplete() {
        for selector in [
            r"[data-tone==\#abc]",
            r"[data-tone=\#abc extra]",
            r"[data-tone=\#abc",
            r"[data-tone=\#abc;]",
            r"[data-tone=\#abc,]",
        ] {
            let css = format!("{selector}{{color:red}}");
            let file = crate::StylesheetFile::parse("invalid.css", css).expect("stylesheet");
            assert!(
                crate::syntax::has_structural_error(&file.src, file.tree.root_node()),
                "{selector}"
            );
        }
    }

    #[test]
    fn selector_ast_preserves_escaped_tailwind_classes_and_combinators() {
        let (ast, specificity, _) =
            parse_selector(".dark .w-\\[700px\\]:hover > input[data-state^=\"on\" i]");
        assert!(!ast.parse_error, "{ast:?}");
        assert_eq!(ast.compounds.len(), 3);
        assert_eq!(
            ast.combinators,
            vec![m::CssCombinator::Descendant, m::CssCombinator::Child]
        );
        assert_eq!(ast.compounds[0].classes, vec!["dark"]);
        assert_eq!(ast.compounds[1].classes, vec!["w-[700px]"]);
        assert_eq!(ast.compounds[1].pseudo_classes[0].name, "hover");
        assert_eq!(ast.compounds[2].tag.as_deref(), Some("input"));
        assert_eq!(ast.compounds[2].attributes[0].name, "data-state");
        assert_eq!(
            ast.compounds[2].attributes[0].operator,
            Some(m::CssAttributeOperator::Prefix)
        );
        assert_eq!(ast.compounds[2].attributes[0].value.as_deref(), Some("on"));
        assert!(ast.compounds[2].attributes[0].case_insensitive);
        assert_eq!(specificity, [0, 4, 1]);
    }

    #[test]
    fn has_arguments_parse_leading_relative_combinators() {
        for (source, expected) in [
            ("> .x", Some(m::CssCombinator::Child)),
            ("+ .x", Some(m::CssCombinator::AdjacentSibling)),
            ("~ .x", Some(m::CssCombinator::GeneralSibling)),
            (" .x", None),
        ] {
            let (ast, _, _) = parse_relative_selector(source);
            assert!(!ast.parse_error, "{source}: {ast:?}");
            assert_eq!(ast.relative_combinator, expected, "{source}");
            assert_eq!(ast.compounds.len(), 1, "{source}");
            assert!(ast.combinators.is_empty(), "{source}");
        }

        let (chain, _, _) = parse_relative_selector("+ .a > .b");
        assert!(!chain.parse_error, "{chain:?}");
        assert_eq!(
            chain.relative_combinator,
            Some(m::CssCombinator::AdjacentSibling)
        );
        assert_eq!(chain.combinators, vec![m::CssCombinator::Child]);

        let (chain, _, _) = parse_relative_selector("~ .a .b");
        assert!(!chain.parse_error, "{chain:?}");
        assert_eq!(
            chain.relative_combinator,
            Some(m::CssCombinator::GeneralSibling)
        );
        assert_eq!(chain.combinators, vec![m::CssCombinator::Descendant]);

        let (ordinary, _, _) = parse_selector("+ .x");
        assert!(ordinary.parse_error, "{ordinary:?}");
        assert_eq!(ordinary.relative_combinator, None);

        let (outer, _, _) = parse_selector(".a:has(+ .b)");
        let nested = &outer.compounds[0].pseudo_classes[0].selectors[0];
        assert!(!nested.parse_error, "{nested:?}");
        assert_eq!(
            nested.relative_combinator,
            Some(m::CssCombinator::AdjacentSibling)
        );
    }

    #[test]
    fn selector_specificity_models_where_is_not_and_pseudo_elements() {
        assert_eq!(parse_selector(":where(#a.b) p").1, [0, 0, 1]);
        assert_eq!(parse_selector(":is(#a, .b) p").1, [1, 0, 1]);
        assert_eq!(parse_selector("li:not(.x)::before").1, [0, 1, 2]);
        let (_, _, limits) = parse_selector(":popover-open::backdrop");
        assert!(limits.is_empty(), "{limits:?}");
        let (_, _, limits) = parse_selector(".a:has(+ .b)");
        assert!(limits.contains(":has()"));
    }

    #[test]
    fn sibling_combinators_are_data_and_explicit_match_limits() {
        let file = crate::parse_stylesheet(
            "bundle.css",
            ".a + .b { color: red; }\n.a ~ .b { color: blue; }\n".into(),
            &mut tree_sitter::Parser::new(),
        )
        .expect("css parse");
        let table = parse_file(&file).model;
        assert!(
            table
                .match_limits
                .contains(&"adjacent-sibling-combinator".to_string())
        );
        assert!(
            table
                .match_limits
                .contains(&"general-sibling-combinator".to_string())
        );
        assert_eq!(table.rules.len(), 2);
    }

    #[test]
    fn supports_rules_use_versioned_engine_evidence() {
        let file = crate::parse_stylesheet(
            "bundle.css",
            concat!(
                "@supports (display: grid) { .yes { color: red; } }\n",
                "@supports (margin-trim: inline) { .no { color: red; } }\n",
                "@supports (unlisted-feature: yes) { .unknown { color: red; } }\n",
            )
            .into(),
            &mut tree_sitter::Parser::new(),
        )
        .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 2);
        assert_eq!(table.rules[0].selector, ".yes");
        assert!(
            table.rules[0].match_limits.is_empty(),
            "proven-true support queries impose no blocker: {:?}",
            table.rules[0].match_limits
        );
        assert_eq!(table.rules[1].selector, ".unknown");
        assert!(
            table.rules[1]
                .match_limits
                .contains(&"@supports".to_string()),
            "unlisted support facts stay unknown"
        );
        assert!(table.match_limits.contains(&"@supports".to_string()));
        let baseline = table.support_baseline.expect("support provenance");
        assert_eq!(baseline.engine, m::BuiltCssSupportEngine::Chromium);
        assert_eq!(baseline.data_version, crate::supports::SUPPORT_DATA_VERSION);
    }

    fn source(text: &str) -> m::StyleSource {
        m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.into(),
            location: m::Location {
                file: "bundle.css".into(),
                line: 1,
                column: 1,
                start: 0,
                end: text.len() as u32,
            },
        }
    }

    #[test]
    fn named_colors_respect_the_consuming_property_and_shorthands() {
        for property in [
            "color",
            "background-color",
            "border-left-color",
            "text-decoration-color",
        ] {
            assert_eq!(
                typed_value(property, "FireBrick"),
                m::StyleValue::Color {
                    value: "#b22222".into(),
                    css: None
                },
                "{property}"
            );
        }
        for property in [
            "--my-color",
            "font-family",
            "animation-name",
            "container-name",
        ] {
            assert!(
                matches!(typed_value(property, "FireBrick"), m::StyleValue::Keyword { value } if value == "FireBrick"),
                "{property}"
            );
        }
        let border = expand_declaration(
            "border",
            "1px solid Snow",
            false,
            source("border:1px solid Snow"),
        );
        assert!(border.longhands.iter().any(|entry| entry.css_property == "border-top-color"
            && matches!(&entry.value, m::StyleValue::Color { value, .. } if value == "#fffafa")));
    }

    #[test]
    fn implicit_grid_rejects_dense_and_non_track_patterns() {
        for (name, raw) in [
            ("grid-auto-flow", "dense"),
            ("grid-auto-flow", "column dense"),
            ("grid-auto-flow", "row column"),
            ("grid-auto-columns", "repeat(2, 40px)"),
            ("grid-auto-columns", "[line] 20px"),
            ("grid-auto-rows", "20px -1px"),
            ("grid-auto-rows", "minmax(1fr, 30px)"),
            ("grid-auto-rows", "minmax(0, minmax(0, 1fr))"),
            ("grid-auto-rows", "calc(20px + 1rem)"),
            ("grid-auto-rows", "none"),
            ("grid-auto-rows", ""),
        ] {
            assert!(
                matches!(typed_value(name, raw), m::StyleValue::Unresolved { text, .. } if text == raw),
                "{name}: {raw}"
            );
        }
        assert!(
            matches!(typed_value("grid-auto-flow", "COLUMN"), m::StyleValue::Keyword { value } if value == "column")
        );
        assert!(matches!(
            typed_value("grid-auto-columns", "auto 20PX minmax(0, 1fr)"),
            m::StyleValue::Tracks { tracks } if matches!(tracks.as_slice(), [
                m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
                m::GridTrack::Length(_),
                m::GridTrack::MinMax(_),
            ])
        ));
    }

    #[test]
    fn grid_template_tracks_parse_minmax_before_calculation_classification() {
        {
            let property = "grid-template-rows";
            let declaration = expand_declaration(
                property,
                "minmax(0,1fr) auto auto",
                false,
                source(&format!("{property}: minmax(0,1fr) auto auto;")),
            );
            let value = &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value;
            let m::StyleValue::Tracks { tracks } = value else {
                panic!("expected grid tracks for {property}, got {value:?}")
            };
            assert_eq!(tracks.len(), 3);
            assert!(matches!(tracks[0], m::GridTrack::MinMax(_)));
        }
    }

    #[test]
    fn max_size_none_is_the_specified_keyword() {
        for property in ["max-width", "max-height"] {
            let declaration = expand_declaration(
                property,
                "none",
                false,
                source(&format!("{property}: none;")),
            );
            let value = &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value;
            assert_eq!(
                value,
                &m::StyleValue::Keyword {
                    value: "none".into()
                },
                "{property}"
            );
        }
    }

    #[test]
    fn container_shorthand_keywords_are_ascii_insensitive() {
        let declaration = expand_declaration(
            "container",
            "Panel / INLINE-SIZE",
            false,
            source("container: Panel / INLINE-SIZE;"),
        );
        let value = |property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .map(|longhand| &longhand.value)
        };
        assert_eq!(
            value("container-name"),
            Some(&m::StyleValue::Keyword {
                value: "Panel".into()
            })
        );
        assert_eq!(
            value("container-type"),
            Some(&m::StyleValue::Keyword {
                value: "inline-size".into()
            })
        );

        for invalid_name in ["AND", "Not", "oR", "-1panel", "1panel", "\\6e one"] {
            let invalid = expand_declaration(
                "container",
                &format!("{invalid_name} / inline-size"),
                false,
                source(&format!("container: {invalid_name} / inline-size;")),
            );
            assert!(
                invalid.longhands.iter().all(|longhand| {
                    !matches!(
                        &longhand.value,
                        m::StyleValue::Keyword { value }
                            if value == "inline-size" || value.eq_ignore_ascii_case(invalid_name)
                    )
                }),
                "invalid container name {invalid_name} must invalidate the shorthand: {invalid:#?}"
            );
        }

        let escaped = expand_declaration(
            "container",
            "\\50 anel sidebar / inline-size",
            false,
            source("container: \\50 anel sidebar / inline-size;"),
        );
        assert_eq!(
            escaped
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == "container-name")
                .map(|longhand| &longhand.value),
            Some(&m::StyleValue::Keyword {
                value: "Panel sidebar".into()
            }),
            "the escape terminator is part of the first name, not a name separator: {escaped:#?}"
        );
    }

    #[test]
    fn container_shorthand_parts_decode_names_type_and_none() {
        assert_eq!(
            container_shorthand_parts("Panel sidebar / INLINE-SIZE"),
            Some((vec!["Panel".into(), "sidebar".into()], "inline-size".into()))
        );
        assert_eq!(
            container_shorthand_parts("none / size"),
            Some((Vec::new(), "size".into()))
        );
        assert_eq!(
            container_shorthand_parts("panel"),
            Some((vec!["panel".into()], "normal".into()))
        );
        for invalid in [
            "",
            "panel / layout",
            "panel / inline-size / size",
            "and / inline-size",
        ] {
            assert_eq!(container_shorthand_parts(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn container_shorthand_css_wide_keywords_expand_to_both_longhands() {
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let declaration = expand_declaration(
                "container",
                keyword,
                false,
                source(&format!("container: {keyword};")),
            );
            for property in ["container-name", "container-type"] {
                assert_eq!(
                    declaration
                        .longhands
                        .iter()
                        .find(|longhand| longhand.css_property == property)
                        .map(|longhand| &longhand.value),
                    Some(&m::StyleValue::Keyword {
                        value: keyword.into()
                    }),
                    "{property} in container:{keyword}: {declaration:#?}"
                );
            }
        }
        for invalid in ["default / inline-size", "inherit / inline-size"] {
            let declaration = expand_declaration(
                "container",
                invalid,
                false,
                source(&format!("container: {invalid};")),
            );
            assert!(
                declaration.longhands.iter().all(|longhand| {
                    matches!(&longhand.value, m::StyleValue::Unresolved { .. })
                }),
                "{invalid}: {declaration:#?}"
            );
        }
    }

    #[test]
    fn container_type_longhand_keywords_are_ascii_insensitive() {
        for raw in ["INLINE-SIZE", "Size", "NORMAL", "INHERIT"] {
            assert_eq!(
                typed_value("container-type", raw),
                m::StyleValue::Keyword {
                    value: raw.to_ascii_lowercase()
                }
            );
        }
        assert!(matches!(
            typed_value("container-type", "inline-size size"),
            m::StyleValue::Unresolved { .. }
        ));
    }

    #[test]
    fn container_name_longhand_keeps_custom_names_case_and_normalizes_keywords() {
        for (raw, expected) in [
            ("Panel", "Panel"),
            ("Panel sidebar", "Panel sidebar"),
            ("\\50 anel sidebar", "Panel sidebar"),
            ("NONE", "none"),
            ("INHERIT", "inherit"),
        ] {
            assert_eq!(
                typed_value("container-name", raw),
                m::StyleValue::Keyword {
                    value: expected.into()
                }
            );
        }
        for invalid in ["1panel", "AND", "\\6e one"] {
            assert!(
                matches!(
                    typed_value("container-name", invalid),
                    m::StyleValue::Unresolved { .. }
                ),
                "{invalid}"
            );
        }
    }

    #[test]
    fn legacy_name_alias_cascades_as_the_standard_property_in_declaration_order() {
        let file = crate::parse_stylesheet(
            "bundle.css",
            concat!(
                ".a { -webkit-appearance: button; }\n",
                ".b { appearance: none; -WEBKIT-APPEARANCE: button; }\n",
                ".c { -webkit-appearance: none; appearance: auto; }\n",
            )
            .into(),
            &mut tree_sitter::Parser::new(),
        )
        .expect("css parse");
        let table = parse_file(&file).model;
        let appearance = |index: usize| -> Vec<(String, m::StyleValue)> {
            table.rules[index]
                .declarations
                .iter()
                .flat_map(|declaration| {
                    assert_eq!(declaration.css_property, "appearance");
                    declaration
                        .longhands
                        .iter()
                        .map(|longhand| (longhand.css_property.clone(), longhand.value.clone()))
                })
                .collect()
        };
        let keyword = |value: &str| m::StyleValue::Keyword {
            value: value.into(),
        };
        assert_eq!(
            appearance(0),
            vec![("appearance".into(), keyword("button"))]
        );
        assert_eq!(
            appearance(1),
            vec![
                ("appearance".into(), keyword("none")),
                ("appearance".into(), keyword("button")),
            ]
        );
        assert_eq!(
            appearance(2),
            vec![
                ("appearance".into(), keyword("none")),
                ("appearance".into(), keyword("auto")),
            ]
        );
        let direct = expand_declaration(
            "-webkit-appearance",
            "button",
            false,
            source("-webkit-appearance: button;"),
        );
        assert_eq!(direct.css_property, "appearance");
        assert_eq!(
            crate::properties::affected("-webkit-appearance"),
            vec![m::StyleProperty::Appearance]
        );
    }

    #[test]
    fn list_style_expands_to_cascade_longhands() {
        let declaration = expand_declaration(
            "list-style",
            "none",
            false,
            m::StyleSource {
                syntax: m::StyleSyntax::Stylesheet,
                text: "list-style:none".into(),
                location: m::Location {
                    file: "test.css".into(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 0,
                },
            },
        );
        let value = |property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .map(|longhand| longhand.value.clone())
        };
        assert_eq!(
            value("list-style-type"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        assert_eq!(
            value("list-style-image"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        assert!(value("list-style").is_none());
    }

    #[test]
    fn grid_area_expands_numeric_line_longhands() {
        let declaration =
            expand_declaration("grid-area", "1/1/-1", false, source("grid-area: 1/1/-1;"));
        let value = |property: &str| {
            &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        };
        assert_eq!(
            value("grid-row-start"),
            &m::StyleValue::Number { value: 1. }
        );
        assert_eq!(value("grid-row-end"), &m::StyleValue::Number { value: -1. });
        assert_eq!(
            value("grid-column-end"),
            &m::StyleValue::Keyword {
                value: "auto".into()
            }
        );
    }

    #[test]
    fn grid_column_and_row_shorthands_expand_numeric_spans_and_lines() {
        fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
            &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        }
        let both = expand_declaration(
            "grid-column",
            "span 2 / span 2",
            false,
            source("grid-column: span 2 / span 2;"),
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&both, "grid-column-start")),
            Some(2.0)
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&both, "grid-column-end")),
            Some(2.0)
        );

        let single = expand_declaration("grid-row", "span 3", false, source("grid-row: span 3;"));
        assert_eq!(
            crate::value::numeric_grid_span(value(&single, "grid-row-start")),
            Some(3.0)
        );
        assert_eq!(
            value(&single, "grid-row-end"),
            &m::StyleValue::Keyword {
                value: "auto".into()
            }
        );

        let lines = expand_declaration(
            "grid-column",
            "1 / -1",
            false,
            source("grid-column: 1 / -1;"),
        );
        assert_eq!(
            value(&lines, "grid-column-start"),
            &m::StyleValue::Number { value: 1.0 }
        );
        assert_eq!(
            value(&lines, "grid-column-end"),
            &m::StyleValue::Number { value: -1.0 }
        );

        let end_span = expand_declaration(
            "grid-column",
            "2 / span 3",
            false,
            source("grid-column: 2 / span 3;"),
        );
        assert_eq!(
            value(&end_span, "grid-column-start"),
            &m::StyleValue::Number { value: 2.0 }
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&end_span, "grid-column-end")),
            Some(3.0)
        );

        let start_span = expand_declaration(
            "grid-column",
            "span 2 / 4",
            false,
            source("grid-column: span 2 / 4;"),
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&start_span, "grid-column-start")),
            Some(2.0)
        );
        assert_eq!(
            value(&start_span, "grid-column-end"),
            &m::StyleValue::Number { value: 4.0 }
        );
    }

    #[test]
    fn grid_area_and_named_lines_expand_to_typed_grid_lines() {
        let declaration = expand_declaration(
            "grid-area",
            "span 2 / 1 / 2 / span 3",
            false,
            source("grid-area: span 2 / 1 / 2 / span 3;"),
        );
        fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
            &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        }
        assert_eq!(
            crate::value::numeric_grid_span(value(&declaration, "grid-row-start")),
            Some(2.0)
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&declaration, "grid-column-end")),
            Some(3.0)
        );

        let area_name = expand_declaration("grid-area", "main", false, source("grid-area: main;"));
        for property in [
            "grid-row-start",
            "grid-column-start",
            "grid-row-end",
            "grid-column-end",
        ] {
            assert_eq!(
                value(&area_name, property),
                &m::StyleValue::GridLine {
                    name: "main".into(),
                    index: None,
                    span: false,
                }
            );
        }

        let named = expand_declaration(
            "grid-column",
            "main / span 2",
            false,
            source("grid-column: main / span 2;"),
        );
        assert_eq!(
            value(&named, "grid-column-start"),
            &m::StyleValue::GridLine {
                name: "main".into(),
                index: None,
                span: false,
            }
        );
        assert_eq!(
            crate::value::numeric_grid_span(value(&named, "grid-column-end")),
            Some(2.0)
        );

        let indexed = expand_declaration(
            "grid-row",
            "2 header / span 3 footer",
            false,
            source("grid-row: 2 header / span 3 footer;"),
        );
        assert_eq!(
            value(&indexed, "grid-row-start"),
            &m::StyleValue::GridLine {
                name: "header".into(),
                index: Some(2),
                span: false,
            }
        );
        assert_eq!(
            value(&indexed, "grid-row-end"),
            &m::StyleValue::GridLine {
                name: "footer".into(),
                index: Some(3),
                span: true,
            }
        );

        let bad_span = expand_declaration(
            "grid-column",
            "2 span main",
            false,
            source("grid-column: 2 span main;"),
        );
        assert!(matches!(
            value(&bad_span, "grid-column-start"),
            m::StyleValue::Unresolved { .. }
        ));
    }

    #[test]
    fn grid_template_and_grid_shorthands_decompose_areas_and_reject_invalid_matrices() {
        fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
            &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        }

        let coreui = expand_declaration(
            "grid-template",
            r#"". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto"#,
            false,
            source(r#"grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;"#),
        );
        assert_eq!(
            value(&coreui, "grid-template-areas"),
            &m::StyleValue::GridAreas {
                rows: vec![
                    vec![None, Some("scrollbar-y".into())],
                    vec![Some("scrollbar-x".into()), None],
                ],
            }
        );
        assert_eq!(
            value(&coreui, "grid-template-rows"),
            &m::StyleValue::Tracks {
                tracks: vec![
                    m::GridTrack::Fraction(m::FractionTrack { fr: 1.0 }),
                    m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
                ],
            }
        );
        assert_eq!(
            value(&coreui, "grid-template-columns"),
            &m::StyleValue::Tracks {
                tracks: vec![
                    m::GridTrack::Fraction(m::FractionTrack { fr: 1.0 }),
                    m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
                ],
            }
        );

        let grid_areas_shorthand = expand_declaration(
            "grid",
            r#""rail banner" 30px "rail content" / 40px 1fr"#,
            false,
            source(r#"grid: "rail banner" 30px "rail content" / 40px 1fr;"#),
        );
        assert_eq!(
            value(&grid_areas_shorthand, "grid-template-areas"),
            &m::StyleValue::GridAreas {
                rows: vec![
                    vec![Some("rail".into()), Some("banner".into())],
                    vec![Some("rail".into()), Some("content".into())],
                ],
            }
        );
        assert_eq!(
            value(&grid_areas_shorthand, "grid-template-rows"),
            &m::StyleValue::Tracks {
                tracks: vec![
                    m::GridTrack::Length(m::Length {
                        value: 30.0,
                        unit: m::LengthUnit::Px,
                    }),
                    m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
                ],
            }
        );
        assert_eq!(
            value(&grid_areas_shorthand, "grid-auto-flow"),
            &m::StyleValue::Keyword {
                value: "row".into()
            }
        );

        let non_rect = expand_declaration(
            "grid-template",
            r#""a a" 1fr "a ." 1fr / 1fr 1fr"#,
            false,
            source(r#"grid-template: "a a" 1fr "a ." 1fr / 1fr 1fr;"#),
        );
        for property in [
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
        ] {
            assert!(matches!(
                value(&non_rect, property),
                m::StyleValue::Unresolved { reason, .. } if reason.contains("Non-rectangular")
            ));
        }

        let ragged = expand_declaration(
            "grid-template-areas",
            r#""a b" "c""#,
            false,
            source(r#"grid-template-areas: "a b" "c";"#),
        );
        assert!(matches!(
            value(&ragged, "grid-template-areas"),
            m::StyleValue::Unresolved { reason, .. } if reason.contains("Mismatched column count")
        ));

        let bracketed = expand_declaration(
            "grid-template",
            r#"[top] "a b" 1fr / 1fr 1fr"#,
            false,
            source(r#"grid-template: [top] "a b" 1fr / 1fr 1fr;"#),
        );
        assert!(matches!(
            value(&bracketed, "grid-template-areas"),
            m::StyleValue::Unresolved { reason, .. } if reason.contains("bracketed")
        ));
    }

    // Computed values of Chromium 161.
    #[test]
    fn a_lone_math_function_is_a_transform_operation() {
        let operations = |name: &str, text: &str| {
            let declaration = expand_declaration(name, text, false, source(text));
            match &declaration.longhands[0].value {
                m::StyleValue::Transforms { operations } => operations.clone(),
                other => panic!("{name}: {text}: {other:?}"),
            }
        };
        for (text, degrees) in [("calc(45deg * -1)", -45.0), ("calc(0.25turn)", 90.0)] {
            assert!(
                matches!(operations("rotate", text).as_slice(), [m::TransformOperation::Rotate(r)] if r.rotate.degrees == degrees),
                "{text}"
            );
        }
        for (text, factor) in [("calc(0.5 * 3)", 1.5), ("calc(110% * -1)", -1.1)] {
            assert!(
                matches!(operations("scale", text).as_slice(), [m::TransformOperation::Scale(s)] if (s.scale.x - factor).abs() < 1e-9 && s.scale.x == s.scale.y),
                "{text}"
            );
        }
        for text in ["calc(10px * 2)", "max(10px, 20px)"] {
            assert!(
                matches!(operations("translate", text).as_slice(), [m::TransformOperation::Translate(t)] if t.translate.x.value == 20.0),
                "{text}"
            );
        }
        let mixed = expand_declaration(
            "translate",
            "calc(50% + 10px)",
            false,
            source("translate: calc(50% + 10px);"),
        );
        assert!(matches!(
            &mixed.longhands[0].value,
            m::StyleValue::Unresolved { reason, .. } if reason.contains("translate")
        ));
    }

    // Computed longhands of Chromium 161.
    #[test]
    fn the_offset_shorthand_writes_its_five_longhands() {
        let text = "10px 20px path(\"M 0 0 L 200 0\") reverse 45deg 20% / left top";
        let declaration = expand_declaration("offset", text, false, source(text));
        assert_eq!(declaration.css_property, "offset");
        assert_eq!(
            declaration
                .longhands
                .iter()
                .map(|longhand| longhand.css_property.as_str())
                .collect::<Vec<_>>(),
            [
                "offset-position",
                "offset-path",
                "offset-distance",
                "offset-rotate",
                "offset-anchor"
            ]
        );
        let none = expand_declaration("offset", "none", false, source("offset: none"));
        assert_eq!(none.longhands.len(), 1);
        assert_eq!(none.omitted_longhand_resets.len(), 4);
        // `path("")` is invalid, so nothing is known about any longhand.
        let bad = expand_declaration("offset", "path(\"\")", false, source("offset"));
        assert!(
            bad.longhands.len() == 5
                && bad
                    .longhands
                    .iter()
                    .all(|longhand| matches!(longhand.value, m::StyleValue::Unresolved { .. }))
        );
    }

    #[test]
    fn border_shorthand_with_var_stays_opaque_until_substitution() {
        let declaration = expand_declaration(
            "border",
            "1px solid var(--glass-line)",
            false,
            source("border: 1px solid var(--glass-line);"),
        );
        assert_eq!(declaration.longhands.len(), 12);
        // Chromium 161: `border: 1px solid var(--line)` computes `border-image: none 100% 1 0
        // stretch`, also when `--line` is missing.
        assert_eq!(
            declaration
                .omitted_longhand_resets
                .iter()
                .map(|longhand| longhand.css_property.as_str())
                .collect::<Vec<_>>(),
            crate::border_image::LONGHANDS.map(|(name, _)| name)
        );
        assert_eq!(
            declaration.omitted_longhand_resets[0].value,
            m::StyleValue::Keyword {
                value: "none".into()
            }
        );
        // `border: var(--b, inherit)` inherits the border image, so nothing is known yet.
        let lone = expand_declaration(
            "border",
            "var(--b, inherit)",
            false,
            source("border: var(--b, inherit);"),
        );
        assert_eq!(lone.longhands.len(), 17);
        assert!(lone.omitted_longhand_resets.is_empty());
        assert!(declaration.longhands.iter().all(|longhand| matches!(
            &longhand.value,
            m::StyleValue::Unresolved { reason, .. }
                if reason == "CSS custom property substitution is required before shorthand decomposition"
        )));
        let omitted = expand_declaration("border", "1px", false, source("border: 1px;"));
        assert!(
            omitted
                .omitted_longhand_resets
                .iter()
                .any(|longhand| longhand.css_property == "border-top-style")
        );
        assert!(
            omitted
                .omitted_longhand_resets
                .iter()
                .any(|longhand| longhand.css_property == "border-top-color")
        );
    }

    #[test]
    fn border_image_shorthand_writes_every_part_and_resets_the_omitted_ones() {
        let declaration = expand_declaration(
            "border-image",
            "url(frame.png) 30 fill / 4px round",
            false,
            source("border-image: url(frame.png) 30 fill / 4px round;"),
        );
        let written = |property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .map(|longhand| longhand.value.clone())
        };
        assert!(matches!(
            written("border-image-source"),
            Some(m::StyleValue::NineSlice { .. })
        ));
        assert_eq!(written("border-image-slice"), Some(keyword("30 fill")));
        assert_eq!(written("border-image-width"), Some(keyword("4px")));
        assert_eq!(written("border-image-repeat"), Some(keyword("round")));
        assert_eq!(
            declaration
                .omitted_longhand_resets
                .iter()
                .map(|longhand| (longhand.css_property.as_str(), longhand.value.clone()))
                .collect::<Vec<_>>(),
            vec![("border-image-outset", keyword("0"))]
        );
        assert!(matches!(
            typed_value("border-image-slice", "30px"),
            m::StyleValue::Unresolved { .. }
        ));
        assert_eq!(typed_value("border-image-source", "none"), keyword("none"));
    }

    #[test]
    fn logical_border_shorthands_expand_to_logical_longhands() {
        let declaration = expand_declaration(
            "border-inline-start",
            "1px solid #ffffff",
            false,
            source("border-inline-start: 1px solid #ffffff;"),
        );
        let value = |property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .map(|longhand| longhand.value.clone())
        };
        assert_eq!(
            value("border-inline-start-width"),
            Some(m::StyleValue::Length {
                value: 1.0,
                unit: m::LengthUnit::Px,
            })
        );
        assert_eq!(
            value("border-inline-start-style"),
            Some(m::StyleValue::Keyword {
                value: "solid".into()
            })
        );
        assert!(matches!(
            value("border-inline-start-color"),
            Some(m::StyleValue::Color { value, .. }) if value == "#ffffff"
        ));
        assert!(declaration.omitted_longhand_resets.is_empty());

        let zero = expand_declaration(
            "border-inline-end",
            "0",
            false,
            source("border-inline-end: 0;"),
        );
        assert!(zero.longhands.iter().any(|longhand| {
            longhand.css_property.ends_with("inline-end-width")
                && matches!(
                    longhand.value,
                    m::StyleValue::Length {
                        value: 0.0,
                        unit: m::LengthUnit::Px,
                    }
                )
        }));
        assert!(
            zero.omitted_longhand_resets
                .iter()
                .any(|longhand| { longhand.css_property.ends_with("inline-end-style") })
        );
        assert!(
            zero.omitted_longhand_resets
                .iter()
                .any(|longhand| { longhand.css_property.ends_with("inline-end-color") })
        );

        let axis = expand_declaration(
            "border-inline",
            "2px dashed rgb(1, 2, 3)",
            false,
            source("border-inline: 2px dashed rgb(1, 2, 3);"),
        );
        for side in ["start", "end"] {
            assert!(axis.longhands.iter().any(|longhand| {
                longhand.css_property == format!("border-inline-{side}-width")
                    && matches!(
                        longhand.value,
                        m::StyleValue::Length {
                            value: 2.0,
                            unit: m::LengthUnit::Px,
                        }
                    )
            }));
            assert!(axis.longhands.iter().any(|longhand| {
                longhand.css_property == format!("border-inline-{side}-style")
                    && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "dashed")
            }));
        }

        let widths = expand_declaration(
            "border-inline-width",
            "1px 2px",
            false,
            source("border-inline-width: 1px 2px;"),
        );
        for (property, width) in [
            ("border-inline-start-width", 1.0),
            ("border-inline-end-width", 2.0),
        ] {
            assert!(widths.longhands.iter().any(|longhand| {
                longhand.css_property == property
                    && matches!(
                        longhand.value,
                        m::StyleValue::Length {
                            value,
                            unit: m::LengthUnit::Px,
                        } if value == width
                    )
            }));
        }
    }

    #[test]
    fn inset_shorthand_decomposes_when_vars_are_inside_function_components() {
        let declaration = expand_declaration(
            "inset",
            "0 0 0 calc(0px - var(--rail-space))",
            false,
            source("inset: 0 0 0 calc(0px - var(--rail-space));"),
        );
        let value = |property: &str| {
            &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        };
        for property in ["top", "right", "bottom"] {
            assert_eq!(
                value(property),
                &m::StyleValue::Length {
                    value: 0.,
                    unit: m::LengthUnit::Px,
                }
            );
        }
        assert!(matches!(
            value("left"),
            m::StyleValue::Unresolved { text, reason, .. }
                if text == "calc(0px - var(--rail-space))"
                    && reason == "CSS custom property depends on the element cascade environment"
        ));

        let top_level = expand_declaration(
            "inset",
            "0 0 0 var(--rail-space)",
            false,
            source("inset: 0 0 0 var(--rail-space);"),
        );
        assert!(top_level.longhands.iter().all(|longhand| matches!(
            &longhand.value,
            m::StyleValue::Unresolved { text, reason, .. }
                if text == "0 0 0 var(--rail-space)"
                    && reason == "CSS custom property substitution is required before shorthand decomposition"
        )));
    }

    #[test]
    fn flex_and_text_decoration_decompose_spec_forms() {
        let flex = expand_declaration("flex", "6ch", false, source("flex:6ch;"));
        let value = |declaration: &m::BuiltCssDeclaration, property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
                .clone()
        };
        assert_eq!(
            value(&flex, "flex-grow"),
            m::StyleValue::Number { value: 1.0 }
        );
        assert_eq!(
            value(&flex, "flex-shrink"),
            m::StyleValue::Number { value: 1.0 }
        );
        assert!(matches!(
            value(&flex, "flex-basis"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Ch } if value == 6.0
        ));

        let text = expand_declaration(
            "text-decoration",
            "underline dotted",
            false,
            source("text-decoration:underline dotted;"),
        );
        assert_eq!(
            value(&text, "text-decoration-line"),
            m::StyleValue::Keyword {
                value: "underline".into()
            }
        );
        assert_eq!(
            value(&text, "text-decoration-style"),
            m::StyleValue::Keyword {
                value: "dotted".into()
            }
        );

        let full = expand_declaration(
            "text-decoration",
            "overline underline #0080ff wavy 0.125em",
            false,
            source("text-decoration:overline underline #0080ff wavy 0.125em;"),
        );
        assert_eq!(
            value(&full, "text-decoration-line"),
            m::StyleValue::Keyword {
                value: "underline overline".into()
            }
        );
        assert_eq!(
            value(&full, "text-decoration-style"),
            m::StyleValue::Keyword {
                value: "wavy".into()
            }
        );
        assert_eq!(
            value(&full, "text-decoration-color"),
            m::StyleValue::Color {
                value: "#0080ff".into(),
                css: None,
            }
        );
        assert!(matches!(
            value(&full, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Em } if value == 0.125
        ));
        let omitted = expand_declaration(
            "text-decoration",
            "underline",
            false,
            source("text-decoration:underline;"),
        );
        assert!(matches!(
            value(&omitted, "text-decoration-thickness"),
            m::StyleValue::Unresolved { reason, refinement: Some(_), .. }
                if reason.contains("font metrics")
        ));

        let system = expand_declaration(
            "text-decoration",
            "underline CanvasText",
            false,
            source("text-decoration:underline CanvasText;"),
        );
        assert_eq!(
            value(&system, "text-decoration-color"),
            m::StyleValue::Keyword {
                value: "canvastext".into()
            }
        );

        let without_line = expand_declaration(
            "text-decoration",
            "wavy #0080ff 2px",
            false,
            source("text-decoration:wavy #0080ff 2px;"),
        );
        assert_eq!(
            value(&without_line, "text-decoration-line"),
            m::StyleValue::Keyword {
                value: "none".into()
            }
        );
        assert_eq!(
            value(&without_line, "text-decoration-style"),
            m::StyleValue::Keyword {
                value: "wavy".into()
            }
        );
        assert_eq!(
            value(&without_line, "text-decoration-color"),
            m::StyleValue::Color {
                value: "#0080ff".into(),
                css: None,
            }
        );
        assert!(matches!(
            value(&without_line, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
        ));

        let all_lines = expand_declaration(
            "text-decoration",
            "line-through overline underline blink wavy #0080ff 2px",
            false,
            source("text-decoration:line-through overline underline blink wavy #0080ff 2px;"),
        );
        assert!(
            matches!(
                value(&all_lines, "text-decoration-line"),
                m::StyleValue::Unresolved { ref reason, .. } if reason.contains("blink")
            ),
            "{:?}",
            value(&all_lines, "text-decoration-line")
        );
        assert_eq!(
            value(&all_lines, "text-decoration-style"),
            m::StyleValue::Keyword {
                value: "wavy".into()
            }
        );
        assert!(matches!(
            value(&all_lines, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
        ));

        let calculated = expand_declaration(
            "text-decoration",
            "underline clamp(1px, calc(1px + 1px), 3px)",
            false,
            source("text-decoration:underline clamp(1px, calc(1px + 1px), 3px);"),
        );
        assert!(matches!(
            value(&calculated, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
        ));

        let negative = expand_declaration(
            "text-decoration",
            "underline -10px",
            false,
            source("text-decoration:underline -10px;"),
        );
        assert!(matches!(
            value(&negative, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == -10.0
        ));

        let hairline = expand_declaration(
            "text-decoration",
            "underline wavy hairline #0080ff",
            false,
            source("text-decoration:underline wavy hairline #0080ff;"),
        );
        assert_eq!(
            value(&hairline, "text-decoration-line"),
            m::StyleValue::Keyword {
                value: "underline".into()
            }
        );
        assert_eq!(
            value(&hairline, "text-decoration-style"),
            m::StyleValue::Keyword {
                value: "wavy".into()
            }
        );
        assert!(
            matches!(
                value(&hairline, "text-decoration-thickness"),
                m::StyleValue::Unresolved { ref reason, .. } if reason.contains("device-pixel")
            ),
            "{:?}",
            value(&hairline, "text-decoration-thickness")
        );
        assert_eq!(
            value(&hairline, "text-decoration-color"),
            m::StyleValue::Color {
                value: "#0080ff".into(),
                css: None,
            }
        );

        let device_cmyk = expand_declaration(
            "text-decoration",
            "underline device-cmyk(0% 0% 0% 100%) 2px",
            false,
            source("text-decoration:underline device-cmyk(0% 0% 0% 100%) 2px;"),
        );
        assert_eq!(
            value(&device_cmyk, "text-decoration-line"),
            m::StyleValue::Keyword {
                value: "underline".into()
            }
        );
        assert!(matches!(
            value(&device_cmyk, "text-decoration-thickness"),
            m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
        ));
        assert!(
            matches!(
                value(&device_cmyk, "text-decoration-color"),
                m::StyleValue::Unresolved { ref reason, .. } if reason.contains("Unsupported text-decoration-color")
            ),
            "{:?}",
            value(&device_cmyk, "text-decoration-color")
        );
    }

    #[test]
    fn place_shorthands_decompose_one_and_two_values() {
        let one = expand_declaration(
            "place-items",
            "center",
            false,
            source("place-items:center;"),
        );
        let value = |declaration: &m::BuiltCssDeclaration, property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
                .clone()
        };
        assert_eq!(
            value(&one, "align-items"),
            m::StyleValue::Keyword {
                value: "center".into()
            }
        );
        assert_eq!(
            value(&one, "justify-items"),
            m::StyleValue::Keyword {
                value: "center".into()
            }
        );

        let two = expand_declaration(
            "place-self",
            "end auto",
            false,
            source("place-self:end auto;"),
        );
        assert_eq!(
            value(&two, "align-self"),
            m::StyleValue::Keyword {
                value: "end".into()
            }
        );
        assert_eq!(
            value(&two, "justify-self"),
            m::StyleValue::Keyword {
                value: "auto".into()
            }
        );

        let content = expand_declaration(
            "place-content",
            "space-between center",
            false,
            source("place-content:space-between center;"),
        );
        assert_eq!(
            value(&content, "align-content"),
            m::StyleValue::Keyword {
                value: "spaceBetween".into()
            }
        );
        assert_eq!(
            value(&content, "justify-content"),
            m::StyleValue::Keyword {
                value: "center".into()
            }
        );

        for (property, raw) in [
            ("justify-content", "stretch"),
            ("place-content", "stretch"),
            ("place-content", "center stretch"),
        ] {
            let declaration =
                expand_declaration(property, raw, false, source(&format!("{property}:{raw};")));
            assert_eq!(
                value(&declaration, "justify-content"),
                m::StyleValue::Keyword {
                    value: "stretch".into()
                }
            );
            if property == "place-content" {
                let expected = if raw == "stretch" {
                    "stretch"
                } else {
                    "center"
                };
                assert_eq!(
                    value(&declaration, "align-content"),
                    m::StyleValue::Keyword {
                        value: expected.into()
                    }
                );
            }
        }
        let invalid = expand_declaration(
            "place-content",
            "stretch baseline",
            false,
            source("place-content:stretch baseline;"),
        );
        for property in ["align-content", "justify-content"] {
            assert!(matches!(
                value(&invalid, property),
                m::StyleValue::Unresolved { .. }
            ));
        }

        let opaque = expand_declaration(
            "place-items",
            "first baseline",
            false,
            source("place-items:first baseline;"),
        );
        for property in ["align-items", "justify-items"] {
            assert!(matches!(
                value(&opaque, property),
                m::StyleValue::Unresolved { ref text, .. } if text == "first baseline"
            ));
        }
    }

    #[test]
    fn font_shorthand_copies_css_wide_keywords_and_decomposes_common_forms() {
        let declaration = expand_declaration("font", "inherit", false, source("font:inherit;"));
        for property in [
            "font-style",
            "font-size",
            "line-height",
            "font-family",
            "font-weight",
        ] {
            let value = &declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value;
            assert_eq!(
                value,
                &m::StyleValue::Keyword {
                    value: "inherit".into()
                },
                "{property}"
            );
        }

        let parsed = expand_declaration(
            "font",
            "italic bold 12px/1.5 Inter, sans-serif",
            false,
            source("font:italic bold 12px/1.5 Inter, sans-serif;"),
        );
        let value = |property: &str| {
            &parsed
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
        };
        assert_eq!(
            value("font-style"),
            &m::StyleValue::Keyword {
                value: "italic".into()
            }
        );
        assert_eq!(
            value("font-size"),
            &m::StyleValue::Length {
                value: 12.0,
                unit: m::LengthUnit::Px
            }
        );
        assert_eq!(value("line-height"), &m::StyleValue::Number { value: 1.5 });
        assert_eq!(
            value("font-family"),
            &m::StyleValue::Keyword {
                value: "Inter, sans-serif".into()
            }
        );

        let invalid = expand_declaration("font", "bold serif", false, source("font:bold serif;"));
        assert!(
            invalid
                .longhands
                .iter()
                .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. }))
        );
    }

    #[test]
    fn font_shorthand_writes_width_variant_caps_and_reset_font_shaping_inputs() {
        let parsed = expand_declaration(
            "font",
            "small-caps condensed bold 12px Inter",
            false,
            source("font:small-caps condensed bold 12px Inter;"),
        );
        assert_eq!(parsed.longhands.len(), 7, "{parsed:#?}");
        assert_eq!(parsed.omitted_longhand_resets.len(), 10, "{parsed:#?}");
        let width = parsed
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == "font-width")
            .expect("font-width longhand");
        assert!(
            matches!(&width.value, m::StyleValue::FontVariationAxes { axes }
                if axes.len() == 1 && axes[0].tag == "wdth" && (axes[0].value - 75.0).abs() < 0.000001),
            "{width:#?}"
        );
        let caps = parsed
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == "font-variant-caps")
            .expect("font-variant-caps longhand");
        assert!(
            matches!(&caps.value, m::StyleValue::FontFeatures { settings }
                if settings.len() == 1 && settings[0].tag == "smcp" && settings[0].value == 1),
            "{caps:#?}"
        );
        for property in [
            "font-feature-settings",
            "font-kerning",
            "font-optical-sizing",
            "font-variant-ligatures",
            "font-variant-numeric",
            "font-variation-settings",
        ] {
            assert!(
                parsed
                    .omitted_longhand_resets
                    .iter()
                    .any(|longhand| longhand.css_property == property),
                "missing reset {property}: {parsed:#?}"
            );
        }
    }

    #[test]
    fn font_variant_shorthand_distributes_independent_feature_groups() {
        let parsed = expand_declaration(
            "font-variant",
            "small-caps tabular-nums no-common-ligatures",
            false,
            source("font-variant:small-caps tabular-nums no-common-ligatures;"),
        );
        assert_eq!(parsed.longhands.len(), 7, "{parsed:#?}");
        let features = |property: &str| {
            parsed
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
                .clone()
        };
        assert!(
            matches!(features("font-variant-numeric"), m::StyleValue::FontFeatures { ref settings }
                if settings.iter().any(|setting| setting.tag == "tnum" && setting.value == 1))
        );
        assert!(
            matches!(features("font-variant-ligatures"), m::StyleValue::FontFeatures { ref settings }
                if settings.iter().any(|setting| setting.tag == "liga" && setting.value == 0))
        );
        assert!(
            matches!(features("font-variant-caps"), m::StyleValue::FontFeatures { ref settings }
                if settings.iter().any(|setting| setting.tag == "smcp" && setting.value == 1))
        );
        assert!(
            matches!(features("font-variant-east-asian"), m::StyleValue::Keyword { ref value } if value == "normal")
        );

        let none = expand_declaration("font-variant", "none", false, source("font-variant:none;"));
        let ligatures = none
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == "font-variant-ligatures")
            .expect("ligatures");
        assert!(
            matches!(&ligatures.value, m::StyleValue::FontFeatures { settings }
                if settings.iter().any(|setting| setting.tag == "liga" && setting.value == 0)),
            "{ligatures:#?}"
        );

        let invalid = expand_declaration(
            "font-variant",
            "tabular-nums proportional-nums",
            false,
            source("font-variant:tabular-nums proportional-nums;"),
        );
        assert!(
            invalid
                .longhands
                .iter()
                .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
            "{invalid:#?}"
        );
    }

    #[test]
    fn background_shorthand_decomposes_position_and_resets_omitted_parts() {
        let declaration = expand_declaration("background", "0 0", false, source("background:0 0;"));
        assert!(declaration.longhands.iter().any(|longhand| {
            longhand.css_property == "background-position"
                && matches!(&longhand.value, m::StyleValue::Unresolved { text, .. } if text == "0 0")
        }));
        for (property, initial) in [
            ("background-color", "#00000000"),
            ("background-image", "none"),
            ("background-repeat", "repeat"),
        ] {
            assert!(
                declaration.omitted_longhand_resets.iter().any(|longhand| {
                    longhand.css_property == property
                        && match &longhand.value {
                            m::StyleValue::Color { value, .. } => value == initial,
                            m::StyleValue::Keyword { value } => value == initial,
                            m::StyleValue::FillLayers { layers } => {
                                property == "background-image" && layers.is_empty()
                            }
                            _ => false,
                        }
                }),
                "{property}"
            );
        }
    }

    #[test]
    fn property_registrations_are_serialized_in_source_order() {
        let css = "@property --first{syntax:\"*\";inherits:false;initial-value:solid}@property --second{syntax:\"<length>\";inherits:true;initial-value:2px}.x{width:var(--second)}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.registered_properties.len(), 2);
        assert_eq!(table.registered_properties[0].name, "--first");
        assert_eq!(table.registered_properties[0].syntax, "*");
        assert!(!table.registered_properties[0].inherits);
        assert_eq!(
            table.registered_properties[0].initial_value.as_deref(),
            Some("solid")
        );
        assert_eq!(table.registered_properties[1].name, "--second");
        assert!(table.registered_properties[1].inherits);
    }

    #[test]
    fn invalid_property_registration_is_not_emitted() {
        let css = "@property --bad{syntax:\"<length>\";inherits:false}.x{width:1px}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        assert!(table.registered_properties.is_empty());
    }

    #[test]
    fn flex_shrink_zero_is_a_number_not_a_zero_length() {
        let declaration = expand_declaration("flex-shrink", "0", false, source("flex-shrink:0;"));
        assert_eq!(
            declaration.longhands[0].value,
            m::StyleValue::Number { value: 0.0 }
        );
    }

    #[test]
    fn flex_unitless_zero_after_two_factors_is_the_basis() {
        let declaration = expand_declaration("flex", "1 0 0", false, source("flex:1 0 0;"));
        let values = declaration
            .longhands
            .iter()
            .map(|longhand| (longhand.css_property.as_str(), &longhand.value))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(values["flex-grow"], &m::StyleValue::Number { value: 1.0 });
        assert_eq!(values["flex-shrink"], &m::StyleValue::Number { value: 0.0 });
        assert_eq!(
            values["flex-basis"],
            &m::StyleValue::Length {
                value: 0.0,
                unit: m::LengthUnit::Px
            }
        );
    }

    #[test]
    fn contrast_media_requires_known_consistent_keywords() {
        let active = media_condition("(PREFERS-CONTRAST: MORE) and (prefers-contrast:more)");
        assert_eq!(active.prefers_contrast, Some(m::MediaContrast::More));
        assert!(active.unsupported.is_empty());
        assert_eq!(
            media_condition("(prefers-contrast)").boolean_features,
            ["prefers-contrast"]
        );
        for query in [
            "(prefers-contrast:high)",
            "(prefers-contrast:more) and (prefers-contrast:less)",
        ] {
            assert!(!media_condition(query).unsupported.is_empty(), "{query}");
        }
        assert_eq!(
            media_condition("(forced-colors:active)").forced_colors,
            Some(m::MediaForcedColors::Active)
        );
        for q in [
            "(forced-colors:off)",
            "(forced-colors:none) and (forced-colors:active)",
        ] {
            assert!(!media_condition(q).unsupported.is_empty());
        }
        let legacy = media_condition("(hover:hover)");
        let encoded = serde_json::to_value(&legacy).expect("encode");
        assert!(encoded.get("prefersContrast").is_none());
        assert!(encoded.get("forcedColors").is_none());
        assert_eq!(
            serde_json::from_value::<m::BuiltCssMediaCondition>(encoded).expect("legacy"),
            legacy
        );
    }

    #[test]
    fn media_environment_features_are_recognized() {
        let css = "@media (height<=480px) and (width>=480px){.x{width:1px}}@media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:reduce){.x{width:2px}}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        let first = &table.rules[0].when[0];
        assert_eq!(
            first.max_height,
            Some(m::Length {
                value: 480.0,
                unit: m::LengthUnit::Px
            })
        );
        assert_eq!(
            first.min_width,
            Some(m::Length {
                value: 480.0,
                unit: m::LengthUnit::Px
            })
        );
        assert!(first.unsupported.is_empty(), "{first:?}");
        let second = &table.rules[1].when[0];
        assert_eq!(second.hover, Some(m::MediaHover::Hover));
        assert_eq!(second.pointer, Some(m::MediaPointer::Fine));
        assert_eq!(
            second.prefers_reduced_motion,
            Some(m::MediaReducedMotion::Reduce)
        );
        assert!(second.unsupported.is_empty(), "{second:?}");
    }

    #[test]
    fn range_media_and_empty_var_fallbacks_do_not_lose_rule_bodies() {
        let css = "@media (width>=40rem){.range-min{width:1px}}@media (width<=768px){.range-max{width:2px}}.empty-fallback{width:var(--missing, );color:red}.after{color:blue}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 4, "{table:?}");
        assert_eq!(
            table.rules[0].when[0].min_width,
            Some(m::Length {
                value: 40.0,
                unit: m::LengthUnit::Rem
            })
        );
        assert_eq!(
            table.rules[1].when[0].max_width,
            Some(m::Length {
                value: 768.0,
                unit: m::LengthUnit::Px
            })
        );
        assert!(
            table.rules[2]
                .declarations
                .iter()
                .any(|declaration| declaration.css_property == "width")
        );
        assert!(
            table.rules[2]
                .declarations
                .iter()
                .any(|declaration| declaration.css_property == "color")
        );
        assert_eq!(table.rules[3].selector, ".after");
    }

    #[test]
    fn word_break_preserves_css_wide_keywords_and_keeps_unsupported_values_unresolved() {
        for (raw, expected) in [
            ("BREAK-ALL", "break-all"),
            ("Break-Word", "break-word"),
            ("keep-all", "keep-all"),
            ("initial", "initial"),
            ("unset", "unset"),
        ] {
            assert!(
                matches!(typed_value("word-break", raw), m::StyleValue::Keyword { value } if value == expected)
            );
        }
        for raw in ["auto-phrase", "manual"] {
            assert!(matches!(
                typed_value("word-break", raw),
                m::StyleValue::Unresolved { .. }
            ));
        }
    }

    #[test]
    fn text_overflow_accepts_end_modes_and_keeps_unproven_strings_unresolved() {
        for (raw, expected) in [
            ("clip", "clip"),
            ("ELLIPSIS", "ellipsis"),
            ("inherit", "inherit"),
            ("unset", "unset"),
        ] {
            assert!(
                matches!(typed_value("text-overflow", raw), m::StyleValue::Keyword { value } if value == expected),
                "{raw}"
            );
        }
        assert!(matches!(
            typed_value("text-overflow", "\"..\""),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("glyph")
        ));
        assert!(matches!(
            typed_value("text-overflow", "ellipsis clip"),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("two-edge")
        ));
        assert!(matches!(
            typed_value("text-overflow", "fade"),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("fade")
        ));
    }

    #[test]
    fn typed_calculation_and_backdrop_blur_parse_bounded_values() {
        assert_eq!(
            typed_value("line-height", "calc(1.5 / 1)"),
            m::StyleValue::Number { value: 1.5 }
        );
        assert_eq!(
            typed_value("backdrop-filter", "blur(16px)"),
            m::StyleValue::Length {
                value: 16.0,
                unit: m::LengthUnit::Px
            }
        );
    }

    #[test]
    fn length_math_functions_become_typed_expressions_without_losing_eager_values() {
        assert_eq!(
            typed_value("width", "calc(10px + 2px)"),
            m::StyleValue::Length {
                value: 12.0,
                unit: m::LengthUnit::Px
            }
        );
        let mixed = typed_value("width", "min(16rem, calc((100vw - 100%) / 2 - 10px))");
        let m::StyleValue::LengthExpression { expression } = mixed else {
            panic!("mixed length math must stay typed: {mixed:?}");
        };
        assert!(matches!(expression, m::LengthExpressionNode::Min { .. }));

        let margin = expand_declaration(
            "margin",
            "calc(100% - 10px) 0",
            false,
            source("margin:calc(100% - 10px) 0"),
        );
        assert!(margin.longhands.iter().any(|longhand| {
            longhand.css_property == "margin-top"
                && matches!(longhand.value, m::StyleValue::LengthExpression { .. })
        }));

        let invalid = typed_value("width", "calc(1px + 2)");
        let m::StyleValue::Unresolved { reason, .. } = invalid else {
            panic!("type-mismatched math must stay unresolved: {invalid:?}");
        };
        assert!(reason.contains("type mismatch"), "{reason}");
        let attr = typed_value("width", "calc(attr(data-width type(<number>)) * 1px)");
        let m::StyleValue::Unresolved { reason, .. } = attr else {
            panic!("attr() math must stay unresolved: {attr:?}");
        };
        assert!(reason.contains("attr()"), "{reason}");
    }

    #[test]
    fn table_layout_and_border_spacing_parse_typed_values() {
        assert_eq!(
            typed_value("table-layout", "fixed"),
            m::StyleValue::Keyword {
                value: "fixed".into()
            }
        );
        let spacing = typed_value("border-spacing", "calc(.25rem * .5) 4px");
        let m::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } = spacing
        else {
            panic!("border-spacing must be typed: {spacing:?}");
        };
        assert!(
            matches!(
                horizontal,
                m::LengthExpressionNode::Dimension {
                    value,
                    unit: m::LengthUnit::Rem,
                } if (value - 0.125).abs() < 0.000001
            ),
            "{horizontal:?}"
        );
        assert!(
            matches!(
                vertical,
                m::LengthExpressionNode::Dimension {
                    value: 4.0,
                    unit: m::LengthUnit::Px,
                }
            ),
            "{vertical:?}"
        );
        let clamped = typed_value("border-spacing", "calc(2px - 5px)");
        assert!(
            matches!(
                clamped,
                m::StyleValue::BorderSpacing {
                    horizontal: m::LengthExpressionNode::Dimension {
                        value: 0.0,
                        unit: m::LengthUnit::Px,
                    },
                    ..
                }
            ),
            "negative calculation must clamp to zero: {clamped:?}"
        );
        let mixed = typed_value("border-spacing", "calc(1em + 2px)");
        assert!(
            matches!(mixed, m::StyleValue::BorderSpacing { .. }),
            "mixed font/absolute math must stay typed: {mixed:?}"
        );
        for invalid in ["10%", "-1px", "1px 2px 3px", "auto"] {
            assert!(
                matches!(
                    typed_value("border-spacing", invalid),
                    m::StyleValue::Unresolved { .. }
                ),
                "{invalid}"
            );
        }
    }

    #[test]
    fn table_round_trip_keeps_rules_and_declaration_metadata() {
        let css = "@layer theme { .card, .panel > .card { border: 1px solid var(--line); color: rgb(1,2,3) !important; } }\n";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.layers.len(), 1);
        assert!(table.rules.len() >= 2, "{table:#?}");
        assert!(
            table
                .rules
                .iter()
                .all(|rule| rule.layer.as_deref() == Some("theme"))
        );
        let text = serde_json::to_string(&table).expect("serialize");
        let decoded: m::BuiltCssCascade = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(decoded, table);
    }

    #[test]
    fn dotted_nested_and_anonymous_layers_follow_cascade_5_order() {
        let css = "@layer reset, ui, ui.base;\
            @layer ui.components{.a{color:#111111}}\
            @layer ui{@layer extra{.a{color:#222222}}.a{color:#333333}}\
            @layer{.a{color:#444444}}\
            @layer ui.overrides;\n\
            [data-theme=dark]{--fg:#ffffff}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        assert!(!crate::syntax::has_structural_error(
            &file.src,
            file.tree.root_node()
        ));
        let table = parse_file(&file).model;
        let names: Vec<&str> = table.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "reset",
                "ui.base",
                "ui.components",
                "ui.extra",
                "ui.overrides",
                "ui",
                "<anonymous#0>",
            ]
        );
        assert!(
            !table
                .match_limits
                .iter()
                .any(|l| l == "css-parse-error" || l == "selector-parse-error"),
            "unexpected parse limits: {:?}",
            table.match_limits
        );
        assert!(
            table
                .rules
                .iter()
                .any(|rule| rule.selector == "[data-theme=dark]" && rule.layer.is_none()),
            "rule following dotted @layer statement must be preserved intact: {:#?}",
            table.rules
        );
    }

    #[test]
    fn escaped_custom_property_names_and_grid_line_lists_parse_cleanly() {
        let css = ":root{--width-1\\/2__tok:50%}\
            .box{width:var(--width-1\\/2__tok);grid-template-columns:[main-start sidebar-end] 1fr [main-end]}\
            .track::-webkit-slider-runnable-track{border:1px solid [object Object];cursor:pointer}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        assert!(!crate::syntax::has_structural_error(
            &file.src,
            file.tree.root_node()
        ));
        let table = parse_file(&file).model;
        assert!(
            !table
                .match_limits
                .iter()
                .any(|l| l == "css-parse-error" || l == "selector-parse-error"),
            "unexpected parse limits: {:?}",
            table.match_limits
        );
        let root_rule = table
            .rules
            .iter()
            .find(|r| r.selector == ":root")
            .expect(":root rule");
        assert_eq!(root_rule.declarations[0].css_property, "--width-1\\/2__tok");
    }

    #[test]
    fn escaped_attribute_in_functional_pseudo_classes_preserves_full_selector() {
        let css = "@layer ui.base{\
            :where([class^=ui-],[class*=\\ ui-]),\
            :where([class^=ui-],[class*=\\ ui-]):before,\
            :where([class^=ui-],[class*=\\ ui-]):after{box-sizing:border-box}\
        }";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        assert!(!crate::syntax::has_structural_error(
            &file.src,
            file.tree.root_node()
        ));
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 3, "{:#?}", table.rules);
        assert!(table.rules.iter().all(|r| !r.selector_ast.parse_error));
        assert!(
            table
                .rules
                .iter()
                .all(|r| r.layer.as_deref() == Some("ui.base"))
        );
        assert!(!rule_targets_pseudo_element(&table.rules[0]));
        assert!(rule_targets_pseudo_element(&table.rules[1]));
        assert!(rule_targets_pseudo_element(&table.rules[2]));
    }

    #[test]
    fn nesting_scope_starting_style_container_and_color_functions_preserve_limits() {
        let css = ".parent{& .child{color:#112233}@media (min-width:768px){color:#223344}}\
            @scope(:root:not([data-theme=light])) to ([data-theme=light]){.scoped{color:#334455}}\
            @starting-style{.dialog{opacity:0}}\
            @container card (width>=400px){.note{display:block}}\
            @supports (color:oklch(from red l c h)){.modern{color:oklch(from red l c h)}}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        assert!(!crate::syntax::has_structural_error(
            &file.src,
            file.tree.root_node()
        ));
        let table = parse_file(&file).model;
        for expected in ["css-nesting", "@scope", "@starting-style"] {
            assert!(
                table.match_limits.iter().any(|l| l == expected),
                "missing expected limit {expected:?} in {:?}",
                table.match_limits
            );
        }
        // The container query is structured evidence instead of a blanket limit.
        assert!(!table.match_limits.iter().any(|l| l == "@container"));
        let note = table
            .rules
            .iter()
            .find(|r| r.selector == ".note")
            .expect(".note rule");
        assert_eq!(note.containers.len(), 1, "{note:#?}");
        let condition = &note.containers[0];
        assert_eq!(condition.name.as_deref(), Some("card"));
        assert_eq!(
            condition.min_width,
            Some(m::Length {
                value: 400.0,
                unit: m::LengthUnit::Px
            })
        );
        assert!(!condition.inline_size);
        assert!(condition.unsupported.is_empty(), "{condition:#?}");
        let modern = table
            .rules
            .iter()
            .find(|r| r.selector == ".modern")
            .expect(".modern rule");
        assert!(matches!(
            modern.declarations[0].longhands[0].value,
            m::StyleValue::Unresolved { .. }
        ));
    }

    #[test]
    fn empty_custom_property_values_do_not_mark_the_rule_as_a_parse_error() {
        let css =
            "*,:before,:after{--move-x: 0;--empty-a: ;--empty-b:;--scale-x: 1;--empty-final: }";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        let universal = table
            .rules
            .iter()
            .find(|r| r.selector == "*")
            .expect("universal rule");
        assert!(
            !universal
                .match_limits
                .iter()
                .any(|l| l == "css-parse-error"),
            "empty custom property values are valid CSS and must not taint sibling declarations: {universal:#?}"
        );
        assert!(
            universal
                .declarations
                .iter()
                .any(|declaration| declaration.css_property == "--move-x"),
            "{universal:#?}"
        );
    }

    #[test]
    fn unparseable_rule_keeps_sibling_rules_and_marks_affected_rule_unknown() {
        let css = ".good{color:#123456}.bad{color:}.also{padding:8px}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        assert!(crate::syntax::has_structural_error(
            &file.src,
            file.tree.root_node()
        ));
        let table = parse_file(&file).model;
        let good = table
            .rules
            .iter()
            .find(|r| r.selector == ".good")
            .expect(".good");
        assert!(good.match_limits.is_empty());
        let bad = table
            .rules
            .iter()
            .find(|r| r.selector == ".bad")
            .expect(".bad");
        assert!(bad.match_limits.iter().any(|l| l == "css-parse-error"));
        assert!(matches!(
            bad.declarations[0].longhands[0].value,
            m::StyleValue::Unresolved { .. }
        ));
        let also = table
            .rules
            .iter()
            .find(|r| r.selector == ".also")
            .expect(".also");
        assert!(also.match_limits.is_empty());
    }

    #[test]
    fn flex_direction_and_flex_flow_carry_reverse_directions() {
        let css = concat!(
            ".col-rev { flex-direction: column-reverse; }\n",
            ".row-rev { flex-direction: row-reverse; }\n",
            ".flow-col-rev { flex-flow: column-reverse wrap; }\n",
            ".flow-row-rev { flex-flow: row-reverse; }\n",
            ".flow-bad { flex-flow: row column; }\n",
        );
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        let find_longhand = |selector: &str, prop: &str| {
            table
                .rules
                .iter()
                .find(|r| r.selector == selector)
                .and_then(|r| {
                    r.declarations
                        .iter()
                        .flat_map(|d| d.longhands.iter().chain(d.omitted_longhand_resets.iter()))
                        .find(|l| l.css_property == prop)
                })
                .map(|l| l.value.clone())
        };
        assert_eq!(
            find_longhand(".col-rev", "flex-direction"),
            Some(m::StyleValue::Keyword {
                value: "column-reverse".into()
            })
        );
        assert_eq!(
            find_longhand(".row-rev", "flex-direction"),
            Some(m::StyleValue::Keyword {
                value: "row-reverse".into()
            })
        );
        assert_eq!(
            find_longhand(".flow-col-rev", "flex-direction"),
            Some(m::StyleValue::Keyword {
                value: "column-reverse".into()
            })
        );
        assert_eq!(
            find_longhand(".flow-col-rev", "flex-wrap"),
            Some(m::StyleValue::Keyword {
                value: "wrap".into()
            })
        );
        assert_eq!(
            find_longhand(".flow-row-rev", "flex-direction"),
            Some(m::StyleValue::Keyword {
                value: "row-reverse".into()
            })
        );
        assert_eq!(
            find_longhand(".flow-row-rev", "flex-wrap"),
            Some(m::StyleValue::Keyword {
                value: "nowrap".into()
            })
        );
        // `flex-flow: row column` repeats the flex-direction half of the shorthand
        // grammar, so the declaration is dropped at parse time (CSS Values 4)
        // and never reaches the cascade.
        assert_eq!(find_longhand(".flow-bad", "flex-direction"), None);
        assert_eq!(find_longhand(".flow-bad", "flex-wrap"), None);
    }

    #[test]
    fn invalid_overflow_literals_do_not_replace_either_axis() {
        let css = r#".x{overflow:clip scroll;overflow:none;overflow:hidden none!important;
            overflow-x:NONE;overflow-y:auto hidden;overflow:auto scroll hidden;
            overflow-inline:none;overflow-block:none;overflow:inherit visible}
            .y{overflow-x:auto;overflow-y:hidden;overflow:NoNe/**/ !important}"#;
        let file = crate::StylesheetFile::parse("bundle.css", css.to_owned()).expect("css");
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 2, "{:#?}", table.rules);
        for (rule, expected) in table
            .rules
            .iter()
            .zip([["clip", "scroll"], ["auto", "hidden"]])
        {
            let axes: Vec<_> = rule
                .declarations
                .iter()
                .flat_map(|d| &d.longhands)
                .collect();
            assert_eq!(axes.len(), 2, "{axes:#?}");
            for (axis, (name, keyword)) in axes
                .iter()
                .zip(["overflow-x", "overflow-y"].into_iter().zip(expected))
            {
                assert_eq!(axis.css_property, name);
                assert!(
                    matches!(&axis.value, m::StyleValue::Keyword { value } if value == keyword)
                );
            }
        }
    }

    #[test]
    fn overflow_preserves_substitution_and_unfamiliar_values() {
        // Substitution functions, CSS-wide keywords, spec-mandated legacy aliases
        // (css-overflow-3 §3 overlay) and functions outside the grammar data all stay
        // in the cascade: none of them can be proven invalid at parse time.
        for value in [
            "var(--axis, none)",
            "hidden var(--axis)",
            "env(custom, none)",
            "revert-layer",
            "overlay",
        ] {
            let css = format!(".x{{overflow:hidden;overflow:{value}}}");
            let file = crate::StylesheetFile::parse("bundle.css", css).expect("css");
            let table = parse_file(&file).model;
            assert_eq!(table.rules[0].declarations.len(), 2, "{value}");
        }
        // Identifiers and functions outside the property grammar are provably invalid
        // and drop at parse time like a browser drops them. Leniency applies only to
        // productions the grammar data itself cannot resolve, never to input tokens no
        // production mentions.
        for value in ["future-keyword", "future(none)"] {
            let css = format!(".x{{overflow:hidden;overflow:{value}}}");
            let file = crate::StylesheetFile::parse("bundle.css", css).expect("css");
            let table = parse_file(&file).model;
            assert_eq!(table.rules[0].declarations.len(), 1, "{value}");
        }
        assert!(invalid_literal_overflow(
            "overflow-x",
            r"n\6f ne ! IMPORTANT"
        ));
        assert!(!invalid_literal_overflow("--overflow", "none"));
    }

    #[test]
    fn parse_time_invalid_drops_are_recorded_as_diagnostics() {
        let css = ".x{z-index:10px;width:120px}\n.y{flex-flow:row column;color:12px}";
        let file = crate::StylesheetFile::parse("bundle.css", css.to_owned()).expect("css");
        let table = parse_file(&file);
        // Every proven-invalid declaration is dropped from the cascade and recorded as a
        // diagnostic: the drop is correct per CSS Values 4 but never silent.
        let drops = &table.drops;
        assert_eq!(drops.len(), 3, "{drops:#?}");
        for drop in drops {
            assert_eq!(drop.code, crate::INVALID_CSS_DECLARATION_CODE);
            assert!(
                drop.message.contains("invalid at parse time"),
                "{}",
                drop.message
            );
            // The position is inside the message because a built or virtual sheet
            // is generally not a file of the model, where every structured
            // diagnostic location must name one.
            assert!(drop.message.starts_with("bundle.css:"), "{}", drop.message);
        }
        assert!(drops[0].message.contains("z-index: 10px"), "{drops:#?}");
        assert!(
            drops[1].message.contains("flex-flow: row column"),
            "{drops:#?}"
        );
        assert!(drops[2].message.contains("color: 12px"), "{drops:#?}");
        // The valid declarations survive; the invalid ones never enter the cascade.
        let width = table
            .model
            .rules
            .iter()
            .flat_map(|rule| rule.declarations.iter())
            .any(|declaration| declaration.css_property == "width");
        assert!(width, "{:#?}", table.model.rules);
        for dropped in ["z-index", "flex-flow", "color"] {
            assert!(
                !table
                    .model
                    .rules
                    .iter()
                    .flat_map(|rule| rule.declarations.iter())
                    .any(|declaration| declaration.css_property == dropped),
                "{dropped} must not participate: {:#?}",
                table.model.rules
            );
        }
        // Unproven or valid values record no drop at all.
        let valid = crate::StylesheetFile::parse(
            "bundle.css",
            ".x{z-index:4;width:120px;overflow:var(--axis, none)}".to_owned(),
        )
        .expect("css");
        assert!(parse_file(&valid).drops.is_empty());
    }

    #[test]
    fn unknown_property_names_drop_at_parse_time_while_valid_names_remain() {
        let css = ".x{WIDTH:40px;webkit-user-select:none;-moz-user-select:none;definitely-unknown-dui-property:1;-webkit-user-select:none;--fixture-custom:1;accent-color:red}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        let rule = table.rules.iter().find(|r| r.selector == ".x").expect(".x");
        let names: Vec<&str> = rule
            .declarations
            .iter()
            .map(|declaration| declaration.css_property.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["width", "user-select", "--fixture-custom", "accent-color"],
            "{rule:#?}"
        );
    }

    #[test]
    fn initial_translation_requires_one_explicit_unconditional_start() {
        let file = crate::parse_stylesheet("bundle.css", r#"
            @keyframes a { 0% { transform:translateY(.75rem) } to { transform:translateY(0) } }
            @keyframes b { from { transform:translateX(5%) } to { transform:translateX(0) } }
            @keyframes c { from { transform:translateY(1px) } 0% { transform:translateY(2px) } to { transform:translateY(0) } }
            @media print { @keyframes d { from { transform:translateY(2px) } to { transform:translateY(0) } } }
            @keyframes e { from { transform:rotate(1deg) } to { transform:translateY(0) } }
        "#.into(), &mut tree_sitter::Parser::new()).expect("parse");
        let frames = parse_file(&file).model.keyframes;
        assert_eq!(frames.len(), 5);
        let start = frames[0]
            .unconditional_start_translation
            .as_ref()
            .expect("explicit start");
        assert_eq!(start.y.unit, dui_core::source_model::LengthUnit::Rem);
        assert_eq!(start.y.value, 0.75);
        assert!(
            frames[1..]
                .iter()
                .all(|frame| frame.unconditional_start_translation.is_none())
        );
    }

    // Chromium 161, a 100x60 box in a parent with `perspective: 200px`: the first end state
    // draws at -30,-30,200,120 and the second at -50,-30,200,120, not at a flat offset.
    #[test]
    fn keyframe_translations_with_depth_are_not_flat_endpoints() {
        let file = crate::parse_stylesheet("bundle.css", r#"
            @keyframes a { from { transform:translateX(1px) } to { transform:translate3d(10px, 0, 100px) } }
            @keyframes b { to { transform:translateZ(100px) } }
            @keyframes c { from { transform:translateZ(5px) } to { transform:translateX(1px) } }
            @keyframes d { from { transform:translate3d(1px, 0, 0) } to { transform:translate3d(10px, 0, 0) } }
        "#.into(), &mut tree_sitter::Parser::new()).expect("parse");
        let frames = parse_file(&file).model.keyframes;
        assert!(frames[0].unconditional_end_translation.is_none());
        assert!(frames[0].unconditional_start_translation.is_none());
        assert!(frames[1].unconditional_end_translation.is_none());
        assert!(frames[2].unconditional_start_translation.is_none());
        assert!(frames[2].unconditional_end_translation.is_some());
        assert!(frames[3].unconditional_start_translation.is_some());
        assert!(frames[3].unconditional_end_translation.is_some());
    }

    #[test]
    fn only_unconditional_single_px_endpoints_are_retained() {
        let file = crate::parse_stylesheet("bundle.css", "@keyframes a{from{opacity:0}to{transform:translateY(2000px)}} @keyframes b{100%{transform:translateX(0px)}} @media print{@keyframes c{to{transform:translateX(2px)}}} @keyframes d{to{transform:translateY(3%)}} @keyframes e{to{transform:translateX(1px)}to{transform:translateX(2px)}}".into(), &mut tree_sitter::Parser::new()).expect("parse");
        let frames = parse_file(&file).model.keyframes;
        assert_eq!(frames.len(), 5);
        assert_eq!(
            frames[0]
                .unconditional_end_translation
                .as_ref()
                .map(|v| v.y.value),
            Some(2000.0)
        );
        assert_eq!(
            frames[1]
                .unconditional_end_translation
                .as_ref()
                .map(|v| v.x.value),
            Some(0.0)
        );
        assert!(
            frames[2..]
                .iter()
                .all(|f| f.unconditional_end_translation.is_none())
        );
    }

    #[test]
    fn keyframes_extract_sorted_expanded_properties_and_unknown_custom_values() {
        let css = "@keyframes fade{from{opacity:0;margin:1px}50%{inset:2px}to{transform:translateX(1px)}}\
            @keyframes custom{to{--distance:var(--x);width:var(--distance)}}\
            @keyframes borderimage{to{border-image:url(a.png) 1}}\
            @keyframes opaque-borderimage{to{border-image:var(--image)}}\
            @keyframes outline{to{outline:1px solid red}}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.keyframes.len(), 5, "{:#?}", table.keyframes);
        let fade = &table.keyframes[0];
        assert_eq!(fade.name, "fade");
        assert!(!fade.properties_unknown);
        for property in [
            "opacity",
            "margin-top",
            "margin-right",
            "margin-bottom",
            "margin-left",
            "top",
            "right",
            "bottom",
            "left",
            "transform",
        ] {
            assert!(
                fade.properties.iter().any(|p| p == property),
                "missing {property} in {:?}",
                fade.properties
            );
        }
        let custom = &table.keyframes[1];
        assert_eq!(custom.name, "custom");
        // `var()` in a longhand value keeps the value pending but the property set is
        // still exactly the declared longhand (CSS Variables 1 §3.2).
        assert!(!custom.properties_unknown);
        assert!(custom.properties.iter().any(|p| p == "width"));
        // The border-image shorthand decomposes locally into its five longhands (CSS
        // Backgrounds 3 §6.6), with or without `var()` in the value.
        for frames in &table.keyframes[2..4] {
            assert!(!frames.properties_unknown, "{frames:#?}");
            for (property, _) in crate::border_image::LONGHANDS {
                assert!(
                    frames.properties.iter().any(|p| p == property),
                    "{frames:#?}"
                );
            }
        }
        // The outline shorthand decomposes locally into its three longhands (CSS Basic
        // User Interface 4 §3.1), so the animated property set is exactly enumerated.
        let outline = &table.keyframes[4];
        assert!(!outline.properties_unknown, "{outline:#?}");
        for property in ["outline-width", "outline-style", "outline-color"] {
            assert!(
                outline.properties.iter().any(|p| p == property),
                "missing {property} in {:?}",
                outline.properties
            );
        }
        assert!(
            !outline.properties.iter().any(|p| p == "outline-offset"),
            "the outline shorthand never writes outline-offset: {:?}",
            outline.properties
        );
    }

    #[test]
    fn grouped_keyframe_selectors_preserve_known_property_targets() {
        for (selectors, known) in [
            ("from, to", true),
            ("20%,80%", true),
            ("10%, 50%, to", true),
            ("20%,", false),
            (",to", false),
            ("20%,,to", false),
            ("20%,unknown", false),
            ("20%,40px", false),
            ("20%,101%", false),
        ] {
            let file = crate::StylesheetFile::parse(
                "bundle.css",
                format!("@keyframes change{{{selectors}{{opacity:0;transform:scale(2)}}}}"),
            )
            .expect("sheet");
            let table = parse_file(&file).model;
            let proven = table.keyframes.first().is_some_and(|frame| {
                !frame.properties_unknown && frame.properties == ["opacity", "transform"]
            });
            assert_eq!(proven, known, "{selectors}: {:?}", table.keyframes);
        }
    }

    #[test]
    fn keyframe_variable_values_do_not_change_custom_write_targets() {
        let file = crate::StylesheetFile::parse("bundle.css",
            "@keyframes reveal{from{--Gap:0px}to{--Gap:var(--size,var(--fallback,10px));opacity:1}}\
             @keyframes opaque{to{margin:var(--spacing)}}".into(),
        ).expect("stylesheet");
        let table = parse_file(&file).model;
        assert_eq!(table.keyframes[0].properties, ["--Gap", "opacity"]);
        assert!(!table.keyframes[0].properties_unknown);
        // A shorthand `var()` writes a pending-substitution value into each longhand
        // expansion enumerates, so the animated property set stays known.
        assert_eq!(
            table.keyframes[1].properties,
            ["margin-bottom", "margin-left", "margin-right", "margin-top"]
        );
        assert!(!table.keyframes[1].properties_unknown);
    }

    #[test]
    fn boolean_media_features_are_media_evidence_not_unsupported() {
        let css = "@media (prefers-reduced-motion){.a{animation:none}}\
            @media screen and (width) and (hover){.b{width:1px}}";
        let file =
            crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let table = parse_file(&file).model;
        let a = table.rules.iter().find(|r| r.selector == ".a").expect(".a");
        let reduced = a
            .when
            .iter()
            .find(|media| media.query.contains("prefers-reduced-motion"))
            .expect("reduced media");
        assert_eq!(
            reduced.boolean_features,
            vec!["prefers-reduced-motion".to_owned()]
        );
        assert!(reduced.unsupported.is_empty(), "{reduced:#?}");
        let b = table.rules.iter().find(|r| r.selector == ".b").expect(".b");
        assert_eq!(
            b.when[0].boolean_features,
            vec!["hover".to_owned(), "width".to_owned()]
        );
        assert!(b.when[0].unsupported.is_empty(), "{:#?}", b.when[0]);
    }
    #[test]
    fn columns_shorthand_expands_width_count_and_omitted_auto() {
        let declaration =
            expand_declaration("columns", "12em 3", false, source("columns: 12em 3;"));
        let longhands: Vec<(&str, &m::StyleValue)> = declaration
            .longhands
            .iter()
            .map(|longhand| (longhand.css_property.as_str(), &longhand.value))
            .collect();
        assert_eq!(longhands.len(), 2, "{longhands:?}");
        assert_eq!(longhands[0].0, "column-width");
        assert!(matches!(
            longhands[0].1,
            m::StyleValue::Length { value, unit: m::LengthUnit::Em } if (*value - 12.0).abs() < 0.0001
        ));
        assert_eq!(longhands[1].0, "column-count");
        assert!(matches!(
            longhands[1].1,
            m::StyleValue::Number { value } if (*value - 3.0).abs() < 0.0001
        ));

        let count_only = expand_declaration("columns", "3", false, source("columns: 3;"));
        assert!(count_only.longhands.iter().any(|longhand| {
            longhand.css_property == "column-width"
                && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "auto")
        }));
        let invalid = expand_declaration("columns", "3 4 5", false, source("columns: 3 4 5;"));
        assert!(
            invalid
                .longhands
                .iter()
                .all(|longhand| { matches!(&longhand.value, m::StyleValue::Unresolved { .. }) })
        );
    }
    #[test]
    fn legacy_break_inside_shorthands_accept_only_auto_and_avoid() {
        for name in ["page-break-inside", "-webkit-column-break-inside"] {
            let avoid = expand_declaration(name, "AVOID", false, source("x: AVOID;"));
            assert_eq!(avoid.css_property, name);
            assert_eq!(avoid.longhands.len(), 1, "{avoid:#?}");
            assert_eq!(avoid.longhands[0].css_property, "break-inside");
            assert!(matches!(
                &avoid.longhands[0].value,
                m::StyleValue::Keyword { value } if value == "avoid"
            ));
            for outside in ["avoid-column", "avoid-page", "avoid-region"] {
                let declaration = expand_declaration(name, outside, false, source("x: y;"));
                assert_eq!(declaration.longhands.len(), 1, "{declaration:#?}");
                assert_eq!(declaration.longhands[0].css_property, "break-inside");
                assert!(
                    matches!(
                        &declaration.longhands[0].value,
                        m::StyleValue::Unresolved { .. }
                    ),
                    "{name}: {outside} must not become a break-inside value: {declaration:#?}"
                );
            }
            let substituted = expand_declaration(name, "var(--b)", false, source("x: var(--b);"));
            assert!(matches!(
                &substituted.longhands[0].value,
                m::StyleValue::Unresolved { reason, .. }
                    if reason == "CSS custom property substitution is required before shorthand decomposition"
            ));
        }
        let standard = expand_declaration("break-inside", "avoid-column", false, source("x: y;"));
        assert!(matches!(
            &standard.longhands[0].value,
            m::StyleValue::Keyword { value } if value == "avoid-column"
        ));
    }

    #[test]
    fn container_query_boolean_logic_is_typed() {
        let plain = container_condition("(min-width: 400px) and (max-width: 800px)");
        assert_eq!(plain.logic, None, "{plain:#?}");
        assert!(plain.min_width.is_some() && plain.max_width.is_some());
        assert!(plain.unsupported.is_empty(), "{plain:#?}");

        let negated = container_condition("not (min-width: 500px)");
        let Some(m::BuiltCssContainerLogic::Not { query }) = &negated.logic else {
            panic!("not query must stay typed: {negated:#?}");
        };
        assert!(
            matches!(
                query.as_ref(),
                m::BuiltCssContainerLogic::Width {
                    min_width: Some(_),
                    ..
                }
            ),
            "{negated:#?}"
        );
        assert!(negated.min_width.is_none() && negated.max_width.is_none());

        let either = container_condition("(width > 400px) or (inline-size <= 200px)");
        let Some(m::BuiltCssContainerLogic::Or { queries }) = &either.logic else {
            panic!("or query must stay typed: {either:#?}");
        };
        assert_eq!(queries.len(), 2, "{either:#?}");
        assert!(
            queries
                .iter()
                .all(|query| matches!(query, m::BuiltCssContainerLogic::Width { .. }))
        );
        assert!(either.unsupported.is_empty(), "{either:#?}");

        let mixed = container_condition("(width > 1px) and (width < 2px) or (width < 3px)");
        assert_eq!(mixed.logic, None, "{mixed:#?}");
        assert!(
            mixed
                .unsupported
                .iter()
                .any(|reason| reason.starts_with("container-logic:")),
            "{mixed:#?}"
        );
    }

    #[test]
    fn container_query_name_preserves_identifier_case() {
        let condition = container_condition("Panel (min-width: 400px)");
        assert_eq!(condition.name.as_deref(), Some("Panel"), "{condition:#?}");
        assert!(condition.min_width.is_some(), "{condition:#?}");
        assert!(condition.unsupported.is_empty(), "{condition:#?}");

        for invalid in [
            "-1panel (min-width: 400px)",
            "1panel (min-width: 400px)",
            "default (min-width: 400px)",
            "inherit (min-width: 400px)",
            "\\6e one (min-width: 400px)",
        ] {
            let condition = container_condition(invalid);
            assert_eq!(condition.name, None, "{condition:#?}");
            assert!(!condition.unsupported.is_empty(), "{condition:#?}");
        }

        let escaped = container_condition("\\50 anel (min-width: 400px)");
        assert_eq!(escaped.name.as_deref(), Some("Panel"), "{escaped:#?}");
    }

    #[test]
    fn container_query_unsupported_conjunction_stays_typed() {
        let condition = container_condition("(min-width: 500px) and (height > 10px)");
        assert!(
            matches!(condition.logic, Some(m::BuiltCssContainerLogic::And { .. })),
            "the unsupported height conjunct must not disappear into legacy width bounds: {condition:#?}"
        );
    }

    #[test]
    fn container_query_range_strictness_and_unit_conflicts_stay_structured() {
        let strict = container_condition("(width > 400px)");
        let Some(m::BuiltCssContainerLogic::Width {
            min_width_exclusive,
            ..
        }) = &strict.logic
        else {
            panic!("a strict range must keep typed logic: {strict:#?}");
        };
        assert!(*min_width_exclusive, "{strict:#?}");
        assert!(strict.min_width.is_none(), "{strict:#?}");

        let mixed_units = container_condition("(min-width: 10px) and (min-width: 1rem)");
        assert!(
            matches!(
                mixed_units.logic,
                Some(m::BuiltCssContainerLogic::And { .. })
            ),
            "mixed units cannot be ordered before evaluation: {mixed_units:#?}"
        );
        assert!(mixed_units.min_width.is_none(), "{mixed_units:#?}");

        for invalid in [
            "(min-width > 100px)",
            "(max-inline-size < 200px)",
            "(100px = width = 100px)",
            "(100px > width < 200px)",
            "(100px = width > 50px)",
        ] {
            let condition = container_condition(invalid);
            assert!(
                condition
                    .unsupported
                    .iter()
                    .any(|reason| reason.starts_with("container-feature:")),
                "invalid range grammar must stay unsupported rather than become valid: {condition:#?}"
            );
        }

        let boolean = container_condition("(width)");
        let Some(m::BuiltCssContainerLogic::Width {
            min_width: Some(min_width),
            min_width_exclusive: true,
            ..
        }) = &boolean.logic
        else {
            panic!("boolean width is the strict nonzero width range: {boolean:#?}");
        };
        assert_eq!(min_width.value, 0.0, "{boolean:#?}");
        assert!(boolean.unsupported.is_empty(), "{boolean:#?}");

        let descending = container_condition("(100px > width >= 50px)");
        assert!(
            matches!(
                descending.logic,
                Some(m::BuiltCssContainerLogic::Width {
                    min_width: Some(_),
                    max_width: Some(_),
                    ..
                })
            ) && descending.unsupported.is_empty(),
            "mixed strict and inclusive greater-than comparisons are one valid range branch: {descending:#?}"
        );

        let equality = container_condition("(width = 400px)");
        assert!(equality.logic.is_none(), "{equality:#?}");
        assert!(
            equality.unsupported.is_empty()
                && matches!(
                    (&equality.min_width, &equality.max_width),
                    (Some(min), Some(max))
                        if min.value == 400.0 && max.value == 400.0
                ),
            "range equality is an exact inclusive lower and upper bound: {equality:#?}"
        );
    }

    #[test]
    fn container_query_unsupported_leaves_stay_inside_boolean_logic() {
        let condition = container_condition("(width > 400px) or (height > 200px)");
        let Some(m::BuiltCssContainerLogic::Or { queries }) = &condition.logic else {
            panic!("or query must stay typed: {condition:#?}");
        };
        assert!(matches!(
            queries[0],
            m::BuiltCssContainerLogic::Width { .. }
        ));
        assert!(
            matches!(&queries[1], m::BuiltCssContainerLogic::Unsupported { reason } if reason.contains("height")),
            "{condition:#?}"
        );
        assert!(
            condition
                .unsupported
                .iter()
                .any(|reason| reason.contains("height")),
            "{condition:#?}"
        );
    }

    #[test]
    fn outline_shorthand_decomposes_and_resets_only_its_three_longhands() {
        let declaration = expand_declaration(
            "outline",
            "1px solid #112233",
            false,
            source("outline: 1px solid #112233;"),
        );
        let value = |property: &str, list: &[m::BuiltCssLonghand]| {
            list.iter()
                .find(|longhand| longhand.css_property == property)
                .map(|longhand| longhand.value.clone())
        };
        assert_eq!(
            value("outline-width", &declaration.longhands),
            Some(m::StyleValue::Length {
                value: 1.0,
                unit: m::LengthUnit::Px,
            })
        );
        assert_eq!(
            value("outline-style", &declaration.longhands),
            Some(m::StyleValue::Keyword {
                value: "solid".into()
            })
        );
        assert!(matches!(
            value("outline-color", &declaration.longhands),
            Some(m::StyleValue::Color { ref value, .. }) if value == "#112233"
        ));
        assert!(declaration.omitted_longhand_resets.is_empty());
        assert!(
            declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
                .all(|longhand| longhand.css_property != "outline-offset"),
            "the outline shorthand must not write outline-offset: {declaration:#?}"
        );

        let omitted = expand_declaration("outline", "dashed", false, source("outline: dashed;"));
        assert_eq!(omitted.longhands.len(), 1);
        assert_eq!(
            value("outline-width", &omitted.omitted_longhand_resets),
            Some(m::StyleValue::Keyword {
                value: "medium".into()
            })
        );
        assert!(matches!(
            value("outline-color", &omitted.omitted_longhand_resets),
            Some(m::StyleValue::Unresolved { ref reason, .. }) if reason.contains("platform")
        ));
    }

    #[test]
    fn outline_shorthand_applies_the_auto_ambiguity_rule() {
        for raw in ["auto", "1px auto", "auto 1px"] {
            let declaration = expand_declaration("outline", raw, false, source("x: y;"));
            for property in ["outline-style", "outline-color"] {
                assert!(
                    declaration.longhands.iter().any(|longhand| {
                        longhand.css_property == property
                            && matches!(
                                &longhand.value,
                                m::StyleValue::Unresolved { text, .. } if text == "auto"
                            )
                    }),
                    "{raw} must write {property} as unresolved auto: {declaration:#?}"
                );
            }
            assert_eq!(
                declaration
                    .longhands
                    .iter()
                    .filter(|longhand| longhand.css_property == "outline-width")
                    .count(),
                usize::from(raw != "auto"),
                "{raw}: {declaration:#?}"
            );
        }

        let colored = expand_declaration("outline", "auto red", false, source("x: y;"));
        assert!(colored.longhands.iter().any(|longhand| {
            longhand.css_property == "outline-style"
                && matches!(
                    &longhand.value,
                    m::StyleValue::Unresolved { text, .. } if text == "auto"
                )
        }));
        assert!(matches!(
            colored
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == "outline-color")
                .map(|longhand| &longhand.value),
            Some(m::StyleValue::Color { .. })
        ));

        for invalid in [
            "auto solid",
            "solid auto",
            "auto auto",
            "1px solid red dashed",
        ] {
            let declaration = expand_declaration("outline", invalid, false, source("x: y;"));
            assert!(
                declaration
                    .longhands
                    .iter()
                    .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
                "{invalid}: {declaration:#?}"
            );
        }
    }

    #[test]
    fn outline_longhands_keep_platform_dependent_forms_precisely_unresolved() {
        for (property, raw, reason) in [
            ("outline-style", "auto", "platform-dependent focus ring"),
            (
                "outline-color",
                "auto",
                "platform accent color is not proven",
            ),
            ("outline-color", "invert", "retired"),
            (
                "outline-color",
                "-webkit-focus-ring-color",
                "platform focus-ring color is not proven",
            ),
            ("outline-offset", "inset", "computes to the keyword itself"),
        ] {
            let value = typed_value(property, raw);
            let m::StyleValue::Unresolved {
                text,
                reason: actual,
                ..
            } = &value
            else {
                panic!("{property}: {raw} must stay unresolved, got {value:?}");
            };
            assert_eq!(text, raw);
            assert!(
                actual.contains(reason),
                "{property}: {raw}: reason `{actual}` does not contain `{reason}`"
            );
        }
        assert_eq!(
            typed_value("outline-offset", "-2px"),
            m::StyleValue::Length {
                value: -2.0,
                unit: m::LengthUnit::Px,
            }
        );
    }

    #[test]
    fn text_wrap_shorthand_expands_mode_style_and_omitted_resets() {
        let balance =
            expand_declaration("text-wrap", "balance", false, source("text-wrap: balance;"));
        assert_eq!(balance.longhands.len(), 1, "{balance:#?}");
        assert_eq!(balance.longhands[0].css_property, "text-wrap-style");
        assert!(matches!(
            &balance.longhands[0].value,
            m::StyleValue::Keyword { value } if value == "balance"
        ));
        assert_eq!(balance.omitted_longhand_resets.len(), 1, "{balance:#?}");
        assert_eq!(
            balance.omitted_longhand_resets[0].css_property,
            "text-wrap-mode"
        );
        assert!(matches!(
            &balance.omitted_longhand_resets[0].value,
            m::StyleValue::Keyword { value } if value == "wrap"
        ));

        let nowrap = expand_declaration("text-wrap", "NOWRAP", false, source("text-wrap: NOWRAP;"));
        assert_eq!(nowrap.longhands.len(), 1, "{nowrap:#?}");
        assert_eq!(nowrap.longhands[0].css_property, "text-wrap-mode");
        assert!(matches!(
            &nowrap.longhands[0].value,
            m::StyleValue::Keyword { value } if value == "nowrap"
        ));
        assert_eq!(nowrap.omitted_longhand_resets.len(), 1, "{nowrap:#?}");
        assert_eq!(
            nowrap.omitted_longhand_resets[0].css_property,
            "text-wrap-style"
        );
        assert!(matches!(
            &nowrap.omitted_longhand_resets[0].value,
            m::StyleValue::Keyword { value } if value == "greedy"
        ));

        let both = expand_declaration(
            "text-wrap",
            "pretty nowrap",
            false,
            source("text-wrap: pretty nowrap;"),
        );
        assert_eq!(both.longhands.len(), 2, "{both:#?}");
        assert!(both.omitted_longhand_resets.is_empty(), "{both:#?}");
        assert!(both.longhands.iter().any(|longhand| {
            longhand.css_property == "text-wrap-mode"
                && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "nowrap")
        }));
        assert!(both.longhands.iter().any(|longhand| {
            longhand.css_property == "text-wrap-style"
                && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "pretty")
        }));
    }

    #[test]
    fn text_wrap_stable_is_greedy_line_breaking() {
        let declaration = expand_declaration("text-wrap", "stable", false, source("x: y;"));
        assert!(declaration.longhands.iter().any(|longhand| {
            longhand.css_property == "text-wrap-style"
                && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "greedy")
        }));
    }

    #[test]
    fn text_wrap_valid_but_unrepresentable_styles_stay_unresolved() {
        for raw in ["avoid-short-last-line", "nowrap avoid-short-last-line"] {
            let declaration = expand_declaration("text-wrap", raw, false, source("x: y;"));
            let style = declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == "text-wrap-style")
                .expect("text-wrap-style longhand");
            assert!(
                matches!(&style.value, m::StyleValue::Unresolved { .. }),
                "{raw}: {declaration:#?}"
            );
        }
        for raw in ["balance pretty", "wrap nowrap", "sideways", ""] {
            let declaration = expand_declaration("text-wrap", raw, false, source("x: y;"));
            assert!(
                declaration
                    .longhands
                    .iter()
                    .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
                "{raw}: {declaration:#?}"
            );
        }
    }
}
