//! Presentational hints: HTML attributes that stand for CSS declarations with the
//! specificity of a universal selector (HTML Standard, "Rendering", §15.2 and the attribute
//! tables of §15.3 and §15.4). The attribute values follow the HTML microsyntaxes, not CSS.

use super::element_tree::ElementRecord;

pub(super) type Hints = Vec<(&'static str, String)>;

/// A length of the rules for parsing dimension values (HTML §2.3.4.4): a number, with a
/// percent sign for a percentage; anything after it is ignored.
fn dimension(raw: &str) -> Option<String> {
    let text = raw.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let whole = text.bytes().take_while(u8::is_ascii_digit).count();
    if whole == 0 {
        return None;
    }
    let mut end = whole;
    if text.as_bytes().get(end) == Some(&b'.') {
        end += 1 + text[end + 1..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
    }
    let number = text[..end].trim_end_matches('.').parse::<f64>().ok()?;
    let unit = if text[end..].starts_with('%') {
        "%"
    } else {
        "px"
    };
    Some(format!("{number}{unit}"))
}

/// A dimension above zero, for the attributes that ignore zero.
fn nonzero(raw: &str) -> Option<String> {
    dimension(raw).filter(|value| !value.starts_with("0px") && !value.starts_with("0%"))
}

/// The rules for parsing non-negative integers (HTML §2.3.4.2).
fn integer(raw: &str) -> Option<u32> {
    let text = raw.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let text = text.strip_prefix('+').unwrap_or(text);
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    text[..digits].parse().ok()
}

/// The rules for parsing a legacy color value (HTML §2.3.6).
fn legacy_color(raw: &str) -> Option<String> {
    let text = raw.trim_matches(|c: char| c.is_ascii_whitespace());
    if text.is_empty() || text.eq_ignore_ascii_case("transparent") {
        return None;
    }
    let named = text.bytes().all(|byte| byte.is_ascii_alphabetic());
    if named && dui_css::value::color(text).is_some() {
        return Some(text.to_owned());
    }
    let short = text.strip_prefix('#');
    if let Some(short) = short.filter(|short| short.len() == 3)
        && short.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Some(format!("#{short}"));
    }
    let mut digits: Vec<char> = Vec::new();
    for character in text.chars() {
        // Characters outside the basic plane count as two.
        digits.extend(std::iter::repeat_n(character, character.len_utf16()));
    }
    digits.truncate(128);
    if digits.first() == Some(&'#') {
        digits.remove(0);
    }
    for digit in &mut digits {
        if !digit.is_ascii_hexdigit() {
            *digit = '0';
        }
    }
    while digits.is_empty() || !digits.len().is_multiple_of(3) {
        digits.push('0');
    }
    let length = digits.len() / 3;
    let mut parts: Vec<&[char]> = digits.chunks(length).collect();
    if length > 8 {
        parts = parts.iter().map(|part| &part[length - 8..]).collect();
    }
    while parts[0].len() > 2 && parts.iter().all(|part| part[0] == '0') {
        parts = parts.iter().map(|part| &part[1..]).collect();
    }
    let mut out = String::from("#");
    for part in parts {
        if part.len() == 1 {
            out.push('0');
        }
        out.extend(part.iter().take(2));
    }
    Some(out)
}

/// The rules for parsing a legacy font size (HTML §15.3.4).
fn legacy_font_size(raw: &str) -> Option<&'static str> {
    let text = raw.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (relative, sign, text) = match text.as_bytes().first()? {
        b'+' => (true, 1, &text[1..]),
        b'-' => (true, -1, &text[1..]),
        _ => (false, 1, text),
    };
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let value: i64 = text[..digits].parse().ok()?;
    let value = if relative { 3 + sign * value } else { value };
    Some(match value.clamp(1, 7) {
        1 => "x-small",
        2 => "small",
        3 => "medium",
        4 => "large",
        5 => "x-large",
        6 => "xx-large",
        _ => "xxx-large",
    })
}

struct Element<'a> {
    elements: &'a [ElementRecord],
    at: usize,
}

