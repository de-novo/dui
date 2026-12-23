//! The style values the painter reports as not drawn, each with its reason. The report asks
//! the shared painter's own rules first (`effects::support`, `shared::support` and
//! `shared::paints_property`); these are the reasons for every value that remains. A value
//! this table accepts needs no reason; anything it does not know is reported by name.

use super::{
    BTreeMap, BTreeSet, RValue, RenderEnv, RenderIssue, as_length, css_paint_noop,
    decoration_detail_relevant, dot_pattern_spec, effect_limits, fill_layers, gpui_absolute,
    parse_box_shadow, placement_limits, simple_style_shows_nothing, text_limits,
    uniform_edge_value, unsupported,
};

type Values = BTreeMap<String, RValue>;

/// The value's keyword, if it is one.
fn keyword(value: &RValue) -> Option<&str> {
    match value {
        RValue::Keyword(keyword) => Some(keyword),
        RValue::Length(_)
        | RValue::Number(_)
        | RValue::Color(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => None,
    }
}

/// The issues of the box's style values, in the order of the properties below.
pub(crate) fn style_issues(values: &Values, env: &RenderEnv) -> Vec<RenderIssue> {
    let mut issues = Vec::new();
    let mut used = BTreeSet::new();
    layout(values, &mut used, &mut issues);
    sizes(values, &mut used, &mut issues);
    text(values, &mut used, &mut issues);
    borders(values, &mut used, &mut issues);
    paint(values, env, &mut used, &mut issues);
    rest(values, &used, &mut issues);
    issues
}

/// A keyword property: `known` keywords need no reason, another keyword gets `unknown` and
/// a value of another kind `expected`.
fn keyword_rule(
    issues: &mut Vec<RenderIssue>,
    (property, value): (&str, &RValue),
    known: &[&str],
    (unknown, expected): (&str, &str),
) {
    match keyword(value) {
        Some(keyword) if known.contains(&keyword) => {}
        Some(_) => issues.push(unsupported(property, unknown)),
        None => issues.push(unsupported(property, expected)),
    }
}

/// A keyword property: the keywords GPUI draws, then the reasons for an unknown keyword
/// and for a value that is not a keyword.
type KeywordRule = (
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
);

/// Display and flex keywords, in the order they are reported; `wrap` comes last.
const KEYWORD_RULES: [KeywordRule; 7] = [
    (
        "display",
        &[
            "block",
            "flex",
            "inline-flex",
            "grid",
            "inline-grid",
            "none",
        ],
        "GPUI has no native inline or table display mode",
        "expected a keyword",
    ),
    (
        "direction",
        &["row", "column", "row-reverse", "column-reverse", "overlay"],
        "unknown layout direction",
        "expected a keyword",
    ),
    (
        "alignItems",
        &["start", "center", "end", "stretch", "baseline"],
        "unknown alignment keyword",
        "unknown alignment keyword",
    ),
    (
        "alignSelf",
        &["auto", "start", "center", "end", "stretch", "baseline"],
        "unknown self-alignment keyword",
        "unknown self-alignment keyword",
    ),
    (
        "alignContent",
        &[
            "start",
            "center",
            "end",
            "stretch",
            "spaceBetween",
            "spaceAround",
            "spaceEvenly",
        ],
        "unknown content-alignment keyword",
        "unknown content-alignment keyword",
    ),
    (
        "justifyContent",
        &[
            "start",
            "center",
            "end",
            "spaceBetween",
            "spaceAround",
            "spaceEvenly",
        ],
        "unknown justification keyword",
        "unknown justification keyword",
    ),
    (
        "wrap",
        &["wrap", "wrap-reverse", "nowrap"],
        "unknown flex wrap value",
        "unknown flex wrap value",
    ),
];

/// Display, flex and grid placement, overflow and positioning.
fn layout(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    for (property, known, unknown, expected) in KEYWORD_RULES.into_iter().take(6) {
        if let Some(value) = values.get(property) {
            used.insert(property);
            keyword_rule(issues, (property, value), known, (unknown, expected));
        }
    }
    inline_alignment(values, used, issues);
    flex_items(values, used, issues);
    positioning(values, used, issues);
}

/// How flex items grow, shrink, wrap and are ordered.
fn flex_items(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    for property in ["grow", "shrink"] {
        if let Some(RValue::Number(_)) = values.get(property) {
            used.insert(property);
        }
    }
    if let Some(value) = values.get("wrap") {
        used.insert("wrap");
        let (property, known, unknown, expected) = KEYWORD_RULES[6];
        keyword_rule(issues, (property, value), known, (unknown, expected));
    }
    if let Some(value) = values.get("flexBasis") {
        used.insert("flexBasis");
        if keyword(value) != Some("auto") && as_length(value).is_none() {
            issues.push(unsupported("flexBasis", "expected a length or auto"));
        }
    }
    if values.contains_key("order") {
        used.insert("order");
        issues.push(unsupported("order", "GPUI 0.2 Style has no order field"));
    }
}

/// Overflow, positioning, offsets and stacking order.
fn positioning(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    for property in ["overflowX", "overflowY"] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let known = ["visible", "clip", "hidden", "scroll"];
            if !keyword(value).is_some_and(|keyword| known.contains(&keyword)) {
                issues.push(unsupported(property, "overflow auto has no exact GPUI API"));
            }
        }
    }
    if let Some(value) = values.get("position") {
        used.insert("position");
        keyword_rule(
            issues,
            ("position", value),
            &["relative", "absolute", "static"],
            (
                "fixed and sticky positioning have no native GPUI API",
                "expected a keyword",
            ),
        );
    }
    for property in ["top", "right", "bottom", "left"] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            if as_length(value).is_none() {
                issues.push(unsupported(property, "expected a length"));
            }
        }
    }
    if values.contains_key("zIndex") {
        used.insert("zIndex");
        issues.push(unsupported("zIndex", "GPUI 0.2 Style has no z-order field"));
    }
}

