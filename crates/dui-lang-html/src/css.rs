//! Browserless static HTML stylesheet extraction. This resolver is deliberately bounded:
//! unsupported selectors, values and at-rules remain explicit unresolved facts instead of guesses.
use dui_core::source_model as m;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(crate) struct CssRule {
    pub selector: String,
    pub declarations: Vec<(String, String, m::Location)>,
    pub condition: Option<m::Condition>,
    pub order: usize,
    /// Cascade layer rank. `None` is an unlayered rule. Unlayered normal declarations outrank
    /// every layer; `!important` reverses that order.
    pub layer: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Cascade {
    pub rules: Vec<CssRule>,
    pub vars: BTreeMap<String, String>,
    pub dark_vars: BTreeMap<String, String>,
    pub light_vars: BTreeMap<String, String>,
}

fn line_col(src: &str, offset: usize) -> (u32, u32) {
    let before = &src[..offset.min(src.len())];
    let line = before.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count() as u32
        + 1;
    (line, column)
}

fn location(file: &str, src: &str, start: usize, end: usize) -> m::Location {
    let (line, column) = line_col(src, start);
    m::Location {
        file: file.into(),
        line,
        column,
        start: start as u32,
        end: end as u32,
    }
}

fn blank_comments(src: &str) -> String {
    let mut out = src.to_owned();
    let mut rest = 0usize;
    while let Some(at) = src[rest..].find("/*") {
        let start = rest + at;
        let Some(end) = src[start + 2..].find("*/").map(|e| start + 2 + e + 2) else {
            break;
        };
        for (index, ch) in src[start..end].char_indices() {
            if ch != '\n' {
                let byte = start + index;
                out.replace_range(byte..byte + ch.len_utf8(), " ");
            }
        }
        rest = end;
    }
    out
}

fn split_top_level(raw: &str, delimiter: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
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
            c if c == delimiter && depth == 0 => {
                out.push(raw[start..index].trim());
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(raw[start..].trim());
    out
}

fn matching_brace(src: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in src.char_indices().skip_while(|(i, _)| *i < open) {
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
            '(' | '[' => depth += 0, // parentheses do not nest CSS blocks but may contain text
            '{' => depth += 1,
            '}' => {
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

fn width_condition(raw: &str) -> Option<m::Condition> {
    let feature = raw.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let mut min_width = None;
    let mut max_width = None;
    if let Some((name, raw_value)) = feature.split_once(':') {
        let length = parse_length(raw_value.trim())?;
        match name.trim() {
            "min-width" => min_width = Some(length),
            "max-width" => max_width = Some(length),
            _ => return None,
        }
    } else {
        return None;
    }
    Some(m::Condition {
        min_width,
        max_width,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
    })
}

fn parse_declarations(
    file: &str,
    src: &str,
    body: &str,
    body_start: usize,
) -> Vec<(String, String, m::Location)> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for part in split_top_level(body, ';') {
        let at = body[offset..]
            .find(part)
            .map(|at| offset + at)
            .unwrap_or(offset);
        offset = at + part.len() + 1;
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if name.is_empty() || value.is_empty() {
            continue;
        }
        let value_at = body[at..]
            .find(value)
            .map(|v| body_start + at + v)
            .unwrap_or(body_start + at);
        out.push((
            name.to_ascii_lowercase(),
            value.to_owned(),
            location(file, src, value_at, value_at + value.len()),
        ));
    }
    out
}

#[derive(Default)]
struct LayerBook {
    order: Vec<String>,
}

impl LayerBook {
    fn rank(&mut self, name: &str) -> u32 {
        if let Some(index) = self.order.iter().position(|existing| existing == name) {
            return index as u32;
        }
        self.order.push(name.to_owned());
        (self.order.len() - 1) as u32
    }
}

fn at_layer(src: &str, at: usize, end: usize) -> bool {
    let rest = &src[at..end];
    let Some(rest) = rest.strip_prefix("@layer") else {
        return false;
    };
    rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
}

/// `@layer` or `@layer <names>`. `@layering` and other at-rules that only share the prefix are not layers.
fn layer_prelude(prelude: &str) -> Option<&str> {
    let rest = prelude.strip_prefix("@layer")?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

fn parse_rules_in(
    file: &str,
    src: &str,
    mut at: usize,
    end: usize,
    inherited: Option<m::Condition>,
    layer: Option<u32>,
    layers: &mut LayerBook,
    rules: &mut Vec<CssRule>,
) {
    while at < end {
        while at < end && src.as_bytes()[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= end {
            break;
        }
        // `@import` and other brace-less at-rules must not swallow the following block.
        if src[at..end].starts_with('@')
            && !at_layer(src, at, end)
            && let Some(semi) = src[at..end].find(';')
            && src[at..end].find('{').is_none_or(|brace| semi < brace)
        {
            at += semi + 1;
            continue;
        }
        // `@layer a, b;` establishes order and does not wrap declarations.
        // A layer nested inside another layer is not a flat name. Leave it unresolved.
        if at_layer(src, at, end) {
            let mut cursor = at + "@layer".len();
            while cursor < end && src.as_bytes()[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < end && src.as_bytes()[cursor] != b'{' {
                if let Some(rel) = src[cursor..end].find([';', '{']) {
                    let stop = cursor + rel;
                    if src.as_bytes()[stop] == b';' {
                        if layer.is_none() {
                            for name in src[cursor..stop].split(',') {
                                let name = name.trim();
                                if !name.is_empty() {
                                    let _ = layers.rank(name);
                                }
                            }
                        }
                        at = stop + 1;
                        continue;
                    }
                }
            }
            if layer.is_some() {
                let Some(open_rel) = src[at..end].find('{') else {
                    break;
                };
                let open = at + open_rel;
                let Some(close) = matching_brace(src, open).filter(|close| *close <= end) else {
                    break;
                };
                at = close + 1;
                continue;
            }
        }
        let Some(open_rel) = src[at..end].find('{') else {
            break;
        };
        let open = at + open_rel;
        let prelude = src[at..open].trim();
        let Some(close) = matching_brace(src, open).filter(|close| *close <= end) else {
            break;
        };
        let body_start = open + 1;
        let body = &src[body_start..close];
        if prelude.starts_with("@media") {
            if let Some(condition) = width_condition(prelude.trim_start_matches("@media").trim()) {
                let merged = merge_condition(inherited.as_ref(), condition);
                parse_rules_in(file, src, body_start, close, merged, layer, layers, rules);
            }
        } else if let Some(name) = layer_prelude(prelude) {
            let name = name.trim();
            let names: Vec<&str> = name
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect();
            // A block names one layer. `@layer a, b { ... }` is invalid in CSS and applies nothing.
            let nested = if names.is_empty() {
                Some(layers.rank(&format!("anonymous-{}", layers.order.len())))
            } else if names.len() == 1 {
                Some(layers.rank(names[0]))
            } else {
                None
            };
            if let Some(nested) = nested {
                parse_rules_in(
                    file,
                    src,
                    body_start,
                    close,
                    inherited.clone(),
                    Some(nested),
                    layers,
                    rules,
                );
            }
        } else if prelude.starts_with('@') {
            // Supports, keyframes and font faces stay explicit gaps. A supports query is not
            // assumed true, and a font face is not a painted element rule.
        } else if !prelude.is_empty() {
            let declarations = parse_declarations(file, src, body, body_start);
            if !declarations.is_empty() {
                rules.push(CssRule {
                    selector: prelude.to_owned(),
                    declarations,
                    condition: inherited.clone(),
                    order: rules.len(),
                    layer,
                });
            }
        }
        at = close + 1;
    }
}

fn merge_condition(base: Option<&m::Condition>, next: m::Condition) -> Option<m::Condition> {
    let mut out = base.cloned().unwrap_or(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
    });
    if let Some(width) = next.min_width {
        out.min_width = Some(match out.min_width {
            Some(current) if current.value >= width.value => current,
            _ => width,
        });
    }
    if let Some(width) = next.max_width {
        out.max_width = Some(match out.max_width {
            Some(current) if current.value <= width.value => current,
            _ => width,
        });
    }
    Some(out)
}

/// Parse the declaration list of an HTML `style` attribute. Locations point at the owning
/// attribute because schema v1 records source locations, not synthetic sub-attribute offsets.
pub(crate) fn inline_declarations(
    file: &str,
    src: &str,
    owner: m::Location,
) -> Vec<(String, String, m::Location)> {
    let mut out = Vec::new();
    for part in split_top_level(src, ';') {
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_owned();
        if !name.is_empty() && !value.is_empty() {
            out.push((name, value, owner.clone()));
        }
    }
    let _ = file;
    out
}

/// One document's stylesheets. Layer ranks and source order continue across files so a later
/// linked sheet cannot reuse rank 0 or restart `rule.order` at 0.
#[derive(Default)]
pub(crate) struct StylesheetSession {
    layers: LayerBook,
    rules: Vec<CssRule>,
}

impl StylesheetSession {
    pub(crate) fn parse(&mut self, file: &str, src: &str) {
        let clean = blank_comments(src);
        parse_rules_in(
            file,
            &clean,
            0,
            clean.len(),
            None,
            None,
            &mut self.layers,
            &mut self.rules,
        );
    }

    pub(crate) fn finish(self) -> Vec<CssRule> {
        self.rules
    }
}

pub(crate) fn parse_stylesheet(file: &str, src: &str) -> Vec<CssRule> {
    let mut session = StylesheetSession::default();
    session.parse(file, src);
    // Locations were computed against the comment-preserving byte layout. Because blanking is
    // byte-for-byte for ASCII CSS and whitespace-only otherwise, these are stable source facts.
    session.finish()
}

#[derive(Clone, Debug, Default)]
struct SimpleSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<(String, Option<String>)>,
    root: bool,
    first_child: bool,
    last_child: bool,
    unsupported: bool,
}

#[derive(Clone, Debug)]
struct SelectorPart {
    combinator: Option<char>,
    simple: SimpleSelector,
    specificity: (u32, u32, u32),
}

/// Read one CSS identifier, turning escapes such as `\(` into the character they name.
fn read_css_ident(raw: &str, mut at: usize) -> (String, usize) {
    let bytes = raw.as_bytes();
    let mut out = String::new();
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 1;
            if at >= bytes.len() {
                break;
            }
            if bytes[at].is_ascii_hexdigit() {
                let start = at;
                while at < bytes.len() && at - start < 6 && bytes[at].is_ascii_hexdigit() {
                    at += 1;
                }
                let code = u32::from_str_radix(&raw[start..at], 16).unwrap_or(0);
                if let Some(ch) = char::from_u32(code) {
                    out.push(ch);
                }
                if at < bytes.len() && bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                continue;
            }
            let ch = raw[at..].chars().next().unwrap_or('\u{FFFD}');
            out.push(ch);
            at += ch.len_utf8();
            continue;
        }
        let ch = raw[at..].chars().next().unwrap_or('\u{FFFD}');
        if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            break;
        }
        out.push(ch);
        at += ch.len_utf8();
    }
    (out, at)
}

fn parse_simple(raw: &str) -> SimpleSelector {
    let mut out = SimpleSelector::default();
    let bytes = raw.as_bytes();
    let mut at = 0usize;
    if raw.starts_with('*') {
        at = 1;
    } else if bytes.first().is_some_and(|b| b.is_ascii_alphabetic()) {
        let end = raw
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .unwrap_or(raw.len());
        out.tag = Some(raw[..end].to_ascii_lowercase());
        at = end;
    }
    while at < raw.len() {
        let rest = &raw[at..];
        if rest.starts_with('.') {
            let (class, next) = read_css_ident(raw, at + 1);
            if class.is_empty() {
                out.unsupported = true;
                break;
            }
            out.classes.push(class);
            at = next;
        } else if rest.starts_with('#') {
            let tail = &rest[1..];
            let end = tail
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                .unwrap_or(tail.len());
            out.id = Some(tail[..end].to_owned());
            at += end + 1;
        } else if rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                out.unsupported = true;
                break;
            };
            let inner = rest[1..end].trim();
            if let Some((name, value)) = inner.split_once('=') {
                out.attrs.push((
                    name.trim().to_owned(),
                    Some(value.trim().trim_matches(['"', '\'']).to_owned()),
                ));
            } else {
                out.attrs.push((inner.to_owned(), None));
            }
            at += end + 1;
        } else if rest.starts_with("::") {
            out.unsupported = true;
            break;
        } else if rest.starts_with(":root") {
            out.root = true;
            at += 5;
        } else if rest.starts_with(":first-child") {
            out.first_child = true;
            at += 12;
        } else if rest.starts_with(":last-child") {
            out.last_child = true;
            at += 11;
        } else if rest.starts_with(":hover")
            || rest.starts_with(":focus")
            || rest.starts_with(":active")
            || rest.starts_with(":disabled")
        {
            // Static source extraction never assumes an interaction.
            out.unsupported = true;
            break;
        } else if rest.starts_with(':') {
            out.unsupported = true;
            break;
        } else {
            out.unsupported = true;
            break;
        }
    }
    out
}

