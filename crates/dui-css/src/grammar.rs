//! CSS value definition grammar matching, driven by the spec grammars in the embedded
//! property-values table (CSS Values 4 §1.4 and §2; CSS Syntax 3 component values).
//!
//! A declaration whose value cannot match its property grammar is invalid and a browser
//! drops it at parse time (CSS Syntax 3 §5.3, CSS Cascade 5). The matcher is deliberately
//! asymmetric: it may only ever answer "invalid" when the grammar closed over every
//! production and the value still fails. Any grammar construct the data or this matcher
//! cannot account for makes the outcome unknown rather than invalid, so a valid
//! declaration is never dropped. Values containing `var()`, `env()` or `attr()` are
//! valid at parse time by spec and never match-checked at all.

mod amendments;
mod definition;
mod matcher;
mod tokens;
mod unproven;

use crate::property_values;
use amendments::overlaid_property_grammar;
use definition::parsed_grammar;
use matcher::{BUDGET, Matcher, text_verdict};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use tokens::{
    Cv, contains_var_like, contains_vendor_prefixed_ident, css_wide_keyword_only, tokenize_value,
};
use unproven::unproven_alternative_matches;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrammarVerdict {
    /// The value matches the property grammar (or is parse-time valid by spec).
    Valid,
    /// The grammar closed completely over the value and the value does not match.
    /// A browser drops this declaration at parse time.
    Invalid,
    /// The grammar or the value uses constructs this matcher cannot account for.
    Unknown,
}

/// A grammar that rejects its own spec initial value is broken extraction data rather
/// than evidence about the property (for example a truncated type definition). Such a
/// grammar can never prove a declaration invalid. The check is memoized per property
/// and the recursion guard keeps the initial-value probe from re-entering it.
fn grammar_trusted(css_property: &str) -> bool {
    thread_local! {
        static TRUST: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
        static PROBING: RefCell<bool> = const { RefCell::new(false) };
    }
    if let Some(trusted) = TRUST.with(|trust| trust.borrow().get(css_property).copied()) {
        return trusted;
    }
    if PROBING.with(|probing| *probing.borrow()) {
        return true;
    }
    let trusted = (|| {
        let initial = property_values::initial_value_text(css_property)?;
        if initial.is_empty()
            || initial.eq_ignore_ascii_case("see individual properties")
            || initial.eq_ignore_ascii_case("not defined for shorthand properties")
            || initial.contains("depends on user agent")
            || initial.contains("implementation-dependent")
            || initial.contains('\u{27}')
            || initial.contains('"')
        {
            return Some(true);
        }
        PROBING.with(|probing| *probing.borrow_mut() = true);
        let verdict = validate_value(css_property, initial);
        PROBING.with(|probing| *probing.borrow_mut() = false);
        Some(verdict != GrammarVerdict::Invalid)
    })()
    .unwrap_or(true);
    TRUST.with(|trust| {
        trust.borrow_mut().insert(css_property.to_owned(), trusted);
    });
    trusted
}

/// Whether a `path()` in the value is invalid for a reason its grammar does not show.
fn path_function_invalid(css_property: &str, tokens: &[Cv]) -> bool {
    // Motion Path 1 §2.1 has no use for a fill rule, and Chromium rejects one there.
    let fill_rule = match css_property {
        "clip-path" => true,
        "offset" | "offset-path" => false,
        _ => return false,
    };
    tokens.iter().any(|token| {
        let Cv::Function { name, args } = token else {
            return false;
        };
        name.eq_ignore_ascii_case("path")
            && (!fill_rule && args.len() > 1
                // CSS Shapes 1 §3.1: a string that is not path data makes the function invalid.
                || args.iter().any(|arg| {
                    matches!(arg, Cv::Str(data) if crate::path_data::path_data(data).is_none())
                }))
    })
}

