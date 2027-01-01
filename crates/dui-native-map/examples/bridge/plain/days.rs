//! Days and their fields in UTC, for an instant in milliseconds.

/// The farthest that a date of the host can be from 1970, in milliseconds.
pub(crate) const FARTHEST: f64 = 8.64e15;
pub(crate) const DAY: i64 = 86_400_000;

/// The fields of an instant in UTC. A month counts from 0 and a weekday from Sunday.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fields {
    pub(crate) year: i64,
    pub(crate) month: i64,
    pub(crate) day: i64,
    pub(crate) hour: i64,
    pub(crate) minute: i64,
    pub(crate) second: i64,
    pub(crate) weekday: i64,
}
/// The days from 1970 to the first of March of a year. The leap day ends such a year.
fn march(year: i64) -> i64 {
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) - 719_468
}
/// The fields at a time in milliseconds, and nothing for a time that no date has.
pub(crate) fn fields(time: f64) -> Option<Fields> {
    if !time.is_finite() || time.abs() > FARTHEST {
        return None;
    }
    let time = time.trunc() as i64;
    let (days, inside) = (time.div_euclid(DAY), time.rem_euclid(DAY) / 1000);
    let mut year = ((days + 719_468) * 400).div_euclid(146_097) - 1;
    while march(year + 1) <= days {
        year += 1
    }
    let inner = days - march(year);
    let from_march = (5 * inner + 2) / 153;
    let month = (from_march + 2) % 12;
    Some(Fields {
        year: year + i64::from(month < 2),
        month,
        day: inner - (153 * from_march + 2) / 5 + 1,
        hour: inside / 3600,
        minute: inside / 60 % 60,
        second: inside % 60,
        weekday: (days + 4).rem_euclid(7),
    })
}
/// The time of a day at midnight in UTC. A month or a day past its end counts on.
pub(crate) fn midnight(year: f64, month: f64, day: f64) -> f64 {
    let (year, month, day) = (year.trunc(), month.trunc(), day.trunc());
    if ![year, month, day].iter().all(|part| part.abs() < 1e9) {
        return f64::NAN;
    }
    let months = year as i64 * 12 + month as i64 - 2;
    let from_march = months.rem_euclid(12);
    let days = march(months.div_euclid(12)) + (153 * from_march + 2) / 5 + day as i64 - 1;
    let time = (days * DAY) as f64;
    if time.abs() > FARTHEST {
        f64::NAN
    } else {
        time
    }
}