fn parse_selector(raw: &str) -> Option<Vec<SelectorPart>> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut combinator = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut pending_space = false;
    let mut at = 0usize;
    let chars: Vec<(usize, char)> = raw.char_indices().collect();
    while at < chars.len() {
        let (index, c) = chars[at];
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            at += 1;
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '>' | '+' | '~' if depth == 0 => {
                let text = raw[start..index].trim();
                if !text.is_empty() {
                    let simple = parse_simple(text);
                    parts.push((combinator, text, simple));
                }
                combinator = Some(c);
                start = index + 1;
                pending_space = false;
            }
            c if c.is_ascii_whitespace() && depth == 0 => {
                let text = raw[start..index].trim();
                if !text.is_empty() {
                    let simple = parse_simple(text);
                    parts.push((combinator, text, simple));
                    combinator = Some(' ');
                    start = index + c.len_utf8();
                }
                pending_space = true;
            }
            _ => {
                if pending_space {
                    start = index;
                    pending_space = false;
                }
            }
        }
        at += 1;
    }
    let text = raw[start..].trim();
    if !text.is_empty() {
        let simple = parse_simple(text);
        parts.push((combinator, text, simple));
    }
    if parts.iter().any(|(_, _, simple)| simple.unsupported) {
        return None;
    }
    let mut out = Vec::new();
    for (combinator, _, simple) in parts {
        let specificity = (
            u32::from(simple.id.is_some()),
            (simple.classes.len() + simple.attrs.len()) as u32,
            u32::from(simple.tag.is_some()),
        );
        out.push(SelectorPart {
            combinator,
            simple,
            specificity,
        });
    }
    (!out.is_empty()).then_some(out)
}