impl<'a> Element<'a> {
    fn attr(&self, name: &str) -> Option<&'a str> {
        self.elements[self.at].attrs.get(name).map(String::as_str)
    }

    fn word(&self, name: &str) -> String {
        self.attr(name)
            .map(|value| value.trim().to_ascii_lowercase())
            .unwrap_or_default()
    }

    /// The table a cell, a row or a group of rows or columns belongs to.
    fn table(&self) -> Option<Self> {
        let mut at = self.elements[self.at].parent;
        for _ in 0..3 {
            let index = at?;
            let record = &self.elements[index];
            match record.tag.as_str() {
                "table" => {
                    return Some(Self {
                        elements: self.elements,
                        at: index,
                    });
                }
                "tr" | "tbody" | "thead" | "tfoot" | "colgroup" => at = record.parent,
                _ => return None,
            }
        }
        None
    }

    /// The width of the `border` attribute: 1 when it is there without a number.
    fn border(&self) -> Option<u32> {
        self.attr("border").map(|raw| integer(raw).unwrap_or(1))
    }
}

fn sized(element: &Element, out: &mut Hints, read: fn(&str) -> Option<String>) {
    for name in ["width", "height"] {
        if let Some(value) = element.attr(name).and_then(read) {
            out.push((name, value));
        }
    }
}

fn spaced(element: &Element, out: &mut Hints) {
    for (name, sides) in [
        ("hspace", ["margin-left", "margin-right"]),
        ("vspace", ["margin-top", "margin-bottom"]),
    ] {
        if let Some(value) = element.attr(name).and_then(dimension) {
            out.extend(sides.map(|side| (side, value.clone())));
        }
    }
}

fn table(element: &Element, out: &mut Hints) {
    sized(element, out, nonzero);
    if let Some(space) = element.attr("cellspacing").and_then(integer) {
        out.push(("border-spacing", format!("{space}px")));
    }
    let rules = element.word("rules");
    let ruled = matches!(rules.as_str(), "none" | "groups" | "rows" | "cols" | "all");
    if ruled {
        out.push(("border-collapse", "collapse".into()));
    }
    let color = element.attr("bordercolor").and_then(legacy_color);
    let border = element.border();
    let frame = element.word("frame");
    let line = if color.is_some() || border.is_none() {
        "solid"
    } else {
        "outset"
    };
    let sides = match frame.as_str() {
        "void" => Some([false; 4]),
        "above" => Some([true, false, false, false]),
        "below" => Some([false, false, true, false]),
        "hsides" => Some([true, false, true, false]),
        "lhs" => Some([false, false, false, true]),
        "rhs" => Some([false, true, false, false]),
        "vsides" => Some([false, true, false, true]),
        "box" | "border" => Some([true; 4]),
        _ => None,
    };
    if let Some(width) = border {
        out.push(("border-width", format!("{width}px")));
    } else if sides.is_some() {
        out.push(("border-width", "1px".into()));
    }
    if let Some(sides) = sides {
        let sides = sides.map(|shown| if shown { line } else { "hidden" });
        out.push(("border-style", sides.join(" ")));
    } else if border.is_some() {
        out.push(("border-style", line.into()));
    } else if ruled && rules != "none" {
        out.push(("border-style", "hidden".into()));
    }
    // The lines of a table are the shades of the text color, not of the light gray that
    // three-dimensional borders have elsewhere (measured in Chrome).
    if border.is_some() || sides.is_some() || ruled || color.is_some() {
        out.push((
            "border-color",
            color.unwrap_or_else(|| "currentcolor".into()),
        ));
    }
    match element.word("align").as_str() {
        "left" => out.push(("float", "left".into())),
        "right" => out.push(("float", "right".into())),
        "center" | "abscenter" | "absmiddle" | "middle" => {
            out.push(("margin-left", "auto".into()));
            out.push(("margin-right", "auto".into()));
        }
        _ => {}
    }
}

fn cell(element: &Element, out: &mut Hints) {
    sized(element, out, nonzero);
    if element.attr("nowrap").is_some() {
        out.push(("white-space", "nowrap".into()));
    }
    let Some(table) = element.table() else { return };
    if let Some(padding) = table.attr("cellpadding").and_then(integer) {
        out.push(("padding", format!("{padding}px")));
    }
    let color = table.attr("bordercolor").and_then(legacy_color);
    let style = match table.word("rules").as_str() {
        "none" | "groups" => return,
        "rows" => "solid none",
        "cols" => "none solid",
        "all" => "solid",
        _ if table.border().is_none_or(|width| width == 0) => return,
        _ if color.is_some() => "solid",
        _ => "inset",
    };
    out.push(("border-width", "1px".into()));
    out.push(("border-style", style.into()));
    out.push((
        "border-color",
        color.unwrap_or_else(|| "currentcolor".into()),
    ));
}