/// Inline-axis alignment, which GPUI's style has no field for.
fn inline_alignment(
    values: &Values,
    used: &mut BTreeSet<&'static str>,
    issues: &mut Vec<RenderIssue>,
) {
    let rules: [(&'static str, &[&str], &str, &str); 2] = [
        (
            "justifyItems",
            &["start", "center", "end", "stretch"],
            "GPUI Style has no public justify_items field",
            "unknown inline-alignment keyword",
        ),
        (
            "justifySelf",
            &["auto", "start", "center", "end", "stretch"],
            "GPUI Style has no public justify_self field",
            "unknown inline self-alignment keyword",
        ),
    ];
    for (property, known, no_field, unknown) in rules {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let reason = match keyword(value) {
                Some(keyword) if known.contains(&keyword) => no_field,
                Some("baseline") => {
                    "inline-axis baseline alignment is not supported by dui-layout or GPUI"
                }
                Some(_) | None => unknown,
            };
            issues.push(unsupported(property, reason));
        }
    }
}

/// Box sizing, sizes, gaps, padding and margins.
fn sizes(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    if let Some(value) = values.get("boxSizing") {
        used.insert("boxSizing");
        if !matches!(keyword(value), Some("content-box" | "border-box")) {
            issues.push(unsupported(
                "boxSizing",
                "expected content-box or border-box",
            ));
        }
    }
    // Layout gives the box its other side.
    if let Some(value) = values.get("aspectRatio") {
        used.insert("aspectRatio");
        if !matches!(value, RValue::Number(_)) && keyword(value) != Some("auto") {
            issues.push(unsupported("aspectRatio", "expected a number or auto"));
        }
    }
    for property in [
        "width",
        "height",
        "minWidth",
        "maxWidth",
        "minHeight",
        "maxHeight",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match keyword(value) {
                Some("auto" | "fill") => {}
                Some("fit") => issues.push(unsupported(
                    property,
                    "GPUI Length has no fit-content value",
                )),
                Some(_) | None => {
                    if as_length(value).is_none() {
                        issues.push(unsupported(
                            property,
                            "expected a length or supported sizing keyword",
                        ));
                    }
                }
            }
        }
    }
    for property in [
        "gap",
        "rowGap",
        "columnGap",
        "paddingTop",
        "paddingBottom",
        "paddingStart",
        "paddingEnd",
        "marginTop",
        "marginBottom",
        "marginStart",
        "marginEnd",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let auto_margin = keyword(value) == Some("auto") && property.starts_with("margin");
            if !auto_margin && as_length(value).is_none() {
                issues.push(unsupported(property, "expected a length"));
            }
        }
    }
}

