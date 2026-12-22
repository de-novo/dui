//! What HTML form controls show, read from their attributes.
//!
//! `dui-layout` sizes a control from it and a painter draws it, so both use the same text.
//! The text itself is not in the document: HTML leaves the look of the fields of a date to
//! the user agent (HTML §4.10.5.1.7 to §4.10.5.1.11). The order and the placeholders here are
//! the ones Chrome shows in American English, the language dui expands documents in.

use dui_core::source_model as sm;

/// The kind of box an `<input>` is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// One line of text: `text`, `email`, `password`, `tel`, `url` and every unknown type.
    Text,
    Search,
    Number,
    DateTime(DateTimeKind),
    Checkbox,
    Radio,
    Range,
    Color,
    File,
    /// `submit`, `reset` and `button`.
    Button,
    Image,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateTimeKind {
    Date,
    Time,
    DateTimeLocal,
    Month,
    Week,
}

/// The kind of an `<input>` by its `type` attribute (HTML §4.10.5). An unknown type is text.
pub fn input_kind(kind: Option<&str>) -> InputKind {
    match kind.unwrap_or("text").to_ascii_lowercase().as_str() {
        "search" => InputKind::Search,
        "number" => InputKind::Number,
        "date" => InputKind::DateTime(DateTimeKind::Date),
        "time" => InputKind::DateTime(DateTimeKind::Time),
        "datetime-local" => InputKind::DateTime(DateTimeKind::DateTimeLocal),
        "month" => InputKind::DateTime(DateTimeKind::Month),
        "week" => InputKind::DateTime(DateTimeKind::Week),
        "checkbox" => InputKind::Checkbox,
        "radio" => InputKind::Radio,
        "range" => InputKind::Range,
        "color" => InputKind::Color,
        "file" => InputKind::File,
        "submit" | "reset" | "button" => InputKind::Button,
        "image" => InputKind::Image,
        "hidden" => InputKind::Hidden,
        _ => InputKind::Text,
    }
}

/// The label of a button that has none (HTML §4.10.5.1.18, §4.10.5.1.20).
pub fn default_button_label(kind: Option<&str>) -> &'static str {
    match kind.unwrap_or_default().to_ascii_lowercase().as_str() {
        "submit" | "image" => "Submit",
        "reset" => "Reset",
        _ => "",
    }
}