fn rule_line(element: &Element, out: &mut Hints) {
    match element.word("align").as_str() {
        "left" => {
            out.push(("margin-left", "0px".into()));
            out.push(("margin-right", "auto".into()));
        }
        "right" => {
            out.push(("margin-left", "auto".into()));
            out.push(("margin-right", "0px".into()));
        }
        _ => {}
    }
    if let Some(width) = element.attr("width").and_then(dimension) {
        out.push(("width", width));
    }
    let color = element.attr("color").and_then(legacy_color);
    let solid = color.is_some() || element.attr("noshade").is_some();
    if solid {
        out.push(("border-style", "solid".into()));
        // Browsers also fill the line, which a border of a fixed width does not.
        out.push((
            "background-color",
            color.clone().unwrap_or_else(|| "#808080".into()),
        ));
    }
    if let Some(color) = color {
        out.push(("border-color", color));
    }
    if let Some(size) = element.attr("size").and_then(integer) {
        if size <= 1 {
            out.push(("border-bottom-width", "0px".into()));
        } else {
            out.push(("height", format!("{}px", size - 2)));
        }
    }
}

fn embedded(element: &Element, tag: &str, out: &mut Hints) {
    match element.word("align").as_str() {
        side @ ("left" | "right") => {
            out.push(("float", side.into()));
            out.push(("vertical-align", "top".into()));
        }
        "top" => out.push(("vertical-align", "top".into())),
        "middle" => out.push(("vertical-align", "-webkit-baseline-middle".into())),
        "texttop" => out.push(("vertical-align", "text-top".into())),
        "absmiddle" | "abscenter" => out.push(("vertical-align", "middle".into())),
        "bottom" | "baseline" => out.push(("vertical-align", "baseline".into())),
        _ => {}
    }
    spaced(element, out);
    if tag == "iframe" {
        if let Some(raw) = element.attr("frameborder")
            && integer(raw).is_none_or(|width| width == 0)
        {
            out.push(("border-width", "0px".into()));
        }
    } else if let Some(width) = element.attr("border").and_then(integer)
        && matches!(tag, "img" | "input" | "object")
        && width > 0
    {
        out.push(("border-width", format!("{width}px")));
        out.push(("border-style", "solid".into()));
    }
    // Layout reads the size attributes of images itself, with their ratio.
    if !matches!(tag, "img" | "canvas") {
        sized(element, out, dimension);
    }
}

