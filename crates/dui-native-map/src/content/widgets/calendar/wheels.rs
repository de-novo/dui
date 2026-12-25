//! Generate each visible row as a half-open interval. A row can be
//! missing, visible but disabled, or selectable.
use super::date::Fields;
use super::{DAY, Date, F, Found, Locale, at, flag, indexed, int, num, present, text};

struct Writer<'a> {
    rule: &'a F,
    locale: &'a Locale<'a>,
    forms: &'a F,
    alone: bool,
}

impl Writer<'_> {
    fn number(&self, n: i64, width: usize) -> String {
        if present(self.forms) {
            self.locale.number(n, width)
        } else {
            format!("{n:0width$}")
        }
    }

    fn around(&self, kind: &str, n: i64) -> String {
        let pattern = self.forms.string(kind).unwrap_or("{}");
        let Some((left, rest)) = pattern.split_once('{') else {
            return pattern.into();
        };
        let Some((size, right)) = rest.split_once('}') else {
            return pattern.into();
        };
        format!("{left}{}{right}", self.number(n, size.parse().unwrap_or(1)))
    }

    fn label(&self, d: Date, month: bool) -> String {
        if month {
            let names = if self.alone && self.forms.has("monthsAlone") {
                "monthsAlone"
            } else {
                "months"
            };
            if let Some(value) = self
                .forms
                .at(names)
                .items()
                .get(d.fields().month as usize - 1)
                .and_then(F::text)
            {
                return if self.alone {
                    self.locale.capital(value)
                } else {
                    value.into()
                };
            }
        }
        let data = self.locale.date(d, self.rule.at("format"));
        if !present(self.forms)
            && let Some(join) = self.rule.string("join")
        {
            return super::locale::joined(data.at("parts").items(), join);
        }
        data.string("text").unwrap_or_default().into()
    }

    fn widest(&self, month: bool) -> String {
        let mut names = vec![];
        for m in 1..=12 {
            let value = self.label(Date::utc(2018, m, 25), month);
            if !names.contains(&value) {
                names.push(value)
            }
        }
        names.join("\n")
    }
}

struct Row {
    step: i64,
    value: String,
    open: bool,
}

struct Column<'a> {
    writer: Writer<'a>,
    kind: &'a str,
    values: &'a F,
    date: Date,
    first: Option<Date>,
    last: Option<Date>,
}

impl Column<'_> {
    fn year_limit(&self, first: bool) -> i64 {
        let (key, index, limit, default) = if first {
            ("firstYear", 0, self.first, 1)
        } else {
            ("lastYear", 1, self.last, i64::MAX)
        };
        let rule = self.writer.rule;
        int(self.values.at(key))
            .or_else(|| {
                let bounds = rule.field("years")?.items();
                limit
                    .map(|d| d.fields().year)
                    .or_else(|| bounds.get(index).and_then(int))
            })
            .unwrap_or(default)
    }

    fn time_row(&self, step: i64, midnight: Date, digits: usize) -> Option<(String, Date, i64)> {
        let w = &self.writer;
        let spec = w.rule;
        let Fields {
            hour,
            minute,
            second,
            ..
        } = self.date.fields();
        let long = flag(self.values, "is24Hour");
        Some(match self.kind {
            "hour" => {
                if flag(spec, "ends") && !(0..24).contains(&(hour + step)) {
                    return None;
                }
                let h = (hour + step).rem_euclid(24);
                let size = if present(w.forms) {
                    2
                } else if long {
                    digits
                } else {
                    1
                };
                (
                    w.number(if long { h } else { (h + 11) % 12 + 1 }, size),
                    midnight.time(h, 0, 0),
                    3_600_000,
                )
            }
            "minute" | "second" => {
                let minutes = self.kind == "minute";
                let inc = int(self
                    .values
                    .at(if minutes { "minuteStep" } else { "secondStep" }))
                .unwrap_or(1)
                    % 60;
                let n = ((if minutes { minute } else { second }) + step * inc).rem_euclid(60);
                let d = if minutes {
                    midnight.time(hour, n, 0)
                } else {
                    midnight.time(hour, minute, n)
                };
                (w.number(n, digits), d, if minutes { 60_000 } else { 1000 })
            }
            "period" => {
                let half = hour / 12 + step;
                if long || !(0..=1).contains(&half) {
                    return None;
                }
                let label = self
                    .values
                    .at("words")
                    .at("periods")
                    .items()
                    .get(half as usize)
                    .and_then(F::text)
                    .unwrap_or(if half == 0 { "AM" } else { "PM" });
                (
                    label.into(),
                    midnight.time(hour % 12 + half * 12, 0, 0),
                    3_600_000,
                )
            }
            _ => return None,
        })
    }

    fn row(&self, step: i64) -> Option<Row> {
        let w = &self.writer;
        let spec = w.rule;
        let Fields {
            year, month, day, ..
        } = self.date.fields();
        let midnight = Date::utc(year, month, day);
        let digits = int(spec.at("digits")).unwrap_or(1) as usize;
        if matches!(self.kind, "month" | "day") && flag(spec, "stops") && step != 0 {
            let limit = if step < 0 { self.first } else { self.last };
            if limit.is_some_and(|d| d.0.div_euclid(DAY) == self.date.0.div_euclid(DAY)) {
                return None;
            }
        }
        let mut missing = false;
        let (value, from, length) = match self.kind {
            "month" => {
                let d = Date::utc(year, (month - 1 + step).rem_euclid(12) + 1, 1);
                (w.label(d, true), d, d.next().0 - d.0)
            }
            "day" => {
                let length = if spec.string("length") == Some("month") {
                    (midnight.next().0 - midnight.start().0) / DAY
                } else {
                    31
                };
                let n = (day - 1 + step).rem_euclid(length) + 1;
                let d = Date::utc(year, month, n);
                missing = d.fields().month != month;
                let shown = if present(w.forms) {
                    w.around("day", n)
                } else {
                    w.number(n, digits)
                };
                (shown, d, DAY)
            }
            "year" => {
                let y = year + step;
                if y < self.year_limit(true) || y > self.year_limit(false) {
                    return None;
                }
                let d = Date::utc(y, 1, 1);
                (w.around("year", y), d, Date::utc(y + 1, 1, 1).0 - d.0)
            }
            "date" => {
                let d = Date::utc(year, month, day + step);
                let today = at(self.values, "today").is_some_and(|v| v >= d && v.0 < d.0 + DAY);
                let value = self
                    .values
                    .at("words")
                    .string("today")
                    .filter(|_| today)
                    .map_or_else(|| w.label(d, false), String::from);
                (value, d, DAY)
            }
            _ => self.time_row(step, midnight, digits)?,
        };
        let open = !missing
            && self.first.is_none_or(|d| d.0 < from.0 + length)
            && self.last.is_none_or(|d| d >= from);
        (self.kind != "date" || open).then_some(Row { value, step, open })
    }

    fn show(&self, name: &str, out: &mut Found) {
        let reach = int(self.writer.rule.at("rows")).unwrap_or_default();
        let rows = (-reach..=reach)
            .filter_map(|step| self.row(step))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            return;
        }
        out.slots
            .put(name, F::List(rows.iter().map(|r| text(&r.value)).collect()));
        if self.writer.rule.has("format") && !flag(self.writer.rule, "fixed") {
            out.slot(
                &format!("{name}-widest"),
                self.writer.widest(self.kind == "month"),
            )
        }
        let at = rows
            .iter()
            .position(|r| r.step == 0)
            .map_or(-1, |i| i as i64);
        out.numbers.put(&format!("{name}-row"), num(at));
        let mut start = 0;
        let mut run = 0;
        for group in rows.chunk_by(|a, b| a.open == b.open) {
            if !group[0].open {
                let key = indexed(&format!("{name}-closed"), run);
                out.numbers.put(&key, num(start));
                out.numbers
                    .put(&format!("{key}-end"), num(start + group.len() as i64 - 1));
                run += 1
            }
            start += group.len() as i64
        }
    }
}