/// Colors, opacity and text styles.
fn text(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    for property in ["color", "background", "opacity"] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let fits = match value {
                RValue::Color(_) => property != "opacity",
                RValue::Number(_) => property == "opacity",
                RValue::Length(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => false,
            };
            if !fits {
                issues.push(unsupported(property, "unexpected value kind"));
            }
        }
    }
    if values.contains_key("fontFamily") {
        used.insert("fontFamily");
    }
    if let Some(value) = values.get("fontSize") {
        used.insert("fontSize");
        if as_length(value).and_then(gpui_absolute).is_none() {
            issues.push(unsupported(
                "fontSize",
                "percentage font sizes have no absolute GPUI text size",
            ));
        }
    }
    if let Some(RValue::Number(_)) = values.get("fontWeight") {
        used.insert("fontWeight");
    }
    if let Some(value) = values.get("fontStyle") {
        used.insert("fontStyle");
        if !matches!(keyword(value), Some("italic" | "normal")) {
            issues.push(unsupported("fontStyle", "GPUI supports normal and italic"));
        }
    }
    if let Some(value) = values.get("lineHeight") {
        used.insert("lineHeight");
        if !matches!(value, RValue::Number(_) | RValue::Length(_)) {
            issues.push(unsupported("lineHeight", "expected a length or number"));
        }
    }
    let rules: [(&'static str, &[&str], &str, &str); 2] = [
        (
            "textAlign",
            &["center", "right", "end", "left", "start", "justify"],
            "unknown text alignment",
            "expected a keyword",
        ),
        (
            "textDecorationLine",
            &["underline", "line-through", "none"],
            "unsupported decoration line",
            "expected a keyword",
        ),
    ];
    for (property, known, unknown, expected) in rules {
        if let Some(value) = values.get(property) {
            used.insert(property);
            keyword_rule(issues, (property, value), known, (unknown, expected));
        }
    }
    if let Some(value) = values.get("whiteSpace") {
        used.insert("whiteSpace");
        if !matches!(keyword(value), Some("nowrap" | "normal")) {
            issues.push(unsupported(
                "whiteSpace",
                "GPUI supports normal and nowrap only",
            ));
        }
    }
}

/// Border widths, colors, styles and radii.
fn borders(values: &Values, used: &mut BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    let widths = [
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ];
    for property in widths {
        let value = values.get(property).or_else(|| values.get("borderWidth"));
        if value.is_some_and(|value| as_length(value).and_then(gpui_absolute).is_none()) {
            issues.push(unsupported(
                property,
                "GPUI absolute edge lengths do not accept percentages",
            ));
        }
    }
    let colors = [
        "borderTopColor",
        "borderRightColor",
        "borderBottomColor",
        "borderLeftColor",
    ];
    match uniform_edge_value(values, "borderColor", colors) {
        Ok(Some(RValue::Color(_)) | None) => {}
        Ok(Some(_)) => issues.push(unsupported("borderColor", "expected a color")),
        Err(error) => issues.push(error),
    }
    let styles = [
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ];
    match uniform_edge_value(values, "borderStyle", styles).map(|value| value.map(keyword)) {
        Ok(Some(Some("solid" | "dashed" | "none" | "hidden")) | None) => {}
        Ok(Some(Some(_))) => issues.push(unsupported(
            "borderStyle",
            "GPUI has only solid and dashed border styles",
        )),
        Ok(Some(None)) => issues.push(unsupported("borderStyle", "expected a keyword")),
        Err(error) => issues.push(error),
    }
    let named = ["borderWidth", "borderColor", "borderStyle"];
    for property in named.into_iter().chain(widths).chain(colors).chain(styles) {
        if values.contains_key(property) {
            used.insert(property);
        }
    }
    for property in [
        "borderRadius",
        "borderTopLeftRadius",
        "borderTopRightRadius",
        "borderBottomRightRadius",
        "borderBottomLeftRadius",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            if as_length(value).and_then(gpui_absolute).is_none() {
                issues.push(unsupported(
                    property,
                    "percentage radii have no native GPUI API",
                ));
            }
        }
    }
}

