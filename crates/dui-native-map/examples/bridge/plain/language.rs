//! How a language writes a date, from the patterns in fixtures/native-dates/languages.json. A
//! language, a format or a time zone that is not recorded there is an error.
use super::days::*;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recorded {
    languages: Vec<Language>,
    /// From when on a zone has an offset from UTC in minutes.
    zones: BTreeMap<String, Vec<(i64, i64)>>,
    zones_end: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Language {
    tags: Vec<String>,
    pub(crate) language: String,
    hour_cycle: Cycle,
    /// The first of the ten digits.
    pub(crate) zero: char,
    names: Vec<Vec<String>>,
    formats: BTreeMap<String, Vec<Part>>,
    /// Two dates of a format as one text, by the first field in which they differ. Dates that
    /// differ in another field only are written as one date.
    ranges: BTreeMap<String, BTreeMap<String, Vec<Part>>>,
}
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Cycle {
    H12,
    H23,
}
#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Part {
    Literal(String),
    Field {
        #[serde(flatten)]
        field: Field,
        /// What the language writes after a number, as in 3월.
        #[serde(default)]
        suffix: String,
        /// Of the second date of a range.
        #[serde(default)]
        end: bool,
    },
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Field {
    Year(Width),
    Month(Form),
    Day(Width),
    Hour(Hours),
    Minute(Width),
    Second(Width),
    /// The number of a list of names.
    Weekday(usize),
    DayPeriod(usize),
}
#[derive(Clone, Copy, Deserialize)]
enum Width {
    #[serde(rename = "numeric")]
    Plain,
    #[serde(rename = "2-digit")]
    Two,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Form {
    Number(Width),
    Name(usize),
}
#[derive(Clone, Copy, Deserialize)]
enum Hours {
    #[serde(rename = "h12")]
    Half,
    #[serde(rename = "h12 2-digit")]
    HalfTwo,
    #[serde(rename = "h23")]
    Whole,
    #[serde(rename = "h23 2-digit")]
    WholeTwo,
}

static RECORDED: LazyLock<Recorded> = LazyLock::new(|| {
    let text = include_str!("../../../../../fixtures/native-dates/languages.json");
    serde_json::from_str(text).expect("the recorded languages")
});

/// What fixtures/native-dates/plurals.json has for many more languages than those above.
#[derive(Deserialize)]
struct Plurals {
    plurals: Vec<Plural>,
    /// The regions by the first day of their week, from 1 for Monday.
    weeks: BTreeMap<String, Vec<String>>,
    /// The usual region of a language, also of one with a script.
    regions: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Plural {
    languages: Vec<String>,
    /// The numbers below 200 of each form but the last one, `other`.
    forms: BTreeMap<String, Vec<u8>>,
}
static PLURALS: LazyLock<Plurals> = LazyLock::new(|| {
    let text = include_str!("../../../../../fixtures/native-dates/plurals.json");
    serde_json::from_str(text).expect("the recorded plurals")
});
/// A tag without its private part and without a calendar and digits, which change no week, no
/// region and no plural.
fn plain(tag: &str) -> &str {
    let tag = tag.split_once("-x-").map_or(tag, |(plain, _)| plain);
    let calendar = tag.split_once("-u-ca-gregory-nu-");
    calendar.map_or(tag, |(plain, _)| plain)
}
/// Why a tag has no answer. One that is no tag at all fails as it does in Node.
fn unanswered(tag: &str, reason: String) -> String {
    let mut parts = tag.split('-');
    let word = |part: &str, sizes: std::ops::RangeInclusive<usize>| {
        sizes.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
    };
    let is_language = |part: &str| {
        word(part, 2..=8) && part.len() != 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic())
    };
    if parts.next().is_some_and(is_language) && parts.all(|part| word(part, 1..=8)) {
        reason
    } else {
        "RangeError: Incorrect locale information provided".to_owned()
    }
}
/// The region of a tag, or the usual one of its language.
pub(crate) fn region(tag: &str) -> Result<String, String> {
    let whole = plain(tag);
    let failed = || unanswered(tag, format!("the region of {tag} is not recorded"));
    if let Some(usual) = PLURALS.regions.get(whole) {
        return Ok(usual.clone());
    }
    let (rest, given) = whole.rsplit_once('-').ok_or_else(failed)?;
    let language = rest.split('-').next().unwrap_or(rest);
    let mut regions = PLURALS.weeks.values().flatten();
    if !PLURALS.regions.contains_key(language) || !regions.any(|region| region == given) {
        return Err(failed());
    }
    Ok(given.into())
}
/// The first day of the week, from 1 for Monday to 7 for Sunday.
pub(crate) fn first_day(tag: &str) -> Result<f64, String> {
    let region = region(tag)?;
    let mut weeks = PLURALS.weeks.iter();
    let day = weeks.find(|(_, regions)| regions.contains(&region));
    let day = day.and_then(|(day, _)| day.parse().ok());
    day.ok_or_else(|| format!("the week of {tag} is not recorded"))
}
/// The form of a counted word: zero, one, two, few, many or other.
pub(crate) fn plural(tag: &str, number: f64) -> Result<&'static str, String> {
    let known = |tag: &str| {
        let mut all = PLURALS.plurals.iter();
        all.find(|one| one.languages.iter().any(|known| known == tag))
    };
    let whole = plain(tag);
    let language = whole.split('-').next().unwrap_or(whole);
    // Portuguese alone counts otherwise in some of its regions.
    let found = if language == "pt" && !matches!(whole, "pt" | "pt-BR" | "pt-PT") {
        None
    } else {
        known(whole).or_else(|| known(language))
    };
    let found =
        found.ok_or_else(|| unanswered(tag, format!("the plurals of {tag} are not recorded")))?;
    if number.fract() != 0. || !(0. ..1e6).contains(&number) {
        return Err(format!("the plural of {number} in {tag} is not recorded"));
    }
    let number = number as u32;
    let number = if number < 200 {
        number
    } else {
        100 + number % 100
    };
    let form = found.forms.iter();
    let mut form = form.filter(|(_, all)| all.iter().any(|known| u32::from(*known) == number));
    Ok(form.next().map_or("other", |(form, _)| form.as_str()))
}

/// A language by its tag. A private part makes no difference. A calendar and digits do, except
/// for a language that has these ones anyway: its tag is recorded without them.
pub(crate) fn language(tag: &str) -> Result<&'static Language, String> {
    let plain = tag.split_once("-x-").map_or(tag, |(plain, _)| plain);
    let plain = plain.strip_suffix("-u-ca-gregory-nu-latn").unwrap_or(plain);
    let mut all = RECORDED.languages.iter();
    all.find(|one| one.tags.iter().any(|known| known == plain))
        .ok_or_else(|| unanswered(tag, format!("the language {tag} is not recorded")))
}
impl Language {
    /// A number with the digits of the language.
    pub(crate) fn digits(&self, number: &str) -> String {
        let own = |c: char| {
            let digit = c.to_digit(10)?;
            char::from_u32(u32::from(self.zero) + digit)
        };
        number.chars().map(|c| own(c).unwrap_or(c)).collect()
    }
    pub(crate) fn has_long_day(&self) -> bool {
        self.hour_cycle == Cycle::H23
    }
}