/// The declarations the attributes of an element stand for, except `align` as text
/// alignment. A repeated property is given by its last entry.
pub(super) fn declarations(elements: &[ElementRecord], at: usize) -> Hints {
    let element = Element { elements, at };
    let tag = elements[at].tag.to_ascii_lowercase();
    let mut out = Hints::new();
    let background = |out: &mut Hints| {
        if let Some(color) = element.attr("bgcolor").and_then(legacy_color) {
            out.push(("background-color", color));
        }
    };
    match tag.as_str() {
        "body" => {
            background(&mut out);
            if let Some(color) = element.attr("text").and_then(legacy_color) {
                out.push(("color", color));
            }
            for (names, sides) in [
                (
                    ["marginheight", "topmargin"],
                    ["margin-top", "margin-bottom"],
                ),
                (
                    ["marginwidth", "leftmargin"],
                    ["margin-left", "margin-right"],
                ),
            ] {
                let value = names
                    .iter()
                    .find_map(|name| element.attr(name).and_then(integer));
                if let Some(value) = value {
                    out.extend(sides.map(|side| (side, format!("{value}px"))));
                }
            }
        }
        "table" => {
            background(&mut out);
            table(&element, &mut out);
        }
        "td" | "th" => {
            background(&mut out);
            cell(&element, &mut out);
        }
        "tr" | "tbody" | "thead" | "tfoot" => {
            background(&mut out);
            if let Some(height) = element.attr("height").and_then(dimension) {
                out.push(("height", height));
            }
            if tag != "tr"
                && element
                    .table()
                    .is_some_and(|table| table.word("rules") == "groups")
            {
                for side in ["top", "bottom"] {
                    let property = |part| match (side, part) {
                        ("top", "width") => "border-top-width",
                        ("top", _) => "border-top-style",
                        (_, "width") => "border-bottom-width",
                        _ => "border-bottom-style",
                    };
                    out.push((property("width"), "1px".into()));
                    out.push((property("style"), "solid".into()));
                }
            }
        }
        "col" | "colgroup" => {
            if let Some(width) = element.attr("width").and_then(dimension) {
                out.push(("width", width));
            }
            if tag == "colgroup"
                && element
                    .table()
                    .is_some_and(|table| table.word("rules") == "groups")
            {
                out.push(("border-left-width", "1px".into()));
                out.push(("border-left-style", "solid".into()));
                out.push(("border-right-width", "1px".into()));
                out.push(("border-right-style", "solid".into()));
            }
        }
        "hr" => rule_line(&element, &mut out),
        "font" => {
            if let Some(color) = element.attr("color").and_then(legacy_color) {
                out.push(("color", color));
            }
            if let Some(size) = element.attr("size").and_then(legacy_font_size) {
                out.push(("font-size", size.into()));
            }
            if let Some(face) = element.attr("face").filter(|face| !face.trim().is_empty()) {
                out.push(("font-family", face.to_owned()));
            }
        }
        "marquee" => {
            background(&mut out);
            sized(&element, &mut out, dimension);
            spaced(&element, &mut out);
        }
        "img" | "iframe" | "object" | "embed" | "video" | "canvas" => {
            embedded(&element, &tag, &mut out);
        }
        "input" if element.word("type") == "image" => embedded(&element, &tag, &mut out),
        "textarea" if element.word("wrap") == "off" => {
            out.push(("white-space", "pre".into()));
        }
        _ => {}
    }
    if matches!(
        tag.as_str(),
        "td" | "th" | "tr" | "tbody" | "thead" | "tfoot" | "col" | "colgroup"
    ) {
        let align = element.word("valign");
        if matches!(align.as_str(), "top" | "middle" | "bottom" | "baseline") {
            out.push(("vertical-align", align));
        }
    }
    // HTML §3.2.6.2: `lang` sets the content language of the element and what is in it.
    match element.attr("lang") {
        Some("") => out.push(("-webkit-locale", "auto".into())),
        Some(tag) if crate::environment_layer::valid_bcp47_language_tag(tag) => {
            out.push(("-webkit-locale", format!("\"{tag}\"")));
        }
        Some(_) | None => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_values_follow_the_html_microsyntaxes() {
        // HTML §2.3.4.4 and §2.3.4.2.
        for (raw, value) in [
            ("80", Some("80px")),
            (" 12.5em", Some("12.5px")),
            ("50%", Some("50%")),
            ("7.", Some("7px")),
            ("*", None),
            ("-3", None),
        ] {
            assert_eq!(dimension(raw).as_deref(), value, "{raw}");
        }
        assert_eq!(nonzero("0"), None);
        assert_eq!(integer("+5px"), Some(5));
        assert_eq!(integer(""), None);
    }

    #[test]
    fn legacy_colors_are_read_as_chrome_reads_them() {
        // Chrome: `<font color="#12">` is rgb(1, 2, 0), `xyz` is black, and the example of
        // the specification, `chucknorris`, is rgb(192, 0, 0).
        assert_eq!(legacy_color("#12").as_deref(), Some("#010200"));
        assert_eq!(legacy_color("xyz").as_deref(), Some("#000000"));
        assert_eq!(legacy_color("chucknorris").as_deref(), Some("#c00000"));
        assert_eq!(legacy_color("Red").as_deref(), Some("Red"));
        assert_eq!(legacy_color("#0a8").as_deref(), Some("#0a8"));
        assert_eq!(legacy_color("ff8800").as_deref(), Some("#ff8800"));
        assert_eq!(legacy_color(" "), None);
        assert_eq!(legacy_color("transparent"), None);
    }

    #[test]
    fn legacy_font_sizes_count_from_three() {
        // Chrome: 1 is 10px, 2 is 13px, 7 and above 48px, `-2` 10px and `+1` 18px.
        assert_eq!(legacy_font_size("1"), Some("x-small"));
        assert_eq!(legacy_font_size("-2"), Some("x-small"));
        assert_eq!(legacy_font_size("+1"), Some("large"));
        assert_eq!(legacy_font_size("99"), Some("xxx-large"));
        assert_eq!(legacy_font_size("abc"), None);
    }
}