pub(crate) trait ElementFacts {
    fn tag(&self, index: usize) -> &str;
    fn attr(&self, index: usize, name: &str) -> Option<&str>;
    fn parent(&self, index: usize) -> Option<usize>;
    fn element_siblings(&self, index: usize) -> Vec<usize>;
}

fn matches_simple<E: ElementFacts>(dom: &E, index: usize, simple: &SimpleSelector) -> bool {
    if simple.root && dom.tag(index) != "html" {
        return false;
    }
    if let Some(tag) = &simple.tag
        && dom.tag(index) != tag
    {
        return false;
    }
    if let Some(id) = &simple.id
        && dom.attr(index, "id") != Some(id.as_str())
    {
        return false;
    }
    for class in &simple.classes {
        let matches = dom
            .attr(index, "class")
            .is_some_and(|value| value.split_ascii_whitespace().any(|part| part == class));
        if !matches {
            return false;
        }
    }
    for (name, expected) in &simple.attrs {
        match (dom.attr(index, name), expected) {
            (Some(_), None) => {}
            (Some(actual), Some(expected)) if actual == expected => {}
            _ => return false,
        }
    }
    if simple.first_child || simple.last_child {
        let siblings = dom.element_siblings(index);
        if simple.first_child && siblings.first().copied() != Some(index) {
            return false;
        }
        if simple.last_child && siblings.last().copied() != Some(index) {
            return false;
        }
    }
    !simple.unsupported
}

fn matches_part<E: ElementFacts>(dom: &E, index: usize, parts: &[SelectorPart], at: usize) -> bool {
    if !matches_simple(dom, index, &parts[at].simple) {
        return false;
    }
    if at == 0 {
        return true;
    }
    match parts[at].combinator.unwrap_or(' ') {
        '>' => dom
            .parent(index)
            .is_some_and(|parent| matches_part(dom, parent, parts, at - 1)),
        ' ' => {
            let mut parent = dom.parent(index);
            while let Some(candidate) = parent {
                if matches_part(dom, candidate, parts, at - 1) {
                    return true;
                }
                parent = dom.parent(candidate);
            }
            false
        }
        _ => false,
    }
}

fn selector_match<E: ElementFacts>(
    dom: &E,
    index: usize,
    selector: &str,
) -> Option<(u32, u32, u32)> {
    let mut best = None;
    for alternative in split_top_level(selector, ',') {
        if let Some(parts) = parse_selector(alternative)
            && matches_part(dom, index, &parts, parts.len() - 1)
        {
            let specificity = parts.iter().fold((0, 0, 0), |acc, part| {
                (
                    acc.0 + part.specificity.0,
                    acc.1 + part.specificity.1,
                    acc.2 + part.specificity.2,
                )
            });
            best = Some(best.map_or(specificity, |old| std::cmp::max(old, specificity)));
        }
    }
    best
}

fn declaration_important(value: &str) -> bool {
    let trimmed = value.trim();
    let Some((body, flag)) = trimmed.rsplit_once('!') else {
        return false;
    };
    flag.trim().eq_ignore_ascii_case("important") && !body.contains('"') && !body.contains('\'')
}

