//! Matches component values against a parsed grammar.

use super::amendments::{
    overlaid_property_grammar, prose_completed_type_grammar, superseded_function_grammar,
};
use super::definition::{Node, can_match_empty, parsed_grammar};
use super::tokens::Cv;
use crate::property_values;
use std::cell::Cell;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

const LENGTH_UNITS: &[&str] = &[
    "px", "cm", "mm", "q", "in", "pt", "pc", "em", "rem", "ex", "rex", "ch", "rch", "cap", "rcap",
    "ic", "ric", "lh", "rlh", "vw", "svw", "lvw", "dvw", "vh", "svh", "lvh", "dvh", "vi", "svi",
    "lvi", "dvi", "vb", "svb", "lvb", "dvb", "vmin", "svmin", "lvmin", "dvmin", "vmax", "svmax",
    "lvmax", "dvmax", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax",
];

pub(super) struct Matcher<'a> {
    pub(super) tokens: &'a [Cv],
    pub(super) lenient: bool,
    pub(super) relative_numbers: bool,
    pub(super) budget: Rc<Cell<usize>>,
    pub(super) depth: Rc<Cell<usize>>,
}

/// CSS Color 5 §4 relative color syntax: inside a relative color function the channel
/// keywords (such as `r` or `l`) are `<number>`s of the origin color's channels. The
/// extraction grammars cannot express that, so the numeric primitives accept these
/// idents only in that context. The set is the union of the channel keywords css-color-5
/// defines for every relative-capable color space.
/// <https://drafts.csswg.org/css-color-5/#relative-colors>
const RELATIVE_CHANNEL_KEYWORDS: &[&str] = &[
    "r", "g", "b", "h", "s", "l", "w", "a", "c", "x", "y", "z", "alpha",
];

/// Functions css-color-5 §4..§10 gives a relative (`from`) syntax to.
const RELATIVE_COLOR_FUNCTIONS: &[&str] = &[
    "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color",
];

pub(super) const BUDGET: usize = 40_000;

const DEPTH: usize = 24;

impl<'a> Matcher<'a> {
    fn step(&self) -> bool {
        let left = self.budget.get();
        if left == 0 {
            return false;
        }
        self.budget.set(left - 1);
        true
    }

    pub(super) fn over_budget(&self) -> bool {
        self.budget.get() == 0
    }

    /// End positions after matching `node` starting at `pos`. Positions never decrease;
    /// repetitions require progress so recursion terminates.
    pub(super) fn match_node(&self, node: &Node, pos: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if pos > self.tokens.len() || !self.step() {
            return out;
        }
        match node {
            Node::Keyword(keyword) => {
                if let Some(Cv::Ident(text)) = self.tokens.get(pos)
                    && text.eq_ignore_ascii_case(keyword)
                {
                    out.insert(pos + 1);
                }
            }
            Node::Literal(c) => {
                if let Some(Cv::Delim(d)) = self.tokens.get(pos)
                    && d == c
                {
                    out.insert(pos + 1);
                }
            }
            Node::FuncToken { name, inner } => {
                let token = self.tokens.get(pos);
                let is_url = matches!(token, Some(Cv::Url)) && name.eq_ignore_ascii_case("url");
                if is_url {
                    out.insert(pos + 1);
                } else if let Some(Cv::Function {
                    name: input, args, ..
                }) = token
                    && input.eq_ignore_ascii_case(name)
                {
                    match inner {
                        Some(grammar) => {
                            self.depth.set(self.depth.get() + 1);
                            let relative_introduced = RELATIVE_COLOR_FUNCTIONS
                                .iter()
                                .any(|f| input.eq_ignore_ascii_case(f))
                                && matches!(
                                    args.first(),
                                    Some(Cv::Ident(first)) if first.eq_ignore_ascii_case("from")
                                );
                            let nested = Matcher {
                                tokens: args,
                                lenient: self.lenient,
                                relative_numbers: self.relative_numbers || relative_introduced,
                                budget: Rc::clone(&self.budget),
                                depth: Rc::clone(&self.depth),
                            };
                            let ends = nested.match_node(grammar, 0);
                            self.depth.set(self.depth.get() - 1);
                            if ends.contains(&args.len()) && !self.over_budget() {
                                out.insert(pos + 1);
                            }
                        }
                        None => {
                            out.insert(pos + 1);
                        }
                    }
                }
            }
            Node::TypeRef { name, min, max } => {
                return self.match_type_ref(name, *min, *max, pos);
            }
            Node::Seq(parts) => {
                // Each position carries whether every part so far matched empty. CSS
                // Values 4 §2.1 optional commas: a grammar comma is omitted when all
                // items before it were omitted, or all items after it were omitted
                // (here approximated by the suffix being able to match empty, which is
                // lenient), which also covers adjacent-comma collapse.
                let mut positions: BTreeSet<(usize, bool)> = BTreeSet::from([(pos, true)]);
                for (index, part) in parts.iter().enumerate() {
                    let suffix_empty = parts[index + 1..].iter().all(can_match_empty);
                    let elidable_comma = matches!(part, Node::Literal(','));
                    let mut next = BTreeSet::new();
                    for (p, all_empty) in positions {
                        if self.over_budget() {
                            break;
                        }
                        if elidable_comma && (all_empty || suffix_empty) {
                            next.insert((p, all_empty));
                        }
                        for end in self.match_node(part, p) {
                            next.insert((end, all_empty && end == p));
                        }
                    }
                    if next.is_empty() {
                        return BTreeSet::new();
                    }
                    positions = next;
                }
                return positions.into_iter().map(|(end, _)| end).collect();
            }
            Node::Alt(parts) => {
                for part in parts {
                    if self.over_budget() {
                        break;
                    }
                    out.extend(self.match_node(part, pos));
                }
            }
            Node::All(parts) => return self.match_unordered(parts, pos, true),
            Node::AnyOrder(parts) => return self.match_unordered(parts, pos, false),
            Node::Repeat {
                node,
                min,
                max,
                comma,
            } => {
                return self.match_repeat(node, *min, *max, *comma, pos, 0, false);
            }
            Node::NonEmpty(inner) => {
                for end in self.match_node(inner, pos) {
                    if end > pos {
                        out.insert(end);
                    }
                }
            }
        }
        out
    }

