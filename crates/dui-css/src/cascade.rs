//! Additive built-CSS cascade data emission. This module only records evidence; it never
//! decides the per-instance cascade.
use crate::declaration::declaration;
use crate::source::{Stylesheet, children};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub struct CascadeTable {
    pub model: m::BuiltCssCascade,
    /// Declaration file and byte range -> every logical rule participant containing that declaration.
    pub ids: BTreeMap<(String, u32, u32), Vec<String>>,
}

#[derive(Clone, Default)]
struct Context {
    layer: Option<String>,
    when: Vec<m::BuiltCssMediaCondition>,
    limits: BTreeSet<String>,
}

pub fn parse_file<S: Stylesheet + ?Sized>(file: &S) -> CascadeTable {
    let mut out = CascadeTable {
        model: m::BuiltCssCascade {
            version: 1,
            support_baseline: Some(m::BuiltCssSupportBaseline {
                engine: m::BuiltCssSupportEngine::Chromium,
                data_version: crate::supports::SUPPORT_DATA_VERSION.into(),
            }),
            layers: vec![],
            rules: vec![],
            registered_properties: vec![],
            candidate_sets: vec![],
            match_limits: vec![],
        },
        ids: BTreeMap::new(),
    };
    let mut layer_names = Vec::<String>::new();
    let mut serial = 0usize;
    let mut order = 0u32;
    walk(
        file,
        file.tree().root_node(),
        &Context::default(),
        &mut layer_names,
        &mut serial,
        &mut order,
        &mut out,
    );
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

fn walk<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    layers: &mut Vec<String>,
    serial: &mut usize,
    order: &mut u32,
    out: &mut CascadeTable,
) {
    match node.kind() {
        "stylesheet" | "block" => {
            for child in children(node) {
                walk(file, child, context, layers, serial, order, out);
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
            let mut nested = context.clone();
            nested.when.push(media_condition(query));
            if let Some(block) = children(node)
                .into_iter()
                .find(|child| child.kind() == "block")
            {
                walk(file, block, &nested, layers, serial, order, out);
            }
        }
        "supports_statement" => {
            let parts = children(node);
            let state = parts
                .iter()
                .find(|child| child.kind() != "block")
                .map(|query| crate::supports::evaluate_supports(file.text(*query)))
                .unwrap_or(crate::supports::SupportFact::Unknown);
            // A proven-false query contributes no rules. A proven-true query imposes no
            // extra uncertainty. Unknown support facts remain explicit blockers.
            if state == crate::supports::SupportFact::No {
                return;
            }
            let mut nested = context.clone();
            if state == crate::supports::SupportFact::Unknown {
                nested.limits.insert("@supports".into());
            }
            for child in parts {
                if child.kind() == "block" {
                    walk(file, child, &nested, layers, serial, order, out);
                }
            }
        }
        "scope_statement" | "container_statement" => {
            let name = if node.kind() == "scope_statement" {
                "@scope"
            } else {
                "@container"
            };
            let mut nested = context.clone();
            nested.limits.insert(name.into());
            for child in children(node) {
                walk(file, child, &nested, layers, serial, order, out);
            }
        }
        "rule_set" => rule_set(file, node, context, serial, order, out),
        "at_rule" | "postcss_statement" => {
            let text = file.text(node);
            let keyword = text
                .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
                .next()
                .unwrap_or("");
            if keyword == "@property" {
                if let Some(registration) = property_registration(file, node) {
                    out.model.registered_properties.push(registration);
                }
            } else if keyword == "@layer" {
                let before_body = text.split('{').next().unwrap_or(text);
                let names = before_body["@layer".len()..].trim().trim_end_matches(';');
                let mut selected = None;
                for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    if !layers.iter().any(|old| old == name) {
                        layers.push(name.into());
                    }
                    if selected.is_none() {
                        selected = Some(name.to_owned());
                    }
                }
                let mut nested = context.clone();
                nested.layer = selected.or_else(|| context.layer.clone());
                for child in children(node) {
                    if child.kind() == "block" {
                        walk(file, child, &nested, layers, serial, order, out);
                    }
                }
            } else if matches!(
                keyword,
                "@font-face" | "@keyframes" | "@property" | "@charset" | "@import" | "@namespace"
            ) {
                // Resource or registration blocks do not participate in element style rules.
            } else {
                let mut nested = context.clone();
                if !keyword.is_empty() {
                    nested.limits.insert(keyword.into());
                }
                for child in children(node) {
                    walk(file, child, &nested, layers, serial, order, out);
                }
            }
        }
        "import_statement"
        | "keyframes_statement"
        | "charset_statement"
        | "namespace_statement"
        | "declaration"
        | "comment" => {}
        _ => {
            let mut nested = context.clone();
            nested.limits.insert(format!("css-syntax:{}", node.kind()));
            for child in children(node) {
                walk(file, child, &nested, layers, serial, order, out);
            }
        }
    }
}