/// One piece of the text of a date or time control, from left to right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DateTimePart {
    /// Text between the fields.
    Separator(&'static str),
    /// A field, with the texts that decide how much room the control leaves for it.
    Field { shown: String, widest: Vec<String> },
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn digits(text: &str, count: std::ops::RangeInclusive<usize>) -> Option<u32> {
    (count.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `yyyy-mm` (HTML §2.3.5.1).
fn month(text: &str) -> Option<(u32, u32)> {
    let (year, month) = text.split_once('-')?;
    let year = digits(year, 4..=6).filter(|year| *year > 0)?;
    let month = digits(month, 2..=2).filter(|month| (1..=12).contains(month))?;
    Some((year, month))
}

/// `yyyy-mm-dd` (HTML §2.3.5.2).
fn date(text: &str) -> Option<(u32, u32, u32)> {
    let (rest, day) = text.rsplit_once('-')?;
    let (year, month) = month(rest)?;
    let day = digits(day, 2..=2).filter(|day| (1..=days_in(year, month)).contains(day))?;
    Some((year, month, day))
}

/// `yyyy-Www` (HTML §2.3.5.8).
fn week(text: &str) -> Option<(u32, u32)> {
    let (year, week) = text.split_once("-W")?;
    let year = digits(year, 4..=6).filter(|year| *year > 0)?;
    let week = digits(week, 2..=2).filter(|week| (1..=53).contains(week))?;
    Some((year, week))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Clock {
    hour: u32,
    minute: u32,
    second: u32,
    millisecond: u32,
}

/// `hh:mm`, `hh:mm:ss` and `hh:mm:ss.sss` (HTML §2.3.5.4).
fn clock(text: &str) -> Option<Clock> {
    let mut fields = text.split(':');
    let hour = digits(fields.next()?, 2..=2).filter(|hour| *hour < 24)?;
    let minute = digits(fields.next()?, 2..=2).filter(|minute| *minute < 60)?;
    let (second, millisecond) = match fields.next() {
        None => (0, 0),
        Some(seconds) => {
            let (whole, part) = seconds.split_once('.').unwrap_or((seconds, "0"));
            let digit_count = u32::try_from(part.len()).ok()?;
            let part = digits(part, 1..=3)? * 10_u32.pow(3_u32.checked_sub(digit_count)?);
            (
                digits(whole, 2..=2).filter(|second| *second < 60)?,
                part,
            )
        }
    };
    fields.next().is_none().then_some(Clock {
        hour,
        minute,
        second,
        millisecond,
    })
}

fn field(value: Option<String>, placeholder: &str, widest: Vec<String>) -> DateTimePart {
    let mut widest = widest;
    widest.push(placeholder.to_owned());
    DateTimePart::Field {
        shown: value.unwrap_or_else(|| placeholder.to_owned()),
        widest,
    }
}

fn two(value: Option<u32>, placeholder: &str) -> DateTimePart {
    field(
        value.map(|value| format!("{value:02}")),
        placeholder,
        vec!["00".to_owned()],
    )
}

/// The fields and separators of a date or time control. `attribute` gives the attributes of
/// the element, `value` among them as the control has it now. A value that does not parse is
/// no value, and the fields show their placeholders (HTML §4.10.5.1.7).
pub fn date_time_parts(
    kind: DateTimeKind,
    attribute: impl Fn(&str) -> Option<String>,
) -> Vec<DateTimePart> {
    use DateTimePart::Separator;
    let value = attribute("value").unwrap_or_default();
    // The room for a year is the one of the latest year the control takes. Without a `max`
    // that has six digits (HTML §2.3.5.1 leaves the limit open).
    let last = attribute("max").unwrap_or_default();
    let year_digits = last
        .split(['-', 'T'])
        .next()
        .filter(|year| digits(year, 4..=6).is_some())
        .map_or(6, str::len);
    let year = |year: Option<u32>, placeholder: &str| {
        field(
            year.map(|year| format!("{year:04}")),
            placeholder,
            vec!["0".repeat(year_digits)],
        )
    };
    let day_parts = |value: Option<(u32, u32, u32)>| {
        vec![
            two(value.map(|(_, month, _)| month), "mm"),
            Separator("/"),
            two(value.map(|(_, _, day)| day), "dd"),
            Separator("/"),
            year(value.map(|(year, _, _)| year), "yyyy"),
        ]
    };
    let step = attribute("step")
        .and_then(|step| step.trim().parse::<f64>().ok())
        .filter(|step| *step > 0.0)
        .unwrap_or(60.0);
    let time_parts = |value: Option<Clock>| {
        let whole = |of: f64| (step / of).fract() == 0.0;
        let milliseconds = !whole(1.0) || value.is_some_and(|value| value.millisecond > 0);
        let seconds =
            milliseconds || !whole(60.0) || value.is_some_and(|value| value.second > 0);
        let mut parts = vec![
            two(value.map(|value| (value.hour + 11) % 12 + 1), "--"),
            Separator(":"),
            two(value.map(|value| value.minute), "--"),
        ];
        if seconds {
            parts.extend([Separator(":"), two(value.map(|value| value.second), "--")]);
        }
        if milliseconds {
            parts.extend([
                Separator("."),
                field(
                    value.map(|value| format!("{:03}", value.millisecond)),
                    "---",
                    vec!["000".to_owned()],
                ),
            ]);
        }
        parts.extend([
            Separator(" "),
            field(
                value.map(|value| if value.hour < 12 { "AM" } else { "PM" }.to_owned()),
                "--",
                vec!["AM".to_owned(), "PM".to_owned()],
            ),
        ]);
        parts
    };
    match kind {
        DateTimeKind::Date => day_parts(date(&value)),
        DateTimeKind::Time => time_parts(clock(&value)),
        DateTimeKind::DateTimeLocal => {
            let value = value
                .split_once(['T', ' '])
                .and_then(|(day, time)| Some((date(day)?, clock(time)?)));
            let mut parts = day_parts(value.map(|(day, _)| day));
            parts.push(Separator(", "));
            parts.extend(time_parts(value.map(|(_, time)| time)));
            parts
        }
        DateTimeKind::Month => {
            let value = month(&value);
            let name = value
                .and_then(|(_, month)| MONTHS.get(usize::try_from(month).ok()?.checked_sub(1)?));
            vec![
                field(
                    name.map(|name| (*name).to_owned()),
                    "---------",
                    MONTHS.iter().map(|name| (*name).to_owned()).collect(),
                ),
                Separator(" "),
                year(value.map(|(year, _)| year), "----"),
            ]
        }
        DateTimeKind::Week => {
            let value = week(&value);
            vec![
                Separator("Week "),
                two(value.map(|(_, week)| week), "--"),
                Separator(", "),
                year(value.map(|(year, _)| year), "----"),
            ]
        }
    }
}

/// How many characters the longest value of a number control has, when `min`, `max` and
/// `step` limit it. Without all of them the control has the width of a text field.
pub fn number_characters(attribute: impl Fn(&str) -> Option<String>) -> Option<usize> {
    let number = |name: &str| {
        attribute(name)
            .map(|text| text.trim().to_owned())
            .filter(|text| text.parse::<f64>().is_ok_and(f64::is_finite))
    };
    let step = match attribute("step") {
        Some(step) if step.trim().eq_ignore_ascii_case("any") => return None,
        Some(_) => number("step").unwrap_or_else(|| "1".to_owned()),
        None => "1".to_owned(),
    };
    let (low, high) = (number("min")?, number("max")?);
    let decimals = |text: &str| text.split_once('.').map_or(0, |(_, part)| part.len());
    let whole = |text: &str| text.split('.').next().unwrap_or(text).len();
    let places = [&low, &high, &step]
        .into_iter()
        .map(|text| decimals(text))
        .max()
        .unwrap_or(0);
    let point = if places > 0 { places + 1 } else { 0 };
    Some(whole(&low).max(whole(&high)) + point)
}

/// The literal value of an attribute, as HTML text. A boolean attribute that is present is
/// the empty text, and one that is `false` is absent, as in the models of component sources.
pub fn attribute(element: &sm::Element, name: &str) -> Option<String> {
    match element.props.get(name)? {
        sm::Expr::Literal { value } => literal_text(value),
        _ => None,
    }
}

fn literal_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        serde_json::Value::Bool(true) => Some(String::new()),
        serde_json::Value::Bool(false)
        | serde_json::Value::Null
        | serde_json::Value::Array(_)
        | serde_json::Value::Object(_) => None,
    }
}

/// One line of the list of a `<select>`: an option or the label of a group of options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectRow {
    pub text: String,
    /// The label of an `<optgroup>`, which is bold.
    pub group: bool,
    /// An option inside an `<optgroup>`.
    pub grouped: bool,
    pub selected: bool,
    pub disabled: bool,
    /// An `<hr>` between options.
    pub rule: bool,
}

fn collapsed(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

fn text_of(nodes: &[sm::Node], out: &mut String) {
    for node in nodes {
        match node {
            sm::Node::Text(text) => {
                for part in &text.parts {
                    if let sm::Expr::Literal { value } = part {
                        out.push_str(&literal_text(value).unwrap_or_default());
                    }
                }
            }
            sm::Node::Element(element) => text_of(&element.children, out),
            sm::Node::Fragment(fragment) => text_of(&fragment.children, out),
            _ => {}
        }
    }
}

fn push_rows(nodes: &[sm::Node], group: Option<bool>, out: &mut Vec<SelectRow>) {
    for node in nodes {
        match node {
            sm::Node::Element(element) => {
                let disabled = attribute(element, "disabled").is_some() || group == Some(true);
                let row = |text: String| SelectRow {
                    text,
                    group: false,
                    grouped: group.is_some(),
                    selected: attribute(element, "selected").is_some(),
                    disabled,
                    rule: false,
                };
                match element.tag.to_ascii_lowercase().as_str() {
                    "option" => {
                        let label = attribute(element, "label").filter(|label| !label.is_empty());
                        out.push(row(label.unwrap_or_else(|| {
                            let mut text = String::new();
                            text_of(&element.children, &mut text);
                            collapsed(&text)
                        })));
                    }
                    "optgroup" => {
                        out.push(SelectRow {
                            group: true,
                            selected: false,
                            ..row(attribute(element, "label").unwrap_or_default())
                        });
                        push_rows(&element.children, Some(disabled), out);
                    }
                    "hr" => out.push(SelectRow {
                        rule: true,
                        ..row(String::new())
                    }),
                    _ => {}
                }
            }
            sm::Node::Fragment(fragment) => push_rows(&fragment.children, group, out),
            _ => {}
        }
    }
}

/// The lines of the list of a `<select>` in document order.
pub fn select_rows(element: &sm::Element) -> Vec<SelectRow> {
    let mut rows = Vec::new();
    push_rows(&element.children, None, &mut rows);
    rows
}

/// How many lines the list of a `<select>` shows, or `None` when it is a closed menu
/// (HTML §4.10.7: `multiple` shows a list of four).
pub fn list_lines(element: &sm::Element) -> Option<f64> {
    let multiple = attribute(element, "multiple").is_some();
    let size = attribute(element, "size")
        .and_then(|size| {
            let size = size.trim_start();
            let end = size
                .find(|character: char| !character.is_ascii_digit())
                .unwrap_or(size.len());
            size[..end].parse::<u32>().ok()
        })
        .filter(|size| *size > 0)
        .map(f64::from);
    match size {
        Some(size) if multiple || size > 1.0 => Some(size),
        Some(_) => None,
        None => multiple.then_some(4.0),
    }
}

/// What an option inside a group starts with in a closed menu.
pub const MENU_INDENT: &str = "\u{a0}\u{a0}\u{a0}\u{a0}";

#[cfg(test)]
mod tests {
    use super::*;

    fn text(kind: DateTimeKind, attributes: &[(&str, &str)]) -> String {
        date_time_parts(kind, |name| {
            attributes
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
        .into_iter()
        .map(|part| match part {
            DateTimePart::Separator(text) => text.to_owned(),
            DateTimePart::Field { shown, .. } => shown,
        })
        .collect()
    }

    #[test]
    fn date_and_time_controls_show_what_chrome_shows() {
        use DateTimeKind as K;
        for (kind, value, shown) in [
            (K::Date, "", "mm/dd/yyyy"),
            (K::Date, "2024-03-05", "03/05/2024"),
            (K::Date, "2023-02-29", "mm/dd/yyyy"),
            (K::Date, "2024-02-29", "02/29/2024"),
            (K::Time, "", "--:-- --"),
            (K::Time, "13:45", "01:45 PM"),
            (K::Time, "00:05", "12:05 AM"),
            (K::Time, "13:45:30", "01:45:30 PM"),
            (K::Time, "24:00", "--:-- --"),
            (K::DateTimeLocal, "", "mm/dd/yyyy, --:-- --"),
            (K::DateTimeLocal, "2024-03-05T13:45", "03/05/2024, 01:45 PM"),
            (K::Month, "", "--------- ----"),
            (K::Month, "2024-03", "March 2024"),
            (K::Week, "", "Week --, ----"),
            (K::Week, "2024-W10", "Week 10, 2024"),
        ] {
            assert_eq!(text(kind, &[("value", value)]), shown, "{kind:?} {value}");
        }
        assert_eq!(text(K::Time, &[("step", "1")]), "--:--:-- --");
        assert_eq!(text(K::Time, &[("step", "0.5")]), "--:--:--.--- --");
        assert_eq!(
            text(K::Time, &[("value", "01:02:03.5")]),
            "01:02:03.500 AM"
        );
    }

    #[test]
    fn a_limited_number_has_the_room_of_its_longest_value() {
        // Chrome, 13.3333px Arial with 7px digits: 12, 26, 33 and 54px, which is 7px a
        // character and 5px more. Without a limit the field is as wide as a text field.
        let count = |attributes: &[(&str, &str)]| {
            number_characters(|name| {
                attributes
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
            })
        };
        assert_eq!(count(&[("min", "1"), ("max", "5")]), Some(1));
        assert_eq!(count(&[("min", "0"), ("max", "100")]), Some(3));
        assert_eq!(count(&[("min", "0"), ("max", "1000")]), Some(4));
        assert_eq!(
            count(&[("min", "-5"), ("max", "1000"), ("step", "0.01")]),
            Some(7)
        );
        assert_eq!(count(&[("max", "5")]), None);
        assert_eq!(count(&[("min", "1"), ("max", "5"), ("step", "any")]), None);
    }
}
