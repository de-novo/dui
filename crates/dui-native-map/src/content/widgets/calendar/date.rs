//! UTC civil arithmetic independent of the host clock and local zone.
//! Months and days normalize across boundaries for wheels and grids.
use super::{F, Locale, int, num, text};

pub const DAY: i64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(pub i64);

#[derive(Clone, Copy, Debug)]
pub struct Fields {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

fn before(year: i64) -> i64 {
    let last = year - 1;
    last * 365 + last.div_euclid(4) - last.div_euclid(100) + last.div_euclid(400)
}

fn offset(year: i64, month: i64) -> i64 {
    let leap = month > 2 && before(year + 1) - before(year) == 366;
    [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(month - 1) as usize] + i64::from(leap)
}

impl Date {
    pub fn utc(year: i64, month: i64, day: i64) -> Self {
        let year = if (0..=99).contains(&year) {
            year + 1900
        } else {
            year
        };
        Self::civil(year, month, day)
    }

    pub fn civil(year: i64, month: i64, day: i64) -> Self {
        let m = month.saturating_sub(1);
        let year = year.saturating_add(m.div_euclid(12)).clamp(-300000, 300000);
        let days = before(year) - before(1970) + offset(year, m.rem_euclid(12) + 1) - 1;
        Self(days.saturating_add(day).saturating_mul(DAY))
    }

    pub fn time(self, h: i64, m: i64, s: i64) -> Self {
        let seconds = h
            .saturating_mul(3600)
            .saturating_add(m.saturating_mul(60))
            .saturating_add(s);
        Self(self.0.saturating_add(seconds.saturating_mul(1000)))
    }

    pub fn fields(self) -> Fields {
        let day = self.0.div_euclid(DAY) + before(1970);
        let mut year = (day * 400).div_euclid(146097) + 1;
        while before(year) > day {
            year -= 1
        }
        while before(year + 1) <= day {
            year += 1
        }
        let day = day - before(year);
        let month = (2..=12).find(|&m| offset(year, m) > day).unwrap_or(13) - 1;
        let seconds = self.0.rem_euclid(DAY) / 1000;
        Fields {
            year,
            month,
            day: day - offset(year, month) + 1,
            hour: seconds / 3600,
            minute: seconds / 60 % 60,
            second: seconds % 60,
        }
    }

    pub fn weekday(self) -> i64 {
        (self.0.div_euclid(DAY) + 4).rem_euclid(7)
    }

    pub fn start(self) -> Self {
        let f = self.fields();
        Self::utc(f.year, f.month, 1)
    }

    pub fn next(self) -> Self {
        let f = self.fields();
        Self::utc(f.year, f.month + 1, 1)
    }

    pub fn value(self) -> F {
        num(self.0)
    }

    pub fn from(v: &F) -> Option<Self> {
        int(v).map(Self)
    }

    pub fn iso(self) -> String {
        let f = self.fields();
        format!("{:04}-{:02}-{:02}", f.year, f.month, f.day)
    }
}

fn fields(v: &F) -> Option<Date> {
    let args = v.field("arguments").unwrap_or(v);
    let get = |k: &str, default| args.field(k).map_or(Some(default), int);
    let day = Date::utc(int(args.at("year"))?, get("month", 1)?, get("day", 1)?);
    Some(day.time(get("hour", 0)?, get("minute", 0)?, get("second", 0)?))
}

fn zone_suffix(s: &str) -> bool {
    if s.ends_with('Z') {
        return true;
    }
    let Some((_, tail)) = s.rsplit_once(['+', '-']) else {
        return false;
    };
    let digits = tail.replace(':', "");
    digits.len() == 4
        && digits.bytes().all(|c| c.is_ascii_digit())
        && (tail.len() == 4 || tail.as_bytes().get(2) == Some(&b':'))
}

pub fn instant(v: &F) -> bool {
    v.number().is_some() || v.text().is_some_and(zone_suffix)
}

fn american(s: &str) -> Option<Date> {
    let mut parts = s.split('/');
    let (month, day, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || month.len() > 2 || day.len() > 2 || year.len() != 4 {
        return None;
    }
    Some(Date::utc(
        year.parse().ok()?,
        month.parse().ok()?,
        day.parse().ok()?,
    ))
}

pub fn parse(v: &F, zone: &str, locale: &Locale) -> Option<Date> {
    if v.is_object() {
        return fields(v);
    }
    let time = if let Some(s) = v.text() {
        if let Some(date) = american(s) {
            return Some(date);
        }
        let input = if !zone_suffix(s) && s.contains('T') {
            format!("{s}Z")
        } else {
            s.to_owned()
        };
        int(locale.ask("parse", "", &text(&input), &F::Null))?
    } else {
        v.number()?.trunc() as i64
    };
    if time.unsigned_abs() > 8_640_000_000_000_000 {
        return None;
    }
    if !instant(v) || zone == "UTC" {
        return Some(Date(time));
    }
    let mut options = F::object([("timeZone", text(zone)), ("hourCycle", text("h23"))]);
    for key in ["year", "month", "day", "hour", "minute", "second"] {
        options.put(key, text("numeric"))
    }
    let response = locale.ask("date", "en-US", &num(time), &options);
    let mut local = F::object([]);
    for part in response.at("parts").items() {
        if let (Some(key), Some(value)) = (
            part.string("type"),
            part.string("value").and_then(|s| s.parse::<i64>().ok()),
        ) {
            local.put(key, num(value))
        }
    }
    fields(&local)
}

pub fn seconds(v: &F) -> Option<f64> {
    if let Some(n) = v.number() {
        return Some(n);
    }
    if !v.is_object() {
        return None;
    }
    let args = v.field("arguments").unwrap_or(v);
    let n = |k: &str| args.field(k).map_or(Some(0.), F::number);
    let total = n("hours")? * 3600. + n("minutes")? * 60. + n("seconds")?;
    total.is_finite().then_some(total)
}