fn strip_importance(value: &str) -> &str {
    let trimmed = value.trim();
    if declaration_important(trimmed) {
        trimmed
            .rsplit_once('!')
            .map(|(body, _)| body.trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    }
}

fn cascade_prefers(
    new_layer: Option<u32>,
    new_specificity: (u32, u32, u32),
    new_order: usize,
    new_important: bool,
    old_layer: Option<u32>,
    old_specificity: (u32, u32, u32),
    old_order: usize,
    old_important: bool,
) -> bool {
    if new_important != old_important {
        return new_important;
    }
    // Unlayered styles sort after every declared layer. Importance reverses layer order, so an
    // earlier layer's `!important` beats a later one, and a layered `!important` beats an
    // unlayered one.
    let rank = |layer: Option<u32>| {
        let base = layer.map(|value| value as i64).unwrap_or(i64::MAX);
        if new_important { -base } else { base }
    };
    let new_rank = rank(new_layer);
    let old_rank = rank(old_layer);
    if new_rank != old_rank {
        return new_rank > old_rank;
    }
    if new_specificity != old_specificity {
        return new_specificity > old_specificity;
    }
    new_order >= old_order
}

impl Cascade {
    pub(crate) fn new(rules: Vec<CssRule>) -> Self {
        let mut cascade = Self {
            rules,
            ..Default::default()
        };
        cascade.collect_vars();
        cascade
    }

    fn collect_vars(&mut self) {
        #[derive(Clone)]
        struct Winner {
            value: String,
            layer: Option<u32>,
            specificity: (u32, u32, u32),
            order: usize,
            important: bool,
        }
        let mut vars = BTreeMap::<String, Winner>::new();
        let mut light_vars = BTreeMap::<String, Winner>::new();
        let mut dark_vars = BTreeMap::<String, Winner>::new();
        let consider = |map: &mut BTreeMap<String, Winner>, name: &str, winner: Winner| {
            let replace = map.get(name).is_none_or(|old| {
                cascade_prefers(
                    winner.layer,
                    winner.specificity,
                    winner.order,
                    winner.important,
                    old.layer,
                    old.specificity,
                    old.order,
                    old.important,
                )
            });
            if replace {
                map.insert(name.to_owned(), winner);
            }
        };
        for rule in &self.rules {
            let specificity = split_top_level(&rule.selector, ',')
                .into_iter()
                .filter_map(|alternative| parse_selector(alternative.trim()))
                .map(|parts| {
                    parts.iter().fold((0, 0, 0), |acc, part| {
                        (
                            acc.0 + part.specificity.0,
                            acc.1 + part.specificity.1,
                            acc.2 + part.specificity.2,
                        )
                    })
                })
                .max()
                .unwrap_or((0, 0, 0));
            let root = split_top_level(&rule.selector, ',').iter().any(|s| {
                let s = s.trim();
                s == ":root" || s == "html" || s.starts_with(":root")
            });
            let light = rule.selector.contains("[data-theme=\"light\"]")
                || rule.selector.contains("[data-theme=light]");
            let dark = rule.selector.contains("[data-theme=\"dark\"]")
                || rule.selector.contains("[data-theme=dark]");
            for (name, value, _) in &rule.declarations {
                if !name.starts_with("--") {
                    continue;
                }
                let winner = Winner {
                    value: strip_importance(value).to_owned(),
                    layer: rule.layer,
                    specificity,
                    order: rule.order,
                    important: declaration_important(value),
                };
                if root {
                    consider(&mut vars, name, winner.clone());
                }
                if light {
                    consider(&mut light_vars, name, winner.clone());
                }
                if dark {
                    consider(&mut dark_vars, name, winner);
                }
            }
        }
        self.vars = vars
            .into_iter()
            .map(|(name, winner)| (name, winner.value))
            .collect();
        self.light_vars = light_vars
            .into_iter()
            .map(|(name, winner)| (name, winner.value))
            .collect();
        self.dark_vars = dark_vars
            .into_iter()
            .map(|(name, winner)| (name, winner.value))
            .collect();
    }

    pub(crate) fn resolve_vars(&self, raw: &str, dark: bool) -> Option<String> {
        self.resolve_vars_depth(raw, dark, 0)
    }

    fn resolve_vars_depth(&self, raw: &str, dark: bool, depth: usize) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let mut out = String::new();
        let mut rest = raw;
        while let Some(at) = rest.find("var(") {
            out.push_str(&rest[..at]);
            let after = &rest[at + 4..];
            let Some(end) = after.find(')') else {
                return None;
            };
            let inner = &after[..end];
            let parts = split_top_level(inner, ',');
            let name = parts.first().copied().unwrap_or_default().trim();
            let themed = if dark {
                &self.dark_vars
            } else {
                &self.light_vars
            };
            let fallback = parts.get(1).map(|v| (*v).to_owned());
            let value = themed
                .get(name)
                .or_else(|| self.vars.get(name))
                .or(fallback.as_ref());
            let Some(value) = value else {
                return None;
            };
            out.push_str(&self.resolve_vars_depth(value.trim(), dark, depth + 1)?);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Some(out)
    }

    pub(crate) fn winning_declarations<'a, E: ElementFacts>(
        &'a self,
        dom: &E,
        index: usize,
    ) -> Vec<(
        &'a CssRule,
        &'a (String, String, m::Location),
        (u32, u32, u32),
    )> {
        let mut winners: BTreeMap<
            String,
            (&CssRule, &(String, String, m::Location), (u32, u32, u32)),
        > = BTreeMap::new();
        for rule in &self.rules {
            let Some(specificity) = selector_match(dom, index, &rule.selector) else {
                continue;
            };
            for declaration in &rule.declarations {
                let name = &declaration.0;
                if name.starts_with("--") {
                    continue;
                }
                let replace = winners
                    .get(name)
                    .is_none_or(|(old_rule, old_declaration, old)| {
                        cascade_prefers(
                            rule.layer,
                            specificity,
                            rule.order,
                            declaration_important(&declaration.1),
                            old_rule.layer,
                            *old,
                            old_rule.order,
                            declaration_important(&old_declaration.1),
                        )
                    });
                if replace {
                    winners.insert(name.clone(), (rule, declaration, specificity));
                }
            }
        }
        let mut out: Vec<_> = winners.into_values().collect();
        out.sort_by_key(|(rule, _, _)| rule.order);
        out
    }
}