fn rule_set<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    serial: &mut usize,
    order: &mut u32,
    out: &mut CascadeTable,
) {
    let kids = children(node);
    let Some(selectors) = kids.iter().find(|child| child.kind() == "selectors") else {
        return;
    };
    let Some(block) = kids.iter().find(|child| child.kind() == "block") else {
        return;
    };
    *order += 1;
    let source_order = *order;
    let selector_group = file.text(*selectors);
    let mut declarations = Vec::new();
    for child in children(*block) {
        if child.kind() != "declaration" {
            continue;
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
        let name = if raw_name.starts_with("--") {
            raw_name.to_owned()
        } else {
            raw_name.to_ascii_lowercase()
        };
        if name.is_empty() {
            continue;
        }
        let from = m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.into(),
            location: file.loc(child),
        };
        let value = if name.starts_with("--") && value.is_empty() {
            "/**/"
        } else {
            value
        };
        declarations.push((
            (from.location.start, from.location.end),
            expand_declaration(&name, value, important, from),
        ));
    }
    if declarations.is_empty() {
        return;
    }
    for selector_text in split_selector_list(selector_group) {
        let (ast, specificity, mut selector_limits) = parse_selector(selector_text);
        for important in [false, true] {
            let selected: Vec<_> = declarations
                .iter()
                .filter(|(_, declaration)| declaration.important == important)
                .collect();
            if selected.is_empty() {
                continue;
            }
            *serial += 1;
            let id = format!("r{serial:06}");
            for ((start, end), _) in &selected {
                out.ids
                    .entry((file.path().to_owned(), *start, *end))
                    .or_default()
                    .push(id.clone());
            }
            let mut limits = context.limits.clone();
            limits.append(&mut selector_limits);
            if !ast.parse_error {
                if ast
                    .combinators
                    .iter()
                    .any(|c| *c == m::CssCombinator::AdjacentSibling)
                {
                    limits.insert("adjacent-sibling-combinator".into());
                }
                if ast
                    .combinators
                    .iter()
                    .any(|c| *c == m::CssCombinator::GeneralSibling)
                {
                    limits.insert("general-sibling-combinator".into());
                }
            }
            out.model.rules.push(m::BuiltCssRule {
                id,
                selector: selector_text.into(),
                selector_ast: ast.clone(),
                specificity,
                layer: context.layer.clone(),
                source_order,
                important,
                when: context.when.clone(),
                match_limits: limits.into_iter().collect(),
                declarations: selected
                    .into_iter()
                    .map(|(_, declaration)| declaration.clone())
                    .collect(),
            });
        }
    }
    // Nested style rules are valid modern CSS but outside the v1 evaluator contract. Keep
    // walking so their existence is represented with an explicit limit instead of absence.
    for child in children(*block) {
        if child.kind() == "rule_set" {
            let mut nested = context.clone();
            nested.limits.insert("css-nesting".into());
            rule_set(file, child, &nested, serial, order, out);
        }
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

fn media_condition(query: &str) -> m::BuiltCssMediaCondition {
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
                match value {
                    "light" => out.color_scheme = Some(m::ColorScheme::Light),
                    "dark" => out.color_scheme = Some(m::ColorScheme::Dark),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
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
            | m::StyleValue::Color { .. }
            | m::StyleValue::Number { .. }
            | m::StyleValue::Keyword { .. }
            | m::StyleValue::Tracks { .. }
            | m::StyleValue::Transforms { .. }
            | m::StyleValue::FillLayers { .. }
            | m::StyleValue::Token { .. }
            | m::StyleValue::Unresolved { .. } => None,
        }
    }
}

fn split_selector_list(text: &str) -> Vec<&str> {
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
    let mut escaped = false;
    while end < text.len() {
        let c = text[end..].chars().next().unwrap_or('\0');
        if escaped {
            escaped = false;
            end += c.len_utf8();
        } else if c == '\\' {
            escaped = true;
            end += 1;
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
    let (name, mut value) = if let Some((pos, len)) = op_pos {
        (content[..pos].trim(), Some(content[pos + len..].trim()))
    } else {
        (content.trim(), None)
    };
    let mut insensitive = false;
    if let Some(raw) = value {
        if let Some(flag) = raw.split_whitespace().last()
            && matches!(flag, "i" | "I" | "s" | "S")
            && raw.len() > flag.len()
        {
            insensitive = matches!(flag, "i" | "I");
            value = Some(raw[..raw.len() - flag.len()].trim());
        }
    }
    let value = value.map(|raw| {
        let raw = raw.trim();
        let unquoted =
            if raw.len() >= 2 && raw.starts_with(['"', '\'']) && raw.ends_with(['"', '\'']) {
                &raw[1..raw.len() - 1]
            } else {
                raw
            };
        css_unescape(unquoted)
    });
    (
        m::CssAttributeSelector {
            name: css_unescape(name),
            operator,
            value,
            case_insensitive: insensitive,
        },
        !name.is_empty(),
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
                if matches!(name.as_str(), "is" | "where" | "not" | "has") {
                    selectors = split_selector_list(arg)
                        .into_iter()
                        .map(|part| parse_selector(part).0)
                        .collect();
                }
                pos = close + 1;
            }
            if name == "has" {
                limits.insert(":has()".into());
            }
            if element {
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

pub fn parse_selector(selector: &str) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
    // Tokenize at top level, treating whitespace as descendant unless an explicit combinator follows.
    let mut pieces: Vec<(bool, String)> = Vec::new(); // true compound, false combinator text
    let mut start = 0usize;
    let mut pos = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while pos < selector.len() {
        let c = selector[pos..].chars().next().unwrap_or('\0');
        if escaped {
            escaped = false;
            pos += c.len_utf8();
            continue;
        }
        if c == '\\' {
            escaped = true;
            pos += 1;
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
                if selector[start..pos].trim().len() > 0 {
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
                if selector[start..pos].trim().len() > 0 {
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
    if selector[start..].trim().len() > 0 {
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
        parse_error: !valid,
    };
    if !valid {
        limits.insert("selector-parse-error".into());
    }
    let weight = specificity(&ast);
    (ast, weight, limits)
}

/// Returns whether the rightmost subject compound is explicitly a pseudo-element.
/// Pseudo-element boxes are not the originating element's own box, so these rules must
/// not participate in element-property candidate sets. Legacy single-colon spellings of
/// the original pseudo-elements are included; unrecognised or nested forms stay
/// conservative element candidates rather than being silently dropped.
pub fn selector_subject_is_pseudo_element(ast: &m::CssSelectorAst) -> bool {
    ast.compounds.last().is_some_and(|compound| {
        compound.pseudo_classes.iter().any(|pseudo| {
            pseudo.element
                || matches!(
                    pseudo.name.as_str(),
                    "before" | "after" | "first-line" | "first-letter" | "selection"
                )
        })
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

pub fn typed_value(css_property: &str, raw: &str) -> m::StyleValue {
    let raw = raw.trim();
    if raw.contains("var(") {
        return raw_unresolved(
            raw,
            "CSS custom property depends on the element cascade environment",
        );
    }
    if let Some((_, value)) = declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return value;
    }
    if raw.contains("calc(")
        || raw.contains("clamp(")
        || raw.contains("min(")
        || raw.contains("max(")
    {
        if (raw.starts_with("calc(") || raw.starts_with("min(") || raw.starts_with("max("))
            && let Some(value) =
                crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new())
        {
            match value {
                crate::evaluation::CalcValue::Length(length) => {
                    return m::StyleValue::Length {
                        value: length.value,
                        unit: length.unit,
                    };
                }
                crate::evaluation::CalcValue::Number(value)
                    if matches!(
                        css_property,
                        "line-height" | "opacity" | "flex-grow" | "flex-shrink" | "order"
                    ) =>
                {
                    return m::StyleValue::Number { value };
                }
                crate::evaluation::CalcValue::Number(_) => {}
            }
        }
        if let Some(value) = crate::value::length(raw) {
            return value;
        }
        return raw_unresolved(raw, "CSS calculation requires cascade-time evaluation");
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
    if let Some(value) = crate::value::color(raw) {
        return value;
    }
    if css_property == "font-family" && !raw.is_empty() && !raw.ends_with(',') {
        return m::StyleValue::Keyword {
            value: raw.split_whitespace().collect::<Vec<_>>().join(" ").into(),
        };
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

fn longhand(css_property: &str, raw: &str) -> m::BuiltCssLonghand {
    m::BuiltCssLonghand {
        css_property: css_property.into(),
        value: typed_value(css_property, raw),
    }
}

fn css_words(raw: &str) -> Vec<&str> {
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

fn css_wide_keyword(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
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
        "overflow" => Some(vec!["overflow-x", "overflow-y"]),
        "border-radius" => Some(vec![
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-right-radius",
            "border-bottom-left-radius",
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
        "border" => Some(border_sides),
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
        "flex" => Some(vec!["flex-grow", "flex-shrink", "flex-basis"]),
        "flex-flow" => Some(vec!["flex-direction", "flex-wrap"]),
        "place-items" => Some(vec!["align-items", "justify-items"]),
        "place-self" => Some(vec!["align-self", "justify-self"]),
        "place-content" => Some(vec!["align-content", "justify-content"]),
        "font" => Some(vec![
            "font-style",
            "font-weight",
            "font-size",
            "line-height",
            "font-family",
        ]),
        "text-decoration" => Some(vec![
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ]),
        "background" => Some(vec![
            "background-color",
            "background-image",
            "background-position",
            "background-size",
            "background-repeat",
            "background-origin",
            "background-clip",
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
        _ => None,
    }
}

fn named_color(word: &str) -> bool {
    const NAMES: &str = "aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen";
    NAMES.split_ascii_whitespace().any(|name| name == word)
}

fn color_like(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "transparent" | "currentcolor") || named_color(&lower) {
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
        "light-dark(",
    ] {
        if lower.starts_with(prefix) && lower.ends_with(')') && lower.len() > prefix.len() {
            return true;
        }
    }
    false
}

struct BorderParts<'a> {
    width: Option<&'a str>,
    style: Option<&'a str>,
    color: Option<&'a str>,
}

fn parse_border_parts(raw: &str) -> Option<BorderParts<'_>> {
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
        } else if matches!(lower.as_str(), "thin" | "medium" | "thick")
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

fn parse_flex<'a>(raw: &'a str) -> Option<[&'a str; 3]> {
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
            if grow.is_none() {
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
    let mut style: Option<&str> = None;
    let mut weight: Option<&str> = None;
    let mut size_index = None;
    for (index, word) in words.iter().enumerate() {
        let first = word.split('/').next().unwrap_or(word);
        if font_size_word(first) {
            size_index = Some(index);
            break;
        }
        let lower = word.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "normal"
                | "italic"
                | "oblique"
                | "small-caps"
                | "ultra-condensed"
                | "extra-condensed"
                | "condensed"
                | "semi-condensed"
                | "semi-expanded"
                | "expanded"
                | "extra-expanded"
                | "ultra-expanded"
        ) {
            if lower == "italic" || lower == "oblique" {
                if style.replace(word).is_some() {
                    return None;
                }
            }
        } else if matches!(lower.as_str(), "bold" | "bolder" | "lighter")
            || word.parse::<u16>().is_ok_and(|n| (1..=1000).contains(&n))
        {
            if weight.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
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
        ("font-style", style.unwrap_or("normal").to_owned()),
        ("font-weight", weight.unwrap_or("normal").to_owned()),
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

fn parse_text_decoration(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.is_empty() || words.len() > 4 {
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
        if matches!(
            lower.as_str(),
            "underline" | "overline" | "line-through" | "blink"
        ) {
            if line.iter().any(|old| *old == lower) {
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
        } else if lower == "auto" || lower == "from-font" || crate::value::length(word).is_some() {
            if thickness.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    if line.is_empty() {
        return None;
    }
    let line_value = if line.len() == 1 {
        line[0].clone()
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

fn parse_background(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let raw = raw.trim();
    if raw.is_empty()
        || crate::evaluation::split_top_level(raw, ',').is_none_or(|layers| layers.len() != 1)
    {
        return None;
    }
    let words = css_words(raw);
    let mut color = None;
    let mut image = None;
    let mut repeat = Vec::new();
    let mut boxes = Vec::new();
    let mut attachment = 0usize;
    let mut position = Vec::new();
    let mut size = Vec::new();
    let mut in_size = false;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if word == "/" {
            if in_size {
                return None;
            }
            in_size = true;
            continue;
        }
        if let Some(rest) = word.strip_prefix('/') {
            if in_size || rest.is_empty() {
                return None;
            }
            in_size = true;
            if crate::value::length(rest).is_some()
                || rest == "auto"
                || rest == "cover"
                || rest == "contain"
            {
                size.push(rest);
            } else {
                return None;
            }
            continue;
        }
        if in_size {
            if crate::value::length(word).is_some()
                || lower == "auto"
                || lower == "cover"
                || lower == "contain"
            {
                if size.len() >= 2 {
                    return None;
                }
                size.push(word);
                continue;
            }
            return None;
        }
        if color_like(word) {
            if color.replace(word).is_some() {
                return None;
            }
        } else if lower == "none" || lower.starts_with("url(") || lower.contains("gradient(") {
            if image.replace(word).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "repeat" | "no-repeat" | "repeat-x" | "repeat-y" | "space" | "round"
        ) {
            if repeat.len() >= 2 {
                return None;
            }
            repeat.push(word);
        } else if matches!(
            lower.as_str(),
            "border-box" | "padding-box" | "content-box" | "text"
        ) {
            if boxes.len() >= 2 {
                return None;
            }
            boxes.push(word);
        } else if matches!(lower.as_str(), "scroll" | "fixed" | "local") {
            attachment += 1;
            if attachment > 1 {
                return None;
            }
        } else if crate::value::length(word).is_some()
            || matches!(
                lower.as_str(),
                "left" | "right" | "top" | "bottom" | "center"
            )
        {
            if position.len() >= 4 {
                return None;
            }
            position.push(word);
        } else {
            return None;
        }
    }
    if position.is_empty()
        && image.is_none()
        && color.is_none()
        && repeat.is_empty()
        && boxes.is_empty()
    {
        return None;
    }
    let mut out = Vec::new();
    if let Some(value) = color {
        out.push(("background-color", value.to_owned()));
    }
    if let Some(value) = image {
        out.push(("background-image", value.to_owned()));
    }
    if !position.is_empty() {
        out.push(("background-position", position.join(" ")));
    }
    if !size.is_empty() {
        out.push(("background-size", size.join(" ")));
    }
    if !repeat.is_empty() {
        out.push(("background-repeat", repeat.join(" ")));
    }
    match boxes.len() {
        1 => {
            out.push(("background-origin", boxes[0].to_owned()));
            out.push(("background-clip", boxes[0].to_owned()));
        }
        2 => {
            out.push(("background-origin", boxes[0].to_owned()));
            out.push(("background-clip", boxes[1].to_owned()));
        }
        _ => {}
    }
    Some(out)
}

pub fn expand_declaration(
    name: &str,
    value: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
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
        let opaque = css_wide_keyword(value).is_none() && value.contains("var(");
        if let Some(keyword) = css_wide_keyword(value) {
            for property in targets {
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
            for property in targets {
                longhands.push(m::BuiltCssLonghand {
                    css_property: property.into(),
                    value: raw_unresolved(
                        value,
                        "CSS custom property substitution is required before shorthand decomposition",
                    ),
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
                let property = if name.contains("inline") {
                    format!("{base}-{part}")
                } else {
                    format!("{base}-{part}")
                };
                let token = words
                    .get(index)
                    .copied()
                    .or_else(|| words.first().copied())
                    .unwrap_or(value);
                longhands.push(longhand(&property, token));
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
            let mut direction = None;
            let mut wrap = None;
            for word in css_words(value) {
                if matches!(word, "row" | "row-reverse" | "column" | "column-reverse") {
                    direction = Some(word);
                }
                if matches!(word, "wrap" | "nowrap" | "wrap-reverse") {
                    wrap = Some(word);
                }
            }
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
        "font" => {
            if let Some(parts) = parse_font(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "font-style".into(),
                        "font-weight".into(),
                        "font-size".into(),
                        "line-height".into(),
                        "font-family".into(),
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
        P::VerticalAlign => "vertical-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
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
        P::OverflowX => "overflow-x",
        P::OverflowY => "overflow-y",
        P::Gap => "gap",
        P::RowGap => "row-gap",
        P::ColumnGap => "column-gap",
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
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::TextDecorationLine => "text-decoration-line",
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
        P::TileWidth | P::TileHeight => "background-size",
        P::BoxSizing => "box-sizing",
        P::Appearance => "appearance",
        P::WritingDirection => "direction",
        P::Isolation => "isolation",
        P::Transform => "transform",
        P::TransformOriginX | P::TransformOriginY => "transform-origin",
        P::GridColumnSpan | P::GridRowSpan | P::FontOpticalSize | P::LineSpacing => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn selector_specificity_models_where_is_not_and_pseudo_elements() {
        assert_eq!(parse_selector(":where(#a.b) p").1, [0, 0, 1]);
        assert_eq!(parse_selector(":is(#a, .b) p").1, [1, 0, 1]);
        assert_eq!(parse_selector("li:not(.x)::before").1, [0, 1, 2]);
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
    fn grid_template_tracks_parse_minmax_before_calculation_classification() {
        for property in ["grid-template-rows"] {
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
    fn border_shorthand_with_var_stays_opaque_until_substitution() {
        let declaration = expand_declaration(
            "border",
            "1px solid var(--glass-line)",
            false,
            source("border: 1px solid var(--glass-line);"),
        );
        assert_eq!(declaration.longhands.len(), 12);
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
                            m::StyleValue::Color { value } => value == initial,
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
}