pub fn fill(out: &mut Found, columns: &F, v: &F, locale: &Locale) {
    let Some(date) = at(v, "selected") else {
        return;
    };
    for (name, rule) in columns.pairs() {
        let writer = Writer {
            rule,
            locale,
            forms: v.at("words").at("wheels"),
            alone: !columns.has("day"),
        };
        let column = Column {
            writer,
            kind: rule.string("of").unwrap_or(name),
            values: v,
            date,
            first: at(v, "first"),
            last: at(v, "last"),
        };
        column.show(name, out)
    }
}

pub fn years(out: &mut Found, rule: &F, v: &F, locale: &Locale) {
    let (Some(first), Some(last)) = (at(v, "first"), at(v, "last")) else {
        return;
    };
    if last < first {
        return;
    }
    let (from, to) = (first.fields().year, last.fields().year);
    let count = to - from + 1;
    let least = int(rule.at("least")).unwrap_or_default();
    let columns = int(rule.at("columns")).unwrap_or(1).max(1);
    let above = int(rule.at("above")).unwrap_or_default();
    let selected = at(v, "selected").map(|d| d.fields().year);
    let today = at(v, "today").map(|d| d.fields().year);
    let chosen = selected.or(today).unwrap_or(from);
    let row = if count < least {
        0
    } else {
        ((chosen - from).div_euclid(columns) - above).max(0)
    };
    let start = from - (least - count).max(0) / 2 + row * columns;
    let end = start + least.max(count) - row * columns;
    for (k, y) in [
        ("index", selected),
        ("today", today),
        ("first-enabled", (start != from).then_some(from)),
        ("last-enabled", (to < end - 1).then_some(to)),
    ] {
        if let Some(n) = y.filter(|n| (start..end).contains(n)) {
            out.numbers.put(k, num(n - start))
        }
    }
    let writer = Writer {
        rule,
        forms: v.at("words").at("dates"),
        locale,
        alone: false,
    };
    out.slots.put(
        "years",
        F::List(
            (start..end)
                .map(|y| F::Text(writer.around("year", y)))
                .collect(),
        ),
    )
}

pub fn numbers(out: &mut Found, rule: &F, v: &F) {
    let count = int(v.at("count")).unwrap_or_default();
    let chosen = int(v.at("chosen")).unwrap_or_default();
    if !(0..count).contains(&chosen) {
        return;
    }
    let side = int(rule.at("side")).unwrap_or_default();
    let digits = int(rule.at("digits")).unwrap_or(1) as usize;
    let rows = (-side..=side)
        .map(|offset| F::Text(format!("{:0digits$}", (chosen + offset).rem_euclid(count))))
        .collect();
    out.slots.put("content", F::List(rows));
    out.numbers.put("index", num(side))
}
