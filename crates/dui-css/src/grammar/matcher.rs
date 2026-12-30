//! Matches component values against a parsed grammar.

use super::GrammarVerdict;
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

/// The types a math function can stand for.
const NUMERIC_TYPES: &[&str] = &[
    "length",
    "percentage",
    "number",
    "integer",
    "angle",
    "time",
    "frequency",
    "resolution",
    "flex",
    "zero",
    "dimension",
    "number-token",
    "dimension-token",
    "percentage-token",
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

/// A grammar part with its repetition counts; `comma` puts a comma between two of them.
struct Repetition<'n> {
    node: &'n Node,
    min: u32,
    max: Option<u32>,
    comma: bool,
}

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
                if self.matches_function(name, inner.as_deref(), pos) {
                    out.insert(pos + 1);
                }
            }
            Node::TypeRef { name, min, max } => {
                return self.match_type_ref(name, *min, *max, pos);
            }
            Node::Seq(parts) => return self.match_sequence(parts, pos),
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
                let repetition = Repetition {
                    node,
                    min: *min,
                    max: *max,
                    comma: *comma,
                };
                return self.match_repeat(&repetition, pos, 0);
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

    /// Whether the token at `pos` is the function a grammar spells out, arguments included.
    fn matches_function(&self, name: &str, arguments: Option<&Node>, pos: usize) -> bool {
        let (input, args) = match self.tokens.get(pos) {
            Some(Cv::Url) => return name.eq_ignore_ascii_case("url"),
            Some(Cv::Function { name: input, args }) if input.eq_ignore_ascii_case(name) => {
                (input, args)
            }
            _ => return false,
        };
        let Some(grammar) = arguments else {
            return true;
        };
        let relative_introduced = RELATIVE_COLOR_FUNCTIONS
            .iter()
            .any(|f| input.eq_ignore_ascii_case(f))
            && matches!(
                args.first(),
                Some(Cv::Ident(first)) if first.eq_ignore_ascii_case("from")
            );
        self.depth.set(self.depth.get() + 1);
        let nested = Matcher {
            tokens: args,
            lenient: self.lenient,
            relative_numbers: self.relative_numbers || relative_introduced,
            budget: Rc::clone(&self.budget),
            depth: Rc::clone(&self.depth),
        };
        let ends = nested.match_node(grammar, 0);
        self.depth.set(self.depth.get() - 1);
        ends.contains(&args.len()) && !self.over_budget()
    }

    /// Each position carries whether every part so far matched empty. CSS Values 4 §2.1
    /// optional commas: a grammar comma is omitted when all items before it were omitted, or
    /// all items after it were omitted (here approximated by the suffix being able to match
    /// empty, which is lenient), which also covers adjacent-comma collapse.
    fn match_sequence(&self, parts: &[Node], pos: usize) -> BTreeSet<usize> {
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
        positions.into_iter().map(|(end, _)| end).collect()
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

    /// The ends after `count` matches that ended at `pos`, and after each further one.
    fn match_repeat(&self, repetition: &Repetition<'_>, pos: usize, count: u32) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if count >= repetition.min {
            out.insert(pos);
        }
        if repetition.max.is_some_and(|max| count >= max) || pos >= self.tokens.len() {
            return out;
        }
        if self.depth.get() >= DEPTH || self.over_budget() {
            return out;
        }
        let start = if count == 0 || !repetition.comma {
            pos
        } else if matches!(self.tokens.get(pos), Some(Cv::Delim(','))) {
            pos + 1
        } else {
            return out;
        };
        self.depth.set(self.depth.get() + 1);
        for end in self.match_node(repetition.node, start) {
            if end != start {
                out.extend(self.match_repeat(repetition, end, count + 1));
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
        let token = self.tokens.get(pos);
        if NUMERIC_TYPES.contains(&name)
            && matches!(token, Some(Cv::Function { .. }))
            && let Some(math) = self.math_function_match(pos)
        {
            return Some(math);
        }
        let in_range = |value: f64| self.range_ok(value, min, max);
        let dimension = |units: &[&str]| {
            matches!(token, Some(Cv::Dimension { unit, value, .. })
                if units.contains(&unit.as_str()) && in_range(*value))
        };
        let bare_zero = matches!(token, Some(Cv::Number { value, .. }) if *value == 0.0);
        let matched = match name {
            "length" => bare_zero || dimension(LENGTH_UNITS),
            "percentage" => {
                bare_zero
                    || matches!(token, Some(Cv::Percentage(value)) if in_range(*value))
                    || self.relative_channel_keyword(token)
            }
            "number" => {
                matches!(token, Some(Cv::Number { value, .. }) if in_range(*value))
                    || self.relative_channel_keyword(token)
            }
            "integer" => {
                matches!(token, Some(Cv::Number { value, integer: true }) if in_range(*value))
            }
            // CSS Values 4 §7.1: only `<length>` takes a zero without a unit. Grammars that
            // allow one for an angle spell `<zero>`.
            // Chrome 159 compares the number before it knows the unit: it keeps `1turn` in a
            // range of 90deg, and drops `100grad`. So only degrees prove a value invalid.
            "angle" => matches!(token, Some(Cv::Dimension { unit, value, .. })
                if degrees(unit).is_some_and(|one| in_range(*value) && in_range(*value * one)
                    || self.lenient && one != 1.0)),
            "time" => dimension(&["s", "ms"]),
            "frequency" => dimension(&["hz", "khz"]),
            "resolution" => dimension(&["dpi", "dpcm", "dppx", "x"]),
            "flex" => dimension(&["fr"]),
            "decibel" => matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "db"),
            "semitones" => matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "st"),
            "zero" => matches!(token,
                Some(Cv::Number { value, .. } | Cv::Percentage(value) | Cv::Dimension { value, .. })
                    if *value == 0.0),
            "dimension" | "dimension-token" => matches!(token, Some(Cv::Dimension { .. })),
            "number-token" => matches!(token, Some(Cv::Number { .. })),
            "percentage-token" => matches!(token, Some(Cv::Percentage(_))),
            "ident-token" | "custom-ident" | "ident" => matches!(token, Some(Cv::Ident(_))),
            "string" | "string-token" => matches!(token, Some(Cv::Str(_))),
            "hash-token" => matches!(token, Some(Cv::Hash(_))),
            "function-token" => matches!(token, Some(Cv::Function { .. } | Cv::Url)),
            // CSS Color 4 §5.2: exactly three, four, six or eight ASCII hex digits. A hash
            // token with any other text is not a color.
            "hex-color" => matches!(token, Some(Cv::Hash(text))
                if matches!(text.chars().count(), 3 | 4 | 6 | 8)
                    && text.chars().all(|c| c.is_ascii_hexdigit())),
            "dashed-ident" | "custom-property-name" => {
                matches!(token, Some(Cv::Ident(text)) if text.starts_with("--"))
            }
            "url" | "url-token" => match token {
                Some(Cv::Url) => true,
                Some(Cv::Function { name, .. }) => {
                    name.eq_ignore_ascii_case("url") || name.eq_ignore_ascii_case("src")
                }
                _ => false,
            },
            "unicode-range" | "unicode-range-token" => matches!(token, Some(Cv::Ident(text))
                if text.len() > 2 && text.to_ascii_lowercase().starts_with("u+")),
            _ => return None,
        };
        Some(matched.then_some(pos + 1).into_iter().collect())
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
        // The type grammar expands to two unbounded alternatives. Check the
        // reference's bounds on literals before that expansion loses them.
        // A math function is range-checked only once its value is computed.
        if name == "length-percentage"
            && let Some(Cv::Dimension { value, .. } | Cv::Percentage(value)) = self.tokens.get(pos)
            && !self.range_ok(*value, min, max)
        {
            return out;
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

fn degrees(unit: &str) -> Option<f64> {
    Some(match unit {
        "deg" => 1.0,
        "grad" => 0.9,
        "rad" => 180.0 / std::f64::consts::PI,
        "turn" => 360.0,
        _ => return None,
    })
}

/// Match a complete value against one grammar text in strict mode.
pub(super) fn strict_grammar_matches(grammar_text: &str, tokens: &[Cv]) -> bool {
    text_verdict(grammar_text, tokens) == GrammarVerdict::Valid
}

/// What a grammar text says about a complete value.
pub(super) fn text_verdict(grammar_text: &str, tokens: &[Cv]) -> GrammarVerdict {
    let Some(grammar) = parsed_grammar(grammar_text) else {
        return GrammarVerdict::Unknown;
    };
    for lenient in [false, true] {
        let matcher = Matcher {
            tokens,
            lenient,
            relative_numbers: false,
            budget: Rc::new(Cell::new(BUDGET)),
            depth: Rc::new(Cell::new(0)),
        };
        let whole = matcher.match_node(&grammar, 0).contains(&tokens.len());
        if matcher.over_budget() || whole && lenient {
            return GrammarVerdict::Unknown;
        }
        if whole {
            return GrammarVerdict::Valid;
        }
    }
    GrammarVerdict::Invalid
}