/// What a format can ask for, in the order of the recorded names.
const OPTIONS: [&str; 9] = [
    "weekday",
    "year",
    "month",
    "day",
    "hour",
    "minute",
    "second",
    "hourCycle",
    "timeStyle",
];
#[derive(Clone)]
pub(crate) struct Writer {
    language: &'static Language,
    parts: &'static [Part],
    format: String,
    zone: Option<String>,
    is_half_day: bool,
}
impl Writer {
    pub(crate) fn new(tag: &str, options: &[(String, String)]) -> Result<Self, String> {
        let language = language(tag)?;
        let known = |name: &str| OPTIONS.contains(&name) || name == "timeZone";
        if let Some((name, _)) = options.iter().find(|(name, _)| !known(name)) {
            return Err(format!("the date option {name} is not recorded"));
        }
        let given = |name: &str| {
            let mut options = options.iter();
            options
                .find(|(known, _)| known == name)
                .map(|(_, value)| value)
        };
        let format = OPTIONS
            .iter()
            .filter_map(|name| Some(format!("{name}:{}", given(name)?)));
        let format = format.collect::<Vec<_>>().join(" ");
        let parts = language.formats.get(&format);
        let parts =
            parts.ok_or_else(|| format!("the format [{format}] of {tag} is not recorded"))?;
        let is_half_day = parts.iter().any(|part| {
            matches!(
                part,
                Part::Field {
                    field: Field::Hour(Hours::Half | Hours::HalfTwo),
                    ..
                }
            )
        });
        let zone = given("timeZone").cloned();
        Ok(Self {
            language,
            parts,
            format,
            zone,
            is_half_day,
        })
    }
    /// Whether the hours count to 12 only.
    pub(crate) fn is_half_day(&self) -> bool {
        self.is_half_day
    }
    /// The kinds of the parts in their order, which no date changes.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = &'static str> {
        self.parts.iter().map(Part::kind)
    }
    fn local(&self, time: f64) -> Result<f64, String> {
        match self.zone.as_deref() {
            Some("UTC") => Ok(time),
            Some(zone) => {
                let steps = RECORDED.zones.get(zone);
                let steps = steps.ok_or_else(|| format!("the time zone {zone} is not recorded"))?;
                let known = steps.iter().rfind(|(from, _)| *from as f64 <= time);
                let known = known.filter(|_| time < RECORDED.zones_end as f64);
                let (_, offset) =
                    known.ok_or_else(|| format!("the time {time} in {zone} is not recorded"))?;
                Ok(time + (*offset * 60_000) as f64)
            }
            None => Err("a date needs a time zone".into()),
        }
    }
    fn at(&self, time: f64) -> Result<Fields, String> {
        fields(self.local(time)?).ok_or_else(|| "RangeError: Invalid time value".into())
    }
    pub(crate) fn parts(&self, time: f64) -> Result<Vec<(&'static str, String)>, String> {
        let at = self.at(time)?;
        Ok(self.written(self.parts, [&at, &at]))
    }
    /// Two dates as one text, with what both share left out.
    pub(crate) fn range(&self, from: f64, to: f64) -> Result<Vec<(&'static str, String)>, String> {
        let known = self.language.ranges.get(&self.format);
        let known = known
            .ok_or_else(|| format!("a range of the format [{}] is not recorded", self.format))?;
        let ends = [&self.at(from)?, &self.at(to)?];
        let split = |at: &Fields| {
            let half = i64::from(at.hour >= 12);
            let day = [at.year, at.month, at.day, half];
            [day, [at.hour, at.minute, at.second, 0]].concat()
        };
        let names = [
            "year",
            "month",
            "day",
            "dayPeriod",
            "hour",
            "minute",
            "second",
        ];
        let place = split(ends[0])
            .iter()
            .zip(split(ends[1]))
            .position(|(from, to)| *from != to);
        let level = place.and_then(|place| known.get(*names.get(place)?));
        Ok(self.written(level.map_or(self.parts, Vec::as_slice), ends))
    }
    fn written(&self, parts: &[Part], ends: [&Fields; 2]) -> Vec<(&'static str, String)> {
        let one = |part: &Part| {
            let at = ends[usize::from(part.is_end())];
            (part.kind(), part.text(at, self.language))
        };
        parts.iter().map(one).collect()
    }
    pub(crate) fn text(&self, time: f64) -> Result<String, String> {
        Ok(self
            .parts(time)?
            .into_iter()
            .map(|(_, text)| text)
            .collect())
    }
}
impl Width {
    fn text(self, number: i64) -> String {
        match self {
            Width::Plain => number.to_string(),
            Width::Two => format!("{number:02}"),
        }
    }
}
impl Part {
    fn is_end(&self) -> bool {
        matches!(self, Part::Field { end: true, .. })
    }
    fn kind(&self) -> &'static str {
        match self {
            Part::Literal(_) => "literal",
            Part::Field { field, .. } => match field {
                Field::Year(_) => "year",
                Field::Month(_) => "month",
                Field::Day(_) => "day",
                Field::Hour(_) => "hour",
                Field::Minute(_) => "minute",
                Field::Second(_) => "second",
                Field::Weekday(_) => "weekday",
                Field::DayPeriod(_) => "dayPeriod",
            },
        }
    }
    fn text(&self, at: &Fields, language: &Language) -> String {
        let (field, suffix) = match self {
            Part::Literal(text) => return text.clone(),
            Part::Field { field, suffix, .. } => (field, suffix),
        };
        let name = |list: usize, place: i64| language.names[list][place as usize].clone();
        let half = (at.hour + 11) % 12 + 1;
        let number = |width: Width, number: i64| language.digits(&width.text(number));
        let text = match *field {
            // The year before 1 is written as 1, without its era.
            Field::Year(width) => number(width, if at.year > 0 { at.year } else { 1 - at.year }),
            Field::Month(Form::Number(width)) => number(width, at.month + 1),
            Field::Month(Form::Name(list)) => name(list, at.month),
            Field::Day(width) => number(width, at.day),
            Field::Hour(Hours::Half) => number(Width::Plain, half),
            Field::Hour(Hours::HalfTwo) => number(Width::Two, half),
            Field::Hour(Hours::Whole) => number(Width::Plain, at.hour),
            Field::Hour(Hours::WholeTwo) => number(Width::Two, at.hour),
            Field::Minute(width) => number(width, at.minute),
            Field::Second(width) => number(width, at.second),
            Field::Weekday(list) => name(list, at.weekday),
            Field::DayPeriod(list) => name(list, i64::from(at.hour >= 12)),
        };
        text + suffix
    }
}

#[cfg(test)]
#[path = "language_tests.rs"]
mod tests;