fn parse_length(raw: &str) -> Option<m::Length> {
    let raw = raw.trim();
    if raw.starts_with("calc(") {
        return eval_calc_length(raw);
    }
    parse_length_unit(raw)
}

fn parse_length_unit(raw: &str) -> Option<m::Length> {
    let raw = raw.trim();
    if raw == "0" {
        return Some(m::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", m::LengthUnit::Svw),
        ("svh", m::LengthUnit::Svh),
        ("lvw", m::LengthUnit::Lvw),
        ("lvh", m::LengthUnit::Lvh),
        ("dvw", m::LengthUnit::Dvw),
        ("dvh", m::LengthUnit::Dvh),
        ("vmin", m::LengthUnit::Vmin),
        ("vmax", m::LengthUnit::Vmax),
        ("vw", m::LengthUnit::Vw),
        ("vh", m::LengthUnit::Vh),
        ("rem", m::LengthUnit::Rem),
        ("em", m::LengthUnit::Em),
        ("px", m::LengthUnit::Px),
        ("pt", m::LengthUnit::Pt),
        ("%", m::LengthUnit::Percent),
    ] {
        if let Some(value) = raw
            .strip_suffix(suffix)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
        {
            return Some(m::Length { value, unit });
        }
    }
    None
}

fn split_calc_op(raw: &str) -> Option<(&str, char, &str)> {
    let mut depth = 0usize;
    let bytes = raw.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'*' | b'/' if depth == 0 => {
                return Some((&raw[..index], bytes[index] as char, &raw[index + 1..]));
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn eval_calc_length(raw: &str) -> Option<m::Length> {
    let inner = raw.trim().strip_prefix("calc(")?.strip_suffix(')')?.trim();
    let (left, op, right) = split_calc_op(inner)?;
    let left = left.trim();
    let right = right.trim();
    let (length, number) = if op == '*' {
        if let Ok(number) = right.parse::<f64>() {
            (parse_length(left)?, number)
        } else if let Ok(number) = left.parse::<f64>() {
            (parse_length(right)?, number)
        } else {
            return None;
        }
    } else {
        let number = right.parse::<f64>().ok()?;
        if number == 0. {
            return None;
        }
        (parse_length(left)?, number)
    };
    let value = if op == '*' {
        length.value * number
    } else {
        length.value / number
    };
    value.is_finite().then_some(m::Length {
        value,
        unit: length.unit,
    })
}

fn length_value(raw: &str) -> Option<m::StyleValue> {
    let raw = raw.trim();
    if raw.starts_with("clamp(") && raw.ends_with(')') {
        let inner = &raw[6..raw.len() - 1];
        let parts = split_top_level(inner, ',');
        if let [min, preferred, max] = parts.as_slice() {
            return Some(m::StyleValue::Clamp {
                min: parse_length(min)?,
                preferred: parse_length(preferred)?,
                max: parse_length(max)?,
            });
        }
        return None;
    }
    parse_length(raw).map(|length| m::StyleValue::Length {
        value: length.value,
        unit: length.unit,
    })
}

pub(crate) fn color(raw: &str) -> Option<m::StyleValue> {
    let raw = raw.trim();
    if let Some(hex) = raw.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let expanded = match hex.len() {
            3 | 4 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => hex.to_ascii_lowercase(),
            _ => return None,
        };
        return Some(m::StyleValue::Color {
            value: format!("#{expanded}"),
        });
    }
    if raw.eq_ignore_ascii_case("transparent") {
        return Some(m::StyleValue::Color {
            value: "#00000000".into(),
        });
    }
    let named = match raw.to_ascii_lowercase().as_str() {
        "black" => Some("#000000"),
        "white" => Some("#ffffff"),
        "red" => Some("#ff0000"),
        "blue" => Some("#0000ff"),
        "green" => Some("#008000"),
        "inherit" => {
            return Some(m::StyleValue::Keyword {
                value: "inherit".into(),
            });
        }
        _ => None,
    };
    if let Some(hex) = named {
        return Some(m::StyleValue::Color { value: hex.into() });
    }
    if (raw.starts_with("rgb(") || raw.starts_with("rgba(")) && raw.ends_with(')') {
        let inner = &raw[raw.find('(')? + 1..raw.len() - 1];
        let parts: Vec<_> = inner
            .split(|c| c == ',' || c == '/' || c == ' ')
            .filter(|part| !part.trim().is_empty())
            .collect();
        if parts.len() >= 3 {
            let mut channels = Vec::new();
            for part in &parts[..3] {
                let value = if let Some(percent) = part.strip_suffix('%') {
                    percent.parse::<f64>().ok()? * 2.55
                } else {
                    part.parse::<f64>().ok()?
                };
                channels.push(value.round().clamp(0., 255.) as u8);
            }
            let alpha = if let Some(alpha) = parts.get(3) {
                let value = if let Some(percent) = alpha.strip_suffix('%') {
                    percent.parse::<f64>().ok()? / 100.
                } else {
                    alpha.parse::<f64>().ok()?
                };
                Some((value.clamp(0., 1.) * 255.).round() as u8)
            } else {
                None
            };
            let mut value = format!("#{:02x}{:02x}{:02x}", channels[0], channels[1], channels[2]);
            if let Some(alpha) = alpha {
                value.push_str(&format!("{alpha:02x}"));
            }
            return Some(m::StyleValue::Color { value });
        }
    }
    if raw.starts_with("color-mix(") && raw.ends_with(')') {
        // Bounded form used by the static resolver: color-mix(in srgb, COLOR N%, transparent).
        let inner = &raw[10..raw.len() - 1];
        let parts = split_top_level(inner, ',');
        if parts.len() == 3 && parts[0].trim() == "in srgb" && parts[2].trim() == "transparent" {
            let mix = parts[1].trim();
            let (base, weight) = mix.rsplit_once(' ')?;
            let fraction = weight.strip_suffix('%')?.parse::<f64>().ok()? / 100.;
            let base = color(base)?;
            if let m::StyleValue::Color { value } = base {
                let alpha = if value.len() == 9 {
                    u8::from_str_radix(&value[7..], 16).ok()?
                } else {
                    255
                };
                return Some(m::StyleValue::Color {
                    value: format!(
                        "{}{:02x}",
                        &value[..7],
                        (f64::from(alpha) * fraction).round() as u8
                    ),
                });
            }
        }
    }
    if let Some(value) = oklch_color(raw) {
        return Some(value);
    }
    None
}

fn oklch_color(raw: &str) -> Option<m::StyleValue> {
    let raw = raw.trim();
    if !raw.to_ascii_lowercase().starts_with("oklch(") || !raw.ends_with(')') {
        return None;
    }
    let inner = raw[6..raw.len() - 1].trim();
    let (body, alpha) = if let Some(slash) = inner.rfind('/') {
        (
            inner[..slash].trim(),
            Some(parse_alpha(inner[slash + 1..].trim())?),
        )
    } else {
        (inner, None)
    };
    let parts: Vec<_> = body.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let lightness = if let Some(percent) = parts[0].strip_suffix('%') {
        percent.parse::<f64>().ok()? / 100.
    } else {
        parts[0].parse::<f64>().ok()?
    };
    let chroma = parts[1].parse::<f64>().ok()?;
    let hue = parts[2].trim_end_matches("deg").parse::<f64>().ok()?;
    if !lightness.is_finite() || !chroma.is_finite() || !hue.is_finite() || chroma < 0. {
        return None;
    }
    let chroma = oklch_in_gamut_chroma(lightness, chroma, hue);
    let (red, green, blue) = oklch_to_linear_srgb(lightness, chroma, hue);
    let mut value = format!(
        "#{:02x}{:02x}{:02x}",
        srgb_byte(red),
        srgb_byte(green),
        srgb_byte(blue)
    );
    if let Some(alpha) = alpha {
        value.push_str(&format!(
            "{:02x}",
            (alpha.clamp(0., 1.) * 255.).round() as u8
        ));
    }
    Some(m::StyleValue::Color { value })
}

fn parse_alpha(raw: &str) -> Option<f64> {
    let value = if let Some(percent) = raw.strip_suffix('%') {
        percent.parse::<f64>().ok()? / 100.
    } else {
        raw.parse::<f64>().ok()?
    };
    value.is_finite().then_some(value.clamp(0., 1.))
}

fn oklch_to_linear_srgb(lightness: f64, chroma: f64, hue: f64) -> (f64, f64, f64) {
    let hue = hue.to_radians();
    let a = chroma * hue.cos();
    let b = chroma * hue.sin();
    let l = lightness + 0.3963377774 * a + 0.2158037573 * b;
    let m = lightness - 0.1055613458 * a - 0.0638541728 * b;
    let s = lightness - 0.0894841775 * a - 1.2914855480 * b;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    (
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    )
}

fn linear_in_gamut(channels: (f64, f64, f64)) -> bool {
    [channels.0, channels.1, channels.2]
        .into_iter()
        .all(|channel| (-1e-6..=1.0 + 1e-6).contains(&channel))
}

fn oklch_in_gamut_chroma(lightness: f64, chroma: f64, hue: f64) -> f64 {
    if linear_in_gamut(oklch_to_linear_srgb(lightness, chroma, hue)) {
        return chroma;
    }
    let mut low = 0.;
    let mut high = chroma;
    for _ in 0..24 {
        let mid = (low + high) / 2.;
        if linear_in_gamut(oklch_to_linear_srgb(lightness, mid, hue)) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

fn srgb_byte(linear: f64) -> u8 {
    let linear = linear.clamp(0., 1.);
    let encoded = if linear <= 0.0031308 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1. / 2.4) - 0.055
    };
    (encoded.clamp(0., 1.) * 255.).round() as u8
}

fn export_value(value: m::StyleValue, text: &str) -> m::StyleValue {
    let refine = match &value {
        m::StyleValue::Length { unit, .. } => matches!(
            unit,
            m::LengthUnit::Vw
                | m::LengthUnit::Vh
                | m::LengthUnit::Svw
                | m::LengthUnit::Svh
                | m::LengthUnit::Lvw
                | m::LengthUnit::Lvh
                | m::LengthUnit::Dvw
                | m::LengthUnit::Dvh
                | m::LengthUnit::Vmin
                | m::LengthUnit::Vmax
        ),
        m::StyleValue::Clamp { .. } => true,
        _ => false,
    };
    if refine {
        m::StyleValue::Unresolved {
            text: text.into(),
            reason: "Viewport or clamp length is only available as a typed refinement".into(),
            refinement: Some(Box::new(value)),
        }
    } else {
        value
    }
}

fn border_style_value(raw: &str) -> Option<m::StyleValue> {
    let value = raw.trim();
    matches!(
        value,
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
    )
    .then(|| keyword(value))
}

fn keyword(raw: &str) -> m::StyleValue {
    let mapped = match raw.trim() {
        "flex-start" => "start",
        "flex-end" => "end",
        "space-between" => "spaceBetween",
        "space-around" => "spaceAround",
        "space-evenly" => "spaceEvenly",
        value => value,
    };
    m::StyleValue::Keyword {
        value: mapped.into(),
    }
}

fn parse_numeric(raw: &str) -> Option<m::StyleValue> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|value| m::StyleValue::Number { value })
}

