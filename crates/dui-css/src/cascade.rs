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
        "supports_statement" | "scope_statement" | "container_statement" => {
            let name = match node.kind() {
                "supports_statement" => "@supports",
                "scope_statement" => "@scope",
                _ => "@container",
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

fn split_declarations(text: &str) -> Vec<&str> {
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
        color_scheme: None,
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
            if matches!(name, "min-width" | "max-width" | "width") {
                if let Some(m::Length { value, unit }) = crate::value::length(value).into_length() {
                    let width = Some(m::Length { value, unit });
                    match name {
                        "min-width" => out.min_width = width,
                        "max-width" => out.max_width = width,
                        _ => {
                            out.min_width = width.clone();
                            out.max_width = width;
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
            } else {
                out.unsupported.push(format!("media-feature:{inner}"));
            }
        } else if let Some(range) = inner.strip_prefix("width") {
            let range = range.trim_start();
            let parsed = [">=", "<=", ">", "<", "="].into_iter().find_map(|op| {
                range.strip_prefix(op).and_then(|raw| {
                    crate::value::length(raw.trim())
                        .into_length()
                        .map(|l| (op, l))
                })
            });
            if let Some((op, length)) = parsed {
                match op {
                    ">=" => out.min_width = Some(length),
                    "<=" => out.max_width = Some(length),
                    ">" => {
                        out.min_width = Some(m::Length {
                            value: length.value.next_up(),
                            unit: length.unit,
                        })
                    }
                    "<" => {
                        out.max_width = Some(m::Length {
                            value: length.value.next_down(),
                            unit: length.unit,
                        })
                    }
                    _ => {
                        out.min_width = Some(m::Length {
                            value: length.value,
                            unit: length.unit,
                        });
                        out.max_width = Some(length);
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

pub(crate) fn parse_selector(selector: &str) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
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

fn typed_value(css_property: &str, raw: &str) -> m::StyleValue {
    let raw = raw.trim();
    if raw.contains("var(") {
        return raw_unresolved(
            raw,
            "CSS custom property depends on the element cascade environment",
        );
    }
    if css_property == "grid-template-rows"
        && let Some((_, value)) = declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return value;
    }
    if raw.contains("calc(")
        || raw.contains("clamp(")
        || raw.contains("min(")
        || raw.contains("max(")
    {
        if let Some(value) = crate::value::length(raw) {
            return value;
        }
        return raw_unresolved(raw, "CSS calculation requires cascade-time evaluation");
    }
    if let Some((_, value)) = declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return value;
    }
    if let Some(value) = crate::value::length(raw) {
        return value;
    }
    if let Some(value) = crate::value::color(raw) {
        return value;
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

fn parse_border(raw: &str) -> [Option<&str>; 3] {
    let mut width = None;
    let mut style = None;
    let mut color = None;
    for word in css_words(raw) {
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
            style = Some(word);
        } else if matches!(lower.as_str(), "thin" | "medium" | "thick")
            || crate::value::length(word).is_some()
        {
            width = Some(word);
        } else {
            // A trailing var() after width/style is the color. A solitary var() is ambiguous;
            // keep it as color evidence but unresolved as a value rather than guessing a width.
            color = Some(word);
        }
    }
    [width, style, color]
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

fn expand_declaration(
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
            let row = words.first().copied().unwrap_or(value);
            let column = words.get(1).copied().unwrap_or(row);
            longhands.push(longhand("row-gap", row));
            longhands.push(longhand("column-gap", column));
        }
        "overflow" => {
            let words = css_words(value);
            let x = words.first().copied().unwrap_or(value);
            let y = words.get(1).copied().unwrap_or(x);
            longhands.push(longhand("overflow-x", x));
            longhands.push(longhand("overflow-y", y));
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
            let [width, style, color] = parse_border(value);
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
            let words = css_words(value);
            let mut grow = None;
            let mut shrink = None;
            let mut basis = None;
            for word in words {
                if word.parse::<f64>().is_ok() {
                    if grow.is_none() {
                        grow = Some(word);
                    } else {
                        shrink = Some(word);
                    }
                } else {
                    basis = Some(word);
                }
            }
            if value.trim() == "none" {
                grow = Some("0");
                shrink = Some("0");
                basis = Some("auto");
            }
            if let Some(v) = grow {
                longhands.push(longhand("flex-grow", v));
            } else {
                resets.push(m::BuiltCssLonghand {
                    css_property: "flex-grow".into(),
                    value: typed_value("flex-grow", "1"),
                });
            }
            if let Some(v) = shrink.or(Some("1")) {
                longhands.push(longhand("flex-shrink", v));
            }
            if let Some(v) = basis {
                longhands.push(longhand("flex-basis", v));
            } else {
                resets.push(m::BuiltCssLonghand {
                    css_property: "flex-basis".into(),
                    value: typed_value("flex-basis", "0%"),
                });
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
            if let Some(keyword) = css_wide_keyword(value) {
                // CSS-wide keywords are not parsed as font grammar: the shorthand copies the
                // keyword into every longhand.
                for property in ["font-size", "line-height", "font-family", "font-weight"] {
                    longhands.push(longhand(property, keyword));
                }
            } else {
                // Keep the shorthand truthfully opaque where its grammar is richer than the local subset.
                for property in ["font-size", "line-height", "font-family", "font-weight"] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: raw_unresolved(value, "Cannot decompose font shorthand locally"),
                    });
                }
            }
        }
        "background" => {
            let mut color_token = None;
            for word in css_words(value) {
                if crate::value::color(word).is_some()
                    || word.starts_with("var(")
                    || word.eq_ignore_ascii_case("transparent")
                    || word.eq_ignore_ascii_case("currentcolor")
                {
                    color_token = Some(word);
                }
            }
            if let Some(token) = color_token {
                longhands.push(longhand("background-color", token));
            }
            for (property, initial) in [
                ("background-image", "none"),
                ("background-size", "auto"),
                ("background-position", "0% 0%"),
                ("background-repeat", "repeat"),
                ("background-origin", "padding-box"),
                ("background-clip", "border-box"),
            ] {
                resets.push(m::BuiltCssLonghand {
                    css_property: property.into(),
                    value: typed_value(property, initial),
                });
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
    fn supports_rules_are_emitted_with_explicit_match_limits() {
        let file = crate::parse_stylesheet(
            "bundle.css",
            "@supports (display: grid) { .a { color: red; } }\n".into(),
            &mut tree_sitter::Parser::new(),
        )
        .expect("css parse");
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 1);
        assert!(
            table.rules[0]
                .match_limits
                .contains(&"@supports".to_string())
        );
        assert!(table.match_limits.contains(&"@supports".to_string()));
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
    fn border_shorthand_classifies_var_as_color_and_records_only_omitted_resets() {
        let declaration = expand_declaration(
            "border",
            "1px solid var(--glass-line)",
            false,
            source("border: 1px solid var(--glass-line);"),
        );
        let value = |property: &str| {
            declaration
                .longhands
                .iter()
                .find(|longhand| longhand.css_property == property)
                .expect(property)
                .value
                .clone()
        };
        assert_eq!(
            value("border-top-width"),
            m::StyleValue::Length {
                value: 1.,
                unit: m::LengthUnit::Px
            }
        );
        assert_eq!(
            value("border-top-style"),
            m::StyleValue::Keyword {
                value: "solid".into()
            }
        );
        assert!(
            matches!(value("border-top-color"), m::StyleValue::Unresolved { ref text, .. } if text == "var(--glass-line)")
        );
        assert!(
            declaration.omitted_longhand_resets.is_empty(),
            "{:#?}",
            declaration.omitted_longhand_resets
        );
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
    fn font_shorthand_copies_css_wide_keywords_to_longhands() {
        let declaration = expand_declaration("font", "inherit", false, source("font:inherit;"));
        for property in ["font-size", "line-height", "font-family", "font-weight"] {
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

        let opaque = expand_declaration(
            "font",
            "12px/1.5 serif",
            false,
            source("font:12px/1.5 serif;"),
        );
        assert!(opaque.longhands.iter().all(|longhand| matches!(
            &longhand.value,
            m::StyleValue::Unresolved { reason, .. } if reason == "Cannot decompose font shorthand locally"
        )));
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