    fn match_unordered(&self, parts: &[Node], pos: usize, need_all: bool) -> BTreeSet<usize> {
        fn visit(
            matcher: &Matcher<'_>,
            parts: &[Node],
            need_all: bool,
            used: u64,
            pos: usize,
            visited: &mut HashSet<(u64, usize)>,
            out: &mut BTreeSet<usize>,
        ) {
            if !visited.insert((used, pos)) || matcher.over_budget() {
                return;
            }
            let full = (1u64 << parts.len()) - 1;
            let complete = if need_all { used == full } else { used != 0 };
            if complete {
                out.insert(pos);
            }
            for (index, part) in parts.iter().enumerate() {
                if used & (1 << index) != 0 {
                    continue;
                }
                for end in matcher.match_node(part, pos) {
                    if end == pos && used & (1 << index) != 0 {
                        continue;
                    }
                    visit(
                        matcher,
                        parts,
                        need_all,
                        used | (1 << index),
                        end,
                        visited,
                        out,
                    );
                }
            }
        }
        let mut out = BTreeSet::new();
        if parts.len() >= 64 {
            return out;
        }
        let mut visited = HashSet::new();
        visit(self, parts, need_all, 0, pos, &mut visited, &mut out);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn match_repeat(
        &self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        comma: bool,
        pos: usize,
        count: u32,
        need_comma: bool,
    ) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if count >= min {
            out.insert(pos);
        }
        if max.is_some_and(|max| count >= max) || pos >= self.tokens.len() {
            return out;
        }
        if self.depth.get() >= DEPTH || self.over_budget() {
            return out;
        }
        self.depth.set(self.depth.get() + 1);
        let starts = if need_comma {
            if matches!(self.tokens.get(pos), Some(Cv::Delim(','))) {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        } else {
            vec![pos]
        };
        for start in starts {
            for end in self.match_node(node, start) {
                if end == start {
                    continue;
                }
                out.extend(self.match_repeat(node, min, max, comma, end, count + 1, comma));
            }
        }
        self.depth.set(self.depth.get() - 1);
        out
    }

    /// CSS Values 4 §10 math functions substitute for numeric types wherever the type
    /// their contents resolve to is expected. The token counts as the numeric primitive
    /// when its own function grammar accepts its contents; unit algebra inside calc
    /// (css-values-4 §10.7) is not re-checked, which is lenient. Unknown or unparseable
    /// function grammars accept the token opaque, also lenient.
    fn math_function_match(&self, pos: usize) -> Option<BTreeSet<usize>> {
        let Some(Cv::Function { name, .. }) = self.tokens.get(pos) else {
            return None;
        };
        if !matches!(
            name.to_ascii_lowercase().as_str(),
            "calc"
                | "min"
                | "max"
                | "clamp"
                | "calc-size"
                | "round"
                | "mod"
                | "rem"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "pow"
                | "sqrt"
                | "hypot"
                | "log"
                | "exp"
                | "abs"
                | "sign"
        ) {
            return None;
        }
        let mut out = BTreeSet::new();
        if let Some(syntax) =
            property_values::function_grammar(&format!("{}()", name.to_ascii_lowercase()))
            && let Some(grammar) = parsed_grammar(syntax)
        {
            self.depth.set(self.depth.get() + 1);
            let ends = self.match_node(&grammar, pos);
            self.depth.set(self.depth.get() - 1);
            if ends.contains(&(pos + 1)) {
                out.insert(pos + 1);
            }
            return Some(out);
        }
        out.insert(pos + 1);
        Some(out)
    }

    fn relative_channel_keyword(&self, token: Option<&Cv>) -> bool {
        self.relative_numbers
            && matches!(token, Some(Cv::Ident(text)) if RELATIVE_CHANNEL_KEYWORDS.iter().any(|k| text.eq_ignore_ascii_case(k)))
    }

    fn range_ok(&self, value: f64, min: Option<f64>, max: Option<f64>) -> bool {
        min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
    }

    fn match_primitive(
        &self,
        name: &str,
        min: Option<f64>,
        max: Option<f64>,
        pos: usize,
    ) -> Option<BTreeSet<usize>> {
        let mut out = BTreeSet::new();
        let token = self.tokens.get(pos);
        if matches!(
            name,
            "length"
                | "percentage"
                | "number"
                | "integer"
                | "angle"
                | "time"
                | "frequency"
                | "resolution"
                | "flex"
                | "zero"
                | "dimension"
                | "number-token"
                | "dimension-token"
                | "percentage-token"
        ) && matches!(token, Some(Cv::Function { .. }))
            && let Some(math) = self.math_function_match(pos)
        {
            return Some(math);
        }
        match name {
            "length" => {
                let zero = matches!(token, Some(Cv::Number { value, .. }) if *value == 0.0);
                let length = matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if LENGTH_UNITS.contains(&unit.as_str()) && self.range_ok(*value, min, max));
                if zero || length {
                    out.insert(pos + 1);
                }
            }
            "percentage" => {
                let zero = matches!(token, Some(Cv::Number { value, .. }) if *value == 0.0);
                let percent =
                    matches!(token, Some(Cv::Percentage(value)) if self.range_ok(*value, min, max));
                if zero || percent || self.relative_channel_keyword(token) {
                    out.insert(pos + 1);
                }
            }
            "number" => {
                if matches!(token, Some(Cv::Number { value, .. }) if self.range_ok(*value, min, max))
                    || self.relative_channel_keyword(token)
                {
                    out.insert(pos + 1);
                }
            }
            "integer" => {
                if matches!(token, Some(Cv::Number { value, integer: true }) if self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            // CSS Values 4 §7.1: only `<length>` takes a zero without a unit. Grammars that
            // allow one for an angle spell `<zero>`.
            "angle" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "deg" | "grad" | "rad" | "turn") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "time" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "s" | "ms") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "frequency" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "hz" | "khz") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "resolution" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "dpi" | "dpcm" | "dppx" | "x") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "flex" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if unit == "fr" && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "decibel" => {
                if matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "db") {
                    out.insert(pos + 1);
                }
            }
            "semitones" => {
                if matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "st") {
                    out.insert(pos + 1);
                }
            }
            "zero" => {
                let zero = match token {
                    Some(Cv::Number { value, .. }) | Some(Cv::Percentage(value)) => *value == 0.0,
                    Some(Cv::Dimension { value, .. }) => *value == 0.0,
                    _ => false,
                };
                if zero {
                    out.insert(pos + 1);
                }
            }
            "dimension" | "dimension-token" => {
                if matches!(token, Some(Cv::Dimension { .. })) {
                    out.insert(pos + 1);
                }
            }
            "number-token" => {
                if matches!(token, Some(Cv::Number { .. })) {
                    out.insert(pos + 1);
                }
            }
            "percentage-token" => {
                if matches!(token, Some(Cv::Percentage(_))) {
                    out.insert(pos + 1);
                }
            }
            "ident-token" => {
                if matches!(token, Some(Cv::Ident(_))) {
                    out.insert(pos + 1);
                }
            }
            "string" | "string-token" => {
                if matches!(token, Some(Cv::Str(_))) {
                    out.insert(pos + 1);
                }
            }
            "hash-token" => {
                if matches!(token, Some(Cv::Hash(_))) {
                    out.insert(pos + 1);
                }
            }
            "function-token" => {
                if matches!(token, Some(Cv::Function { .. }) | Some(Cv::Url)) {
                    out.insert(pos + 1);
                }
            }
            "hex-color" => {
                // CSS Color 4 §5.2: exactly three, four, six or eight ASCII hex
                // digits. A hash token with any other text is not a color.
                if matches!(token, Some(Cv::Hash(text))
                    if matches!(text.chars().count(), 3 | 4 | 6 | 8)
                        && text.chars().all(|c| c.is_ascii_hexdigit()))
                {
                    out.insert(pos + 1);
                }
            }
            "custom-ident" | "ident" => {
                if matches!(token, Some(Cv::Ident(_))) {
                    out.insert(pos + 1);
                }
            }
            "dashed-ident" | "custom-property-name" => {
                if matches!(token, Some(Cv::Ident(text)) if text.starts_with("--")) {
                    out.insert(pos + 1);
                }
            }
            "url" | "url-token" => {
                let url = matches!(token, Some(Cv::Url))
                    || matches!(token, Some(Cv::Function { name, .. })
                        if name.eq_ignore_ascii_case("url") || name.eq_ignore_ascii_case("src"));
                if url {
                    out.insert(pos + 1);
                }
            }
            "unicode-range" | "unicode-range-token" => {
                if matches!(token, Some(Cv::Ident(text)) if {
                    let lower = text.to_ascii_lowercase();
                    lower.len() > 2 && lower.starts_with("u+")
                }) {
                    out.insert(pos + 1);
                }
            }
            _ => return None,
        }
        Some(out)
    }

    fn match_type_ref(
        &self,
        name: &str,
        min: Option<f64>,
        max: Option<f64>,
        pos: usize,
    ) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if self.depth.get() >= DEPTH || self.over_budget() {
            return self.unknown_type_match(pos);
        }
        // A function type reference `<name()>` matches one same-named function token.
        // When the spec grammar for the function body is known, the contents must
        // match it; otherwise the token is accepted opaque, which is lenient.
        if let Some(function) = name.strip_suffix("()") {
            // The spec grammar of a function describes the whole function token,
            // wrapper included (`rgb() = [ <legacy-rgb-syntax> | ... ]`, whose
            // alternatives spell the wrapped forms out). Match it at the current
            // position; without a usable grammar the token is accepted opaque, which
            // is lenient.
            let token_matches = match self.tokens.get(pos) {
                Some(Cv::Function { name: input, .. }) => input.eq_ignore_ascii_case(function),
                Some(Cv::Url) => function.eq_ignore_ascii_case("url"),
                _ => false,
            };
            if token_matches {
                if let Some(syntax) = superseded_function_grammar(name)
                    .or_else(|| property_values::function_grammar(name))
                    && let Some(grammar) = parsed_grammar(syntax)
                {
                    self.depth.set(self.depth.get() + 1);
                    let ends = self.match_node(&grammar, pos);
                    self.depth.set(self.depth.get() - 1);
                    return ends;
                }
                out.insert(pos + 1);
            }
            return out;
        }
        // A production reference `<'property'>` uses the property grammar itself.
        if let Some(property) = name.strip_prefix('\'').and_then(|n| n.strip_suffix('\'')) {
            if let Some(syntax) = overlaid_property_grammar(&property.to_ascii_lowercase())
                && let Some(grammar) = parsed_grammar(syntax.as_ref())
            {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        // CSS Values 4 permits nested math functions inside calc even where the
        // extracted `<calc-value>` grammar does not spell them; accepting them here is
        // lenient and never rejects valid input.
        if name == "calc-value" && matches!(self.tokens.get(pos), Some(Cv::Function { .. })) {
            return self
                .math_function_match(pos)
                .unwrap_or_else(|| BTreeSet::from([pos + 1]));
        }
        if let Some(primitive) = self.match_primitive(name, min, max, pos) {
            return primitive;
        }
        if let Some(syntax) = prose_completed_type_grammar(name) {
            if let Some(grammar) = parsed_grammar(syntax) {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        if let Some(syntax) = property_values::type_grammar(name) {
            if let Some(grammar) = parsed_grammar(syntax) {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        self.unknown_type_match(pos)
    }

    /// A production the table or this matcher cannot resolve. In lenient mode it can
    /// consume any positive number of component values, so a parse that would succeed
    /// for some expansion stays possible; in strict mode it never matches.
    fn unknown_type_match(&self, pos: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if self.lenient {
            for end in pos + 1..=self.tokens.len() {
                out.insert(end);
                if !self.step() {
                    break;
                }
            }
        }
        out
    }
}

/// Match a complete value against one grammar text in strict mode. This helper is only
/// for prose- or engine-accepted alternatives whose status is intrinsically unproven;
/// a match never upgrades a value to Valid.
pub(super) fn strict_grammar_matches(grammar_text: &str, tokens: &[Cv]) -> bool {
    let Some(grammar) = parsed_grammar(grammar_text) else {
        return false;
    };
    let matcher = Matcher {
        tokens,
        lenient: false,
        relative_numbers: false,
        budget: Rc::new(Cell::new(BUDGET)),
        depth: Rc::new(Cell::new(0)),
    };
    matcher.match_node(&grammar, 0).contains(&tokens.len()) && !matcher.over_budget()
}