fn parse_sides(raw: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, byte) in raw.as_bytes().iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                let part = raw[start..index].trim();
                if !part.is_empty() {
                    parts.push(part.to_owned());
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let part = raw[start..].trim();
    if !part.is_empty() {
        parts.push(part.to_owned());
    }
    match parts.len() {
        1..=4 => Some(parts),
        _ => None,
    }
}

fn side_value(raw: &str, margin: bool) -> Option<m::StyleValue> {
    if margin && raw == "auto" {
        return Some(keyword("auto"));
    }
    length_value(raw)
}

/// Convert one winning CSS declaration into neutral model declarations. Unsupported values
/// return no declaration and are reported by the caller as unresolved source facts.
pub(crate) fn declaration_values(
    name: &str,
    raw_value: &str,
    cascade: &Cascade,
    dark: bool,
) -> Vec<(m::StyleProperty, m::StyleValue)> {
    use m::StyleProperty as P;
    let raw_value = strip_importance(raw_value);
    let resolved = cascade
        .resolve_vars(raw_value, dark)
        .unwrap_or_else(|| raw_value.to_owned());
    let raw = resolved.trim();
    let mut out = Vec::new();
    macro_rules! length_prop {
        ($property:expr, $text:expr) => {
            if let Some(value) = length_value($text) {
                out.push(($property, export_value(value, raw_value)));
            }
        };
    }
    macro_rules! color_prop {
        ($property:expr, $text:expr) => {
            if let Some(value) = color($text) {
                out.push(($property, value));
            }
        };
    }
    match name {
        "display" => out.push((P::Display, keyword(raw))),
        "order" | "flex-grow" | "flex-shrink" | "opacity" | "font-weight" | "z-index" => {
            let property = match name {
                "order" => P::Order,
                "flex-grow" => P::Grow,
                "flex-shrink" => P::Shrink,
                "opacity" => P::Opacity,
                "font-weight" => P::FontWeight,
                _ => P::ZIndex,
            };
            if let Some(value) = parse_numeric(raw) {
                out.push((property, value));
            }
        }
        "flex-direction" => out.push((P::Direction, keyword(raw))),
        "align-items" => out.push((P::AlignItems, keyword(raw))),
        "justify-content" => out.push((P::JustifyContent, keyword(raw))),
        "place-items" => {
            let axis = keyword(raw);
            if matches!(
                raw.trim(),
                "center" | "start" | "end" | "stretch" | "flex-start" | "flex-end"
            ) {
                out.push((P::AlignItems, axis.clone()));
                out.push((P::JustifyContent, axis));
            }
        }
        "flex-wrap" => out.push((P::Wrap, keyword(raw))),
        "overflow-x" => out.push((P::OverflowX, keyword(raw))),
        "overflow" => out.push((P::OverflowX, keyword(raw))),
        "position" => out.push((P::Position, keyword(raw))),
        "font-style" => out.push((P::FontStyle, keyword(raw))),
        "text-align" => out.push((P::TextAlign, keyword(raw))),
        "text-decoration" | "text-decoration-line" => {
            out.push((P::TextDecorationLine, keyword(raw)))
        }
        "border-collapse" => out.push((P::BorderCollapse, keyword(raw))),
        "vertical-align" => out.push((P::VerticalAlign, keyword(raw))),
        "text-transform" => out.push((P::TextTransform, keyword(raw))),
        "white-space" => out.push((P::WhiteSpace, keyword(raw))),
        "font-family" => out.push((P::FontFamily, keyword(raw))),
        "line-height" => {
            if let Some(value) = parse_numeric(raw).or_else(|| length_value(raw)) {
                out.push((P::LineHeight, export_value(value, raw_value)));
            }
        }
        "letter-spacing" => length_prop!(P::LetterSpacing, raw),
        "font-size" => length_prop!(P::FontSize, raw),
        "width" => length_prop!(P::Width, raw),
        "height" => length_prop!(P::Height, raw),
        "min-width" => length_prop!(P::MinWidth, raw),
        "max-width" => length_prop!(P::MaxWidth, raw),
        "min-height" => length_prop!(P::MinHeight, raw),
        "max-height" => length_prop!(P::MaxHeight, raw),
        "top" => length_prop!(P::Top, raw),
        "right" => length_prop!(P::Right, raw),
        "bottom" => length_prop!(P::Bottom, raw),
        "left" => length_prop!(P::Left, raw),
        "backdrop-filter" => {
            if let Some(inner) = raw.strip_prefix("blur(").and_then(|v| v.strip_suffix(')')) {
                length_prop!(P::BackdropBlur, inner);
            }
        }
        "color" => color_prop!(P::Color, raw),
        "background-color" => color_prop!(P::Background, raw),
        "border-color" => color_prop!(P::BorderColor, raw),
        "border-top-color" => color_prop!(P::BorderTopColor, raw),
        "border-right-color" => color_prop!(P::BorderRightColor, raw),
        "border-bottom-color" => color_prop!(P::BorderBottomColor, raw),
        "border-left-color" => color_prop!(P::BorderLeftColor, raw),
        "border-width" => length_prop!(P::BorderWidth, raw),
        "border-top-width" => length_prop!(P::BorderTopWidth, raw),
        "border-right-width" => length_prop!(P::BorderRightWidth, raw),
        "border-bottom-width" => length_prop!(P::BorderBottomWidth, raw),
        "border-left-width" => length_prop!(P::BorderLeftWidth, raw),
        "border-radius" => length_prop!(P::BorderRadius, raw),
        "border-top-left-radius" => length_prop!(P::BorderTopLeftRadius, raw),
        "border-top-right-radius" => length_prop!(P::BorderTopRightRadius, raw),
        "border-bottom-right-radius" => length_prop!(P::BorderBottomRightRadius, raw),
        "border-bottom-left-radius" => length_prop!(P::BorderBottomLeftRadius, raw),
        "border-style" => {
            if let Some(value) = border_style_value(raw) {
                out.push((P::BorderStyle, value));
            }
        }
        "border-top-style" => {
            if let Some(value) = border_style_value(raw) {
                out.push((P::BorderTopStyle, value));
            }
        }
        "border-right-style" => {
            if let Some(value) = border_style_value(raw) {
                out.push((P::BorderRightStyle, value));
            }
        }
        "border-bottom-style" => {
            if let Some(value) = border_style_value(raw) {
                out.push((P::BorderBottomStyle, value));
            }
        }
        "border-left-style" => {
            if let Some(value) = border_style_value(raw) {
                out.push((P::BorderLeftStyle, value));
            }
        }
        "background" => {
            if raw.starts_with("radial-gradient(") {
                let inner = raw
                    .strip_prefix("radial-gradient(")
                    .and_then(|v| v.strip_suffix(')'));
                if let Some(inner) = inner {
                    let parts = split_top_level(inner, ',');
                    if let Some(first) = parts.first() {
                        let words: Vec<_> = first.split_ascii_whitespace().collect();
                        if words.len() >= 2 {
                            if let Some(value) = color(words[0]) {
                                out.push((P::DotColor, value));
                            }
                            if let Some(value) = length_value(words[1]) {
                                out.push((P::DotRadius, export_value(value, raw_value)));
                            }
                        }
                    }
                }
            } else {
                color_prop!(P::Background, raw);
            }
        }
        "background-size" => {
            let parts: Vec<_> = raw.split_ascii_whitespace().collect();
            if parts.len() == 2
                && let (Some(width), Some(height)) =
                    (length_value(parts[0]), length_value(parts[1]))
            {
                out.push((P::TileWidth, export_value(width, raw_value)));
                out.push((P::TileHeight, export_value(height, raw_value)));
            }
        }
        "box-shadow" => {
            if raw == "none" || raw.contains("px") || raw.contains("rem") {
                out.push((P::BoxShadow, keyword(raw)));
            }
        }
        "gap" | "row-gap" | "column-gap" => {
            if let Some(value) = length_value(raw) {
                let value = export_value(value, raw_value);
                match name {
                    "gap" => out.push((P::Gap, value)),
                    "row-gap" => out.push((P::RowGap, value)),
                    _ => out.push((P::ColumnGap, value)),
                }
            }
        }
        "flex-basis" => {
            if let Some(value) = length_value(raw) {
                out.push((P::FlexBasis, export_value(value, raw_value)));
            } else if matches!(
                raw,
                "auto" | "min-content" | "max-content" | "content" | "fit-content"
            ) {
                out.push((P::FlexBasis, keyword(raw)));
            }
        }
        "grid-template-columns" => {
            if raw == "minmax(0,1fr)" || raw == "minmax(0, 1fr)" {
                out.push((P::GridColumnMinimum, keyword("single")));
            } else if raw.starts_with("repeat(auto-fit,minmax(")
                || raw.starts_with("repeat(auto-fit, minmax(")
            {
                if let Some(inner) = raw
                    .strip_prefix("repeat(auto-fit,minmax(")
                    .or_else(|| raw.strip_prefix("repeat(auto-fit, minmax("))
                {
                    if let Some(min) = inner.split(',').next()
                        && let Some(value) = length_value(min)
                    {
                        out.push((P::GridColumnMinimum, export_value(value, raw_value)));
                    }
                }
            }
        }
        "padding" | "padding-inline" | "padding-block" | "margin" | "margin-inline"
        | "margin-block" => {
            if let Some(parts) = parse_sides(raw) {
                let margin = name.starts_with("margin");
                let values: Option<Vec<_>> =
                    parts.iter().map(|part| side_value(part, margin)).collect();
                if let Some(values) = values {
                    let expanded = match values.as_slice() {
                        [a] => [a.clone(), a.clone(), a.clone(), a.clone()],
                        [a, b] => [a.clone(), b.clone(), a.clone(), b.clone()],
                        [a, b, c] => [a.clone(), b.clone(), c.clone(), b.clone()],
                        [a, b, c, d] => [a.clone(), b.clone(), c.clone(), d.clone()],
                        _ => return vec![],
                    };
                    let logical =
                        name.ends_with("inline") || name.ends_with("block") || parts.len() == 1;
                    if logical || expanded[1] == expanded[3] {
                        let props: &[P] = if name.starts_with("padding") {
                            &[
                                P::PaddingTop,
                                P::PaddingEnd,
                                P::PaddingBottom,
                                P::PaddingStart,
                            ]
                        } else {
                            &[P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart]
                        };
                        if name.ends_with("inline") {
                            // The first value is inline-start and the second is inline-end.
                            out.push((props[3], expanded[0].clone()));
                            out.push((props[1], expanded[1].clone()));
                        } else if name.ends_with("block") {
                            out.push((props[0], expanded[0].clone()));
                            out.push((props[2], expanded[1].clone()));
                        } else {
                            for (property, value) in props.iter().zip(expanded) {
                                out.push((*property, export_value(value, raw_value)));
                            }
                        }
                    }
                }
            }
        }
        "padding-top" => length_prop!(P::PaddingTop, raw),
        "padding-bottom" => length_prop!(P::PaddingBottom, raw),
        "padding-left" | "padding-inline-start" => length_prop!(P::PaddingStart, raw),
        "padding-right" | "padding-inline-end" => length_prop!(P::PaddingEnd, raw),
        "margin-top" => length_prop!(P::MarginTop, raw),
        "margin-bottom" => length_prop!(P::MarginBottom, raw),
        "margin-left" | "margin-inline-start" => length_prop!(P::MarginStart, raw),
        "margin-right" | "margin-inline-end" => length_prop!(P::MarginEnd, raw),
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let words: Vec<_> = raw.split_ascii_whitespace().collect();
            let edge = match name {
                "border" => None,
                "border-top" => Some(0),
                "border-right" => Some(1),
                "border-bottom" => Some(2),
                _ => Some(3),
            };
            for word in words {
                if let Some(value) = length_value(word) {
                    match edge {
                        None => out.push((P::BorderWidth, export_value(value, raw_value))),
                        Some(0) => out.push((P::BorderTopWidth, export_value(value, raw_value))),
                        Some(1) => out.push((P::BorderRightWidth, export_value(value, raw_value))),
                        Some(2) => out.push((P::BorderBottomWidth, export_value(value, raw_value))),
                        _ => out.push((P::BorderLeftWidth, export_value(value, raw_value))),
                    }
                } else if let Some(value) = color(word) {
                    match edge {
                        None => out.push((P::BorderColor, value)),
                        Some(0) => out.push((P::BorderTopColor, value)),
                        Some(1) => out.push((P::BorderRightColor, value)),
                        Some(2) => out.push((P::BorderBottomColor, value)),
                        _ => out.push((P::BorderLeftColor, value)),
                    }
                } else if matches!(
                    word,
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
                    let value = keyword(word);
                    match edge {
                        None => out.push((P::BorderStyle, value)),
                        Some(0) => out.push((P::BorderTopStyle, value)),
                        Some(1) => out.push((P::BorderRightStyle, value)),
                        Some(2) => out.push((P::BorderBottomStyle, value)),
                        _ => out.push((P::BorderLeftStyle, value)),
                    }
                }
            }
        }
        _ => {}
    }
    out
}