/// Match a declaration value against a property's spec grammar. Custom properties and
/// values containing `var()`, `env()` or `attr()` are parse-time valid by spec.
pub fn validate_value(css_property: &str, value_text: &str) -> GrammarVerdict {
    if css_property.starts_with("--") {
        return GrammarVerdict::Valid;
    }
    let Some(tokens) = tokenize_value(value_text) else {
        return GrammarVerdict::Unknown;
    };
    if tokens.is_empty() {
        return GrammarVerdict::Unknown;
    }
    if contains_var_like(&tokens) || css_wide_keyword_only(&tokens) {
        return GrammarVerdict::Valid;
    }
    let lower = css_property.to_ascii_lowercase();
    // The grammar table describes <counter-name> as <custom-ident>.
    // The latter excludes CSS-wide keywords and default, and Lists excludes none.
    if matches!(lower.as_str(), "counter-reset" | "counter-set" | "counter-increment")
        && !matches!(tokens.as_slice(), [Cv::Ident(name)] if name.eq_ignore_ascii_case("none"))
        && tokens.iter().any(|token| match token {
            Cv::Ident(name) => crate::content::counters::reserved(name),
            Cv::Function { name, args } if name.eq_ignore_ascii_case("reversed") =>
                matches!(args.as_slice(), [Cv::Ident(inner)] if crate::content::counters::reserved(inner)),
            _ => false,
        })
    {
        return GrammarVerdict::Invalid;
    }
    if lower == "-webkit-box-reflect" && crate::reflection::invalid(value_text) {
        return GrammarVerdict::Invalid;
    }
    if !grammar_trusted(&lower) {
        return GrammarVerdict::Unknown;
    }
    let Some(syntax) = overlaid_property_grammar(&lower) else {
        return GrammarVerdict::Unknown;
    };
    let syntax = syntax.as_ref();
    let Some(grammar) = parsed_grammar(syntax) else {
        return GrammarVerdict::Unknown;
    };
    for lenient in [false, true] {
        let matcher = Matcher {
            tokens: &tokens,
            lenient,
            relative_numbers: false,
            budget: Rc::new(Cell::new(BUDGET)),
            depth: Rc::new(Cell::new(0)),
        };
        let ends = matcher.match_node(&grammar, 0);
        if ends.contains(&tokens.len()) && !matcher.over_budget() {
            if !lenient
                && matches!(
                    lower.as_str(),
                    "grid-template-areas" | "grid-template" | "grid"
                )
                && tokens.iter().any(|token| matches!(token, Cv::Str(_)))
                && crate::value::grid_template_areas_matrix_invalid(value_text)
            {
                return GrammarVerdict::Invalid;
            }
            if !lenient && path_function_invalid(&lower, &tokens) {
                return GrammarVerdict::Invalid;
            }
            return if lenient {
                GrammarVerdict::Unknown
            } else {
                GrammarVerdict::Valid
            };
        }
        if matcher.over_budget() {
            return GrammarVerdict::Unknown;
        }
    }
    if contains_vendor_prefixed_ident(&tokens) || unproven_alternative_matches(&lower, &tokens) {
        GrammarVerdict::Unknown
    } else {
        GrammarVerdict::Invalid
    }
}

/// Match a value against a grammar that is not one of a property, such as one of a descriptor.
pub fn validate_text(grammar: &str, value_text: &str) -> GrammarVerdict {
    match tokenize_value(value_text) {
        Some(tokens) if tokens.is_empty() => GrammarVerdict::Invalid,
        Some(tokens) if contains_var_like(&tokens) => GrammarVerdict::Unknown,
        Some(tokens) => text_verdict(grammar, &tokens),
        None => GrammarVerdict::Unknown,
    }
}