/// Shadows, fill layers and the dot pattern.
fn paint(
    values: &Values,
    env: &RenderEnv,
    used: &mut BTreeSet<&'static str>,
    issues: &mut Vec<RenderIssue>,
) {
    let parts = [
        "shadowX",
        "shadowY",
        "shadowBlur",
        "shadowSpread",
        "shadowColor",
    ];
    if let Some(value) = values.get("boxShadow") {
        used.insert("boxShadow");
        match keyword(value) {
            Some(list) => issues.extend(parse_box_shadow(list, 1., 1.).1),
            None => issues.push(unsupported(
                "boxShadow",
                "expected canonical serialized shadow keyword",
            )),
        }
    } else if parts.iter().any(|property| values.contains_key(*property)) {
        used.extend(parts);
    }
    if let Some(RValue::FillLayers(fill_layers)) = values.get("fillLayers") {
        used.insert("fillLayers");
        issues.extend(fill_layers::validate(fill_layers, env));
    }
    for property in ["dotRadius", "dotColor", "tileWidth", "tileHeight"] {
        if values.contains_key(property) {
            used.insert(property);
        }
    }
    if let Err(error) = dot_pattern_spec(values) {
        issues.push(error);
    }
}

/// The properties with a fixed reason, then every value the rules above do not know.
fn rest(values: &Values, used: &BTreeSet<&'static str>, issues: &mut Vec<RenderIssue>) {
    let mut used = used.clone();
    let decoration_line = match values.get("textDecorationLine") {
        Some(RValue::Keyword(keyword)) => Some(keyword.as_str()),
        _ => None,
    };
    for property in [
        "gridColumnMinimum",
        "letterSpacing",
        "wordSpacing",
        "textShadow",
        "borderCollapse",
        "verticalAlign",
        "textTransform",
        "backdropBlur",
        "writingDirection",
        "gridTemplateColumns",
        "gridTemplateRows",
        "gridColumnStart",
        "gridColumnSpan",
        "gridRowStart",
        "gridRowSpan",
        "transform",
        "transformOriginX",
        "transformOriginY",
        "isolation",
        "fontOpticalSize",
        "lineSpacing",
        "zoom",
        "textDecorationColor",
        "textDecorationStyle",
        "textDecorationThickness",
        "textUnderlineOffset",
        "textUnderlinePosition",
        "textDecorationSkipInk",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            if css_paint_noop(property, value) {
                continue;
            }
            let reason = match property {
                "gridColumnMinimum" => "automatic responsive grid tracks have no native GPUI API",
                "letterSpacing" => "GPUI text styles have no letter-spacing field",
                "wordSpacing" => "word spacing requires the shared text painter",
                "textShadow" => "glyph shadows require the shared text painter",
                "borderCollapse" | "verticalAlign" => "table/inline layout has no native GPUI API",
                "textTransform" => "GPUI text styles have no text-transform field",
                "backdropBlur" => "GPUI has no backdrop blur paint API",
                "writingDirection" => "GPUI layout is left-to-right only",
                "boxSizing" => "GPUI sizing is border-box and has no content-box mode",
                "gridTemplateColumns" | "gridTemplateRows" => {
                    "GPUI grid exposes counts, not arbitrary track lists"
                }
                "gridColumnStart" | "gridColumnSpan" | "gridRowStart" | "gridRowSpan" => {
                    "arbitrary grid placement is not solid in the GPUI fixture path"
                }
                "transform" | "transformOriginX" | "transformOriginY" => {
                    "element paint transforms have no public GPUI style API"
                }
                "isolation" => "GPUI has no explicit stacking-context isolation style",
                "fontOpticalSize" => "GPUI font features do not expose optical sizing",
                "lineSpacing" => "GPUI exposes line height, not independent line spacing",
                "zoom" => {
                    "shared-layout geometry is scaled, but zoom-aware paint lengths are not implemented"
                }
                "textDecorationColor" | "textDecorationStyle" | "textDecorationThickness" => {
                    "the modeled decoration detail mapping is not implemented in the GPUI text path"
                }
                "textUnderlineOffset" | "textUnderlinePosition" => {
                    "GPUI text styles have no underline offset or position control"
                }
                "textDecorationSkipInk" => "GPUI text styles have no skip-ink control",
                _ => "no native GPUI API",
            };
            if decoration_detail_relevant(property, decoration_line) {
                issues.push(unsupported(property, reason));
            }
        }
    }

    for (property, value) in values {
        if !used.contains(property.as_str()) {
            if css_paint_noop(property, value) || simple_style_shows_nothing(values, property) {
                continue;
            }
            let reason = text_limits::reason(property)
                .or_else(|| placement_limits::reason(property))
                .or_else(|| effect_limits::reason(property))
                .unwrap_or("no native GPUI API");
            issues.push(unsupported(property, reason));
        }
    }
}