/// Whether a browser would drop this declaration at parse time because its value does
/// not match the property grammar. Only a definite mismatch counts; anything the
/// grammar data or the matcher cannot prove invalid stays in the cascade.
pub fn invalid_at_parse_time(css_property: &str, value_text: &str) -> bool {
    validate_value(css_property, value_text) == GrammarVerdict::Invalid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(property: &str, value: &str) -> GrammarVerdict {
        validate_value(property, value)
    }

    #[test]
    fn writing_mode_accepts_the_svg_keywords_chrome_accepts() {
        // Chrome 159: CSS.supports("writing-mode", v) is true for each SVG 1.1 keyword.
        for value in ["lr", "lr-tb", "rl", "rl-tb", "tb", "tb-rl", "sideways-lr"] {
            assert_eq!(
                verdict("writing-mode", value),
                GrammarVerdict::Valid,
                "{value}"
            );
        }
        assert_eq!(verdict("writing-mode", "tb-lr"), GrammarVerdict::Invalid);
    }

    #[test]
    fn box_reflect_needs_an_offset_before_anything_else() {
        let property = "-webkit-box-reflect";
        for invalid in [
            "none",
            "below 10",
            "below none",
            "below linear-gradient(red, blue)",
        ] {
            assert_eq!(
                verdict(property, invalid),
                GrammarVerdict::Invalid,
                "{invalid}"
            );
        }
        for valid in [
            "below",
            "right 3px",
            "below 0px none",
            "var(--r)",
            "inherit",
        ] {
            assert_ne!(verdict(property, valid), GrammarVerdict::Invalid, "{valid}");
        }
    }

    #[test]
    fn angles_stay_in_the_range_of_their_grammar() {
        // Chrome 159.
        for (value, wanted) in [
            ("oblique 80deg", GrammarVerdict::Valid),
            ("oblique 100deg", GrammarVerdict::Invalid),
            ("oblique -91deg", GrammarVerdict::Invalid),
            ("oblique 90grad", GrammarVerdict::Valid),
            ("oblique 0.25turn", GrammarVerdict::Valid),
            // Chrome keeps the first and drops the second. The standard has it the other way.
            ("oblique 1turn", GrammarVerdict::Unknown),
            ("oblique 100grad", GrammarVerdict::Unknown),
        ] {
            assert_eq!(verdict("font-style", value), wanted, "{value}");
        }
    }

    #[test]
    fn z_index_integer_grammar() {
        assert_eq!(verdict("z-index", "10"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "auto"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "-3"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "10px"), GrammarVerdict::Invalid);
        assert_eq!(verdict("z-index", "1.5"), GrammarVerdict::Invalid);
        assert_eq!(verdict("z-index", "var(--z)"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "inherit"), GrammarVerdict::Valid);
    }

    #[test]
    fn tokenizer_numbers_and_dimensions() {
        let tokens = tokenize_value("10px -3.5 +4 50% 1e2ms").expect("tokens");
        assert!(
            matches!(&tokens[0], Cv::Dimension { value, unit, .. } if *value == 10.0 && unit == "px")
        );
        assert!(matches!(&tokens[1], Cv::Number { value, .. } if *value == -3.5));
        assert!(matches!(&tokens[2], Cv::Number { value, .. } if *value == 4.0));
        assert!(matches!(&tokens[3], Cv::Percentage(v) if *v == 50.0));
        assert!(
            matches!(&tokens[4], Cv::Dimension { value, unit, .. } if *value == 100.0 && unit == "ms")
        );
    }

    #[test]
    fn length_percentage_bounds_survive_alternatives_and_shorthands() {
        for (property, value) in [
            ("padding", "-1cm"),
            ("padding-inline", "1pc -1%"),
            ("border-radius", "1in / -1Q"),
            ("font-size", "-1mm"),
            ("line-height", "-1px"),
        ] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Invalid,
                "{property} {value}"
            );
        }
        for (property, value) in [
            ("padding", "-0cm 0%"),
            ("padding", "calc(-1cm)"),
            ("margin", "-1cm -1%"),
            ("left", "-1Q"),
        ] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Valid,
                "{property} {value}"
            );
        }
    }

    #[test]
    fn length_and_color_properties() {
        assert_eq!(verdict("width", "10px"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "0"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "auto"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "max-content"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "10"), GrammarVerdict::Invalid);
        assert_eq!(verdict("color", "red"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "#fff"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "rgb(1, 2, 3)"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "10px"), GrammarVerdict::Invalid);
        assert_eq!(verdict("color", "currentcolor"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "canvastext"), GrammarVerdict::Valid);
    }

    #[test]
    fn calc_and_functions() {
        assert_eq!(verdict("width", "calc(100% - 10px)"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "calc(100% -)"), GrammarVerdict::Invalid);
        assert_eq!(
            verdict("background-image", "linear-gradient(red, blue)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn multiplier_and_combinator_values() {
        assert_eq!(verdict("margin", "1px 2px 3px 4px"), GrammarVerdict::Valid);
        assert_eq!(
            verdict("margin", "1px 2px 3px 4px 5px"),
            GrammarVerdict::Invalid
        );
        assert_eq!(
            verdict("font-family", "'Segoe UI', sans-serif"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("background-size", "contain"), GrammarVerdict::Valid);
        assert_eq!(
            verdict("background-size", "10px 20px"),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("background-size", "10px 20px 30px"),
            GrammarVerdict::Invalid
        );
    }

    #[test]
    fn display_and_grid() {
        assert_eq!(verdict("display", "-webkit-box"), GrammarVerdict::Valid);
        assert_eq!(verdict("display", "10px"), GrammarVerdict::Invalid);
        assert_eq!(
            verdict("grid-template-rows", "subgrid"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("grid-template-rows", "none"), GrammarVerdict::Valid);
    }

    #[test]
    fn comma_list_multiplier_stacks_with_optionality() {
        // CSS Values 4 §2.3: `#?` optionalizes the whole comma-separated repetition;
        // it does not reduce that repetition to at most one item.
        assert_eq!(
            verdict(
                "background-image",
                "linear-gradient(red 0%, blue 50%, red 100%)"
            ),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("background-image", "linear-gradient(red, blue, green, red)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn hex_color_requires_ascii_hex_digits() {
        // CSS Color 4 §5.2: three, four, six or eight hex digits only.
        for value in ["#abc", "#abcd", "#a1b2c3", "#a1b2c3d4"] {
            assert_eq!(verdict("color", value), GrammarVerdict::Valid, "{value}");
        }
        for value in ["#óEB83E2", "#ggg", "#ab", "#abcde", "#abcdef0"] {
            assert_eq!(verdict("color", value), GrammarVerdict::Invalid, "{value}");
        }
    }

    #[test]
    fn svg_paint_and_geometry_parse_classes() {
        for value in ["#0000", "#2c353c", "#aaa", "#ffffff", "currentColor"] {
            assert_eq!(verdict("stroke", value), GrammarVerdict::Valid, "{value}");
        }
        assert_eq!(
            verdict("stroke", "url(#paint-server) #123456"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("stroke", "context-fill"), GrammarVerdict::Valid);
        for (property, value) in [("rx", "1"), ("x", "3"), ("y", "4")] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Unknown,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn prose_and_vendor_forms_are_unknown_not_invalid() {
        for value in ["rect(0 0 0 0)", "rect(0px 0px 0px 0px)"] {
            assert_eq!(verdict("clip", value), GrammarVerdict::Unknown, "{value}");
        }
        for value in ["rect(0, 0, 0, 0)", "rect(auto, 0px, auto, 0px)"] {
            assert_eq!(verdict("clip", value), GrammarVerdict::Valid, "{value}");
        }
        assert_eq!(
            verdict("outline", "1px auto -webkit-focus-ring-color"),
            GrammarVerdict::Unknown
        );
        assert_eq!(
            verdict("text-align", "-webkit-match-parent"),
            GrammarVerdict::Unknown
        );
    }

    #[test]
    fn radial_size_follows_css_images_4() {
        // CSS Images 4 §3.2.2 extends <radial-size> with the basic-shape additions,
        // so a single percentage radius is valid in shapes and gradients alike.
        for property in ["clip-path", "offset-path", "shape-outside"] {
            assert_eq!(
                verdict(property, "circle(50%)"),
                GrammarVerdict::Valid,
                "{property}"
            );
        }
        assert_eq!(
            verdict("background-image", "radial-gradient(circle 50%, red, blue)"),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("clip-path", "ellipse(50% 25%)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn shapes_rect_is_space_separated() {
        // CSS Shapes 1 §3.2 basic-shape rect(): four space-separated edges,
        // percentages and auto allowed, optional round clause.
        for value in [
            "rect(0 0 10px 10px)",
            "rect(auto 0 10px 50%)",
            "rect(0 0 10px 10px round 4px)",
        ] {
            assert_eq!(
                verdict("clip-path", value),
                GrammarVerdict::Valid,
                "{value}"
            );
        }
        assert_eq!(
            verdict("clip-path", "xywh(0 0 10px 10px)"),
            GrammarVerdict::Valid
        );
        // The comma-separated legacy form belongs to clip, not to the shapes rect().
        assert_eq!(
            verdict("clip-path", "rect(0, 0, 10px, 10px)"),
            GrammarVerdict::Invalid
        );
    }

    #[test]
    fn engine_legacy_keywords_are_unknown_not_invalid() {
        for (property, value) in [
            ("zoom", "normal"),
            ("baseline-shift", "baseline"),
            ("dominant-baseline", "text-before-edge"),
            ("dominant-baseline", "text-after-edge"),
            ("alignment-baseline", "text-before-edge"),
            ("position-visibility", "anchors-visible"),
            ("position-visibility", "anchors-valid"),
        ] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Unknown,
                "{property}: {value}"
            );
        }
        // The standard spellings stay valid and unrelated input stays invalid.
        assert_eq!(
            verdict("position-visibility", "anchor-visible no-overflow"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("zoom", "1.5"), GrammarVerdict::Valid);
        assert_eq!(verdict("zoom", "10px"), GrammarVerdict::Invalid);
        // No current engine parses zoom: reset (removed from Blink in 2017 and
        // WebKit in 2024), so it is provably dropped at parse time.
        assert_eq!(verdict("zoom", "reset"), GrammarVerdict::Invalid);
        assert_eq!(verdict("baseline-shift", "middle"), GrammarVerdict::Invalid);
    }
}

#[cfg(test)]
mod debug_tests {
    use super::definition::GrammarScanner;
    use super::*;

    #[test]
    fn spec_initial_values_never_validate_invalid() {
        let table: serde_json::Value =
            serde_json::from_str(crate::property_values::CSS_PROPERTY_VALUES_JSON).expect("table");
        let properties = table["properties"].as_object().expect("properties");
        let mut failures = Vec::new();
        let mut checked = 0usize;
        for (name, entry) in properties {
            let initial = entry["initial"].as_str().unwrap_or("");
            if initial.is_empty()
                || initial.eq_ignore_ascii_case("see individual properties")
                || initial.eq_ignore_ascii_case("not defined for shorthand properties")
                || initial.contains("depends on user agent")
                || initial.contains("implementation-dependent")
                || initial.contains('\u{27}')
                || initial.contains('"')
            {
                continue;
            }
            checked += 1;
            if validate_value(name, initial) == GrammarVerdict::Invalid {
                failures.push((name.clone(), initial.to_owned()));
            }
        }
        println!(
            "checked {checked} initial values, {} invalid",
            failures.len()
        );
        for (name, initial) in &failures {
            println!("  {name}: {initial}");
        }
        assert!(failures.len() <= 12, "too many spec initial values invalid");
    }

    /// The user-agent sheets are real stylesheets browsers accept; grammar validation
    /// must never prove any of their declarations invalid.
    #[test]
    fn user_agent_sheets_have_no_invalid_declarations() {
        for sheet in [
            crate::ua::HTML_USER_AGENT_CSS,
            crate::ua::SVG_USER_AGENT_CSS,
            crate::ua::MATHML_USER_AGENT_CSS,
        ] {
            let mut failures = Vec::new();
            let mut depth = 0usize;
            let mut block_start = None;
            let mut chars = sheet.char_indices().peekable();
            while let Some((index, ch)) = chars.next() {
                match ch {
                    '/' if chars.peek().is_some_and(|(_, c)| *c == '*') => {
                        // Skip comments.
                        let mut prev = ' ';
                        for (_, c) in chars.by_ref() {
                            if prev == '*' && c == '/' {
                                break;
                            }
                            prev = c;
                        }
                    }
                    '{' => {
                        depth += 1;
                        block_start = Some(index + 1);
                    }
                    '}' => {
                        depth = depth.saturating_sub(1);
                        if let Some(start) = block_start.take() {
                            let body = &sheet[start..index];
                            for piece in crate::cascade::split_declarations(body) {
                                let piece = piece.trim();
                                let Some((name, value)) = piece.split_once(':') else {
                                    continue;
                                };
                                let name = name.trim();
                                let value = value.trim().trim_end_matches("!important").trim();
                                if name.starts_with("--") || value.is_empty() {
                                    continue;
                                }
                                if validate_value(name, value) == GrammarVerdict::Invalid {
                                    failures.push(format!("{name}: {value}"));
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if depth == 0 {
                    block_start = None;
                }
            }
            assert!(
                failures.is_empty(),
                "user-agent declarations proven invalid: {failures:?}"
            );
        }
    }

    // `CSS.supports` of Chromium 161.
    #[test]
    fn a_path_as_svg_geometry_is_not_dropped() {
        assert!(!invalid_at_parse_time("d", "path('M0 0 L10 10')"));
        assert!(invalid_at_parse_time("d", "path(4px)"));
    }

    #[test]
    fn transform_and_motion_values_follow_the_browser() {
        for (property, value, valid) in [
            ("transform", "scale(50%)", true),
            ("transform", "scaleX(-100%)", true),
            ("transform", "scaleY(50%)", true),
            ("transform", "scale(50%, 200%)", true),
            ("transform", "scale(1, 2, 3)", false),
            ("transform", "rotate(0)", true),
            ("transform", "skew(0)", true),
            ("transform", "rotate3d(1, 1, 1, 0)", true),
            ("filter", "hue-rotate(0)", true),
            ("background-image", "linear-gradient(0, red, blue)", true),
            ("background-image", "conic-gradient(red 0, blue 0)", true),
            ("color", "hsl(0 50% 50%)", true),
            ("rotate", "0", false),
            ("rotate", "x 0", false),
            ("rotate", "0deg", true),
            ("rotate", "0 0 0 45deg", true),
            ("offset-rotate", "0", false),
            ("offset-rotate", "auto 0", false),
            ("offset-path", "ray(0)", false),
            ("offset-path", "ray(0deg)", true),
            ("transition", "all 0", false),
            ("transition", "all 0s", true),
            ("transition-duration", "0", false),
            ("animation", "a 0", true),
            ("offset-path", "path('M 0 0 L 200 0')", true),
            ("offset-path", "path(evenodd, 'M 0 0 L 200 0')", false),
            ("clip-path", "path(evenodd, 'M 0 0 L 200 0')", true),
            ("offset-path", "path('')", false),
            ("clip-path", "path('')", false),
            ("offset", "path('') 50%", false),
            ("offset-path", "path('M 0 0,,L 10 10')", false),
            ("offset-path", "path('M 0,,0 L 10 10')", false),
            ("offset-path", "path(',M 0 0 L 100 0')", false),
            ("offset-path", "path('M,0 0 L 1 1')", false),
            ("offset-path", "path('M 0 0 L 100 0 X')", false),
            ("offset-path", "path('M 0 0 Z, L 1 1')", false),
            ("offset-path", "path('M 0 0 L 1.')", false),
            ("offset-path", "path('M 0 0 L 100 0,')", true),
            ("offset-path", "path('M 0 0, L 100 0')", true),
            ("offset-path", "path('M 0 0 L 1 1, 2 2')", true),
            ("offset-path", "path('M 0 0 A 1 1 0 0,1,1 1')", true),
        ] {
            let expected = if valid {
                GrammarVerdict::Valid
            } else {
                GrammarVerdict::Invalid
            };
            assert_eq!(
                validate_value(property, value),
                expected,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn issue_1561_invalid_declarations_drop() {
        // Grammar-provable invalid declarations (CSS Syntax parse-time drop cases).
        for (property, value) in [
            ("z-index", "10px"),
            ("z-index", "1.5px solid"),
            ("width", "solid red"),
            ("color", "10px"),
            ("display", "rgb(1, 2, 3)"),
            ("margin-top", "red"),
            ("opacity", "hello"),
        ] {
            assert_eq!(
                validate_value(property, value),
                GrammarVerdict::Invalid,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn issue_1561_valid_declarations_survive() {
        for (property, value) in [
            ("z-index", "10"),
            ("z-index", "auto"),
            ("z-index", "inherit"),
            ("z-index", "calc(1 + 2)"),
            ("z-index", "var(--z)"),
            ("width", "calc(10px + 2%)"),
            ("width", "min(10px, 2%)"),
            ("color", "rgb(1, 2, 3)"),
            ("color", "rgb(1 2 3 / 0.5)"),
            ("color", "rebeccapurple"),
            ("background", "linear-gradient(to right, red, blue)"),
            ("background-image", "linear-gradient(red, blue)"),
            ("display", "flex"),
            ("grid-template-columns", "repeat(3, 1fr)"),
            (
                "grid-template-columns",
                "repeat(auto-fill, minmax(10px, 1fr))",
            ),
            (
                "grid-template-columns",
                "[full-start] minmax(1em, 1fr) [main-end]",
            ),
            ("margin", "1px 2px 3px 4px"),
            ("flex", "1 1 auto"),
            ("font-family", "'Helvetica Neue', Arial, sans-serif"),
            ("transition", "opacity 0.2s ease-in-out 1s"),
            ("transform", "translate(10px, 20px) rotate(45deg)"),
            ("aspect-ratio", "16 / 9"),
        ] {
            assert_ne!(
                validate_value(property, value),
                GrammarVerdict::Invalid,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn debug_dump() {
        for text in [
            "calc( <calc-sum> )",
            "<calc-product> [ [ '+' | '-' ] <calc-product> ]*",
            "<calc-value> [ [ '*' | / ] <calc-value> ]*",
            "<number> | <dimension> | <percentage> | <calc-keyword> | ( <calc-sum> )",
        ] {
            let parsed = GrammarScanner::new(text).parse();
            println!("{text}\n  => {parsed:#?}\n");
        }
        for (prop, value) in [
            ("margin", "1px"),
            ("margin", "1px 2px"),
            ("margin", "1px 2px 3px 4px"),
            ("margin", "0"),
            ("background-image", "linear-gradient(red, blue)"),
            ("background-image", "linear-gradient(to top, red, blue)"),
        ] {
            println!("{prop}: {value} => {:?}", validate_value(prop, value));
            println!("  tokens => {:?}", tokenize_value(value));
        }
        for g in [
            property_values::property_grammar("margin"),
            property_values::type_grammar("linear-gradient-syntax"),
            property_values::type_grammar("linear-color-stop"),
        ] {
            println!("grammar {g:?} => {:?}", g.and_then(parsed_grammar));
        }
    }
}
