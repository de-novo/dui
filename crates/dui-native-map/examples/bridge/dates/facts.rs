//! What a control for a date or a time shows for its value: the texts of its
//! slots and the numbers of its days. The table calendar-formats.v1.json has
//! the format of each platform.
use super::*;
thread_local! {
    // Repeated controls share immutable format instructions. Only the wire
    // text is kept. Live dates, words and callbacks stay outside it.
    static PLANS: RefCell<HashMap<String, String>> = RefCell::default();
}
fn start(request: Js) -> Outcome {
    let key = string_value(wire(request)?);
    if let Some(known) = PLANS.with(|plans| plans.borrow().get(&key).cloned()) {
        return parsed(&known);
    }
    let Some(found) = planned(&key, |fact| Calendar::Start.read(fact))? else {
        return Ok(NONE);
    };
    let found = answer(&found)?;
    let plan = parsed(&found);
    if key.len() <= 1024 {
        PLANS.with(|plans| {
            let mut plans = plans.borrow_mut();
            if plans.len() >= 256 {
                plans.clear()
            }
            plans.insert(key, found);
        })
    }
    plan
}

/// The values with an end and a first weekday that follow from the others.
fn completed(given: Js, source: Js, locale: Js) -> Outcome {
    let mut end = given.field("end");
    if absent(end) {
        let interval = given.field("interval");
        end = NONE;
        if !absent(interval) {
            let time = plan(
                Calendar::End,
                object([
                    ("choice", given.field("choice")),
                    ("selected", instant(given.field("selected"))?),
                    ("interval", interval),
                ]),
            )?;
            if time != NONE {
                end = date_at(time)?
            }
        }
    }
    let regional = given.field("weekLocale");
    let locales = object([("locale", locale), ("weekLocale", regional)]);
    let week_locale = own_field(locales, source);
    let mut week_start = given.field("weekStart");
    if absent(week_start) {
        week_start = if week_locale == NONE {
            NONE
        } else {
            grids::week_start(week_locale)?
        }
    }
    let values = spread(given, object([("end", end), ("weekStart", week_start)]));
    let week = given.field("week");
    if truth(week) {
        let locale = fallback(regional, || locale);
        assign(values, grids::week(week, locale, week_start)?)
    }
    Ok(values)
}

/// A calendar without a chosen date opens at today, or at the end of its
/// range nearest to it.
fn shown_date(values: Js) -> Outcome {
    let times = fresh();
    for key in ["shown", "selected", "today", "first", "last"] {
        set(times, text(key), instant(values.field(key))?)
    }
    Ok(own_field(values, plan(Calendar::Shown, times)?))
}

struct Screen {
    rule: Js,
    values: Js,
    shown: Js,
    locale: Js,
    found: Js,
}
impl Screen {
    fn slots(&self) -> Js {
        self.found.field("slots")
    }
    fn numbers(&self) -> Js {
        self.found.field("numbers")
    }

    /// The grid of days, and the month after it where the calendar goes on.
    fn fill(&self, grid: Js) -> Result<(), Js> {
        let (rule, values, shown, locale) = (self.rule, self.values, self.shown, self.locale);
        let (slots, numbers) = (self.slots(), self.numbers());
        if grid.yes("days") {
            let options = object([
                ("shown", shown),
                ("hasRows", rule.field("rows")),
                ("isFilled", rule.field("weeks")),
            ]);
            assign(numbers, grids::days(spread(values, options))?)
        }
        let mut months = vec![(shown, "")];
        if grid.yes("next") {
            let next = grids::following(write(values, "shown", shown))?;
            let month = next.field("shown");
            months.push((month, "next-"));
            assign(numbers, next.field("numbers"));
            let label = texts::date(
                rule.field("texts").field("month"),
                write(values, "shown", month),
                locale,
            )?;
            set(slots, text("next-month"), list(&[label]))
        }
        if grid.yes("closed") {
            // Unknown when the application's code did not run for all days.
            let sets = fresh();
            for (month, prefix) in months {
                let mut closed = grids::closed(values.field("allowed"), month)?;
                if absent(closed) {
                    closed = nothing()?
                }
                define(sets, text(prefix), closed)
            }
            let closed = plan(Calendar::ClosedMonths, sets)?;
            if truth(closed) {
                assign(numbers, closed)
            } else {
                set(self.found, text("open"), list(&[text("allowed")]))
            }
        }
        if grid.yes("names") {
            let start = values.field("weekStart");
            let given = values.field("words").field("weekdays");
            let names = if truth(given) {
                plan(
                    Calendar::WeekNames,
                    object([("names", given), ("start", start)]),
                )?
            } else {
                let start = fallback(start, || numeric(0.));
                grids::weekday_names(start, locale, rule.field("weekdays"))?
            };
            set(slots, text("weekdays"), names)
        }
        if grid.yes("around") {
            let rows = object([
                ("weeks", rule.field("weeks")),
                ("leads", rule.field("leads")),
            ]);
            assign(slots, grids::around(shown, numbers, rows)?)
        }
        // A calendar of whole weeks shows all days of its rows.
        if grid.yes("whole") {
            let rows = object([("weeks", numbers.field("rows"))]);
            assign(slots, grids::around(shown, numbers, rows)?)
        }
        if grid.yes("decorate") {
            set(numbers, text("decorated"), numeric(1.));
            let decorations = values.field("decorations");
            assign(slots, grids::decorations(shown, decorations)?)
        }
        Ok(())
    }

    fn part(&self, name: &str, marks: Js, time: Js) -> Outcome {
        let (rule, values, locale) = (self.rule, self.values, self.locale);
        let columns = || {
            let columns = values.field("columns");
            if columns == NONE {
                text("hms")
            } else {
                columns
            }
        };
        match name {
            "years" => {
                let forms = values.field("words").field("dates");
                let digits = wheels::year_digits(forms, locale)?;
                let write = |year| match &digits {
                    Some(digits) => digits.write(year),
                    None => Ok(js_string(year)),
                };
                Ok(fallback(
                    grids::years(rule.field("years"), values, &write)?,
                    fresh,
                ))
            }
            "clock" => {
                if marks.yes("separator") {
                    set(self.slots(), text("separator"), marks.field("separator"))
                }
                assign(self.numbers(), without(marks, &["separator"]));
                let usual = object([
                    ("is24Hour", values.field("is24Hour")),
                    ("minute", numeric(0.)),
                ]);
                texts::clock(rule.field("clock"), spread(usual, time))
            }
            "dateWheels" => wheels::dated(rule.field("wheels"), values, locale),
            "wheels" => {
                let hour = values.field("hour");
                let mut selected = values.field("selected");
                if absent(selected) {
                    selected = if hour == NONE {
                        NONE
                    } else {
                        instants::of_fields(object([
                            ("year", numeric(1970.)),
                            ("hour", hour),
                            ("minute", values.field("minute")),
                        ]))?
                    }
                }
                let values = write(values, "selected", selected);
                wheels::wheels(rule.field("wheels"), values, locale)
            }
            "order" => {
                assign(self.numbers(), wheels::places(rule.field("order"), locale)?);
                Ok(fresh())
            }
            "numbers" => wheels::numbers(rule.field("numbers"), values),
            "timerWheels" => wheels::timer(rule, values, columns(), locale),
            "timer" => texts::timer(rule.field("timer"), values.field("seconds"), columns()),
            _ => Err(failure("TypeError", "readers[name] is not a function")),
        }
    }

    /// Run only the formatters that the rule selects, in their declared order.
    /// A part that is not available fails before any part is merged.
    fn append(&self, display: Js, time: Js) -> Result<(), Js> {
        let marks = display.field("marks");
        let parts = mapped(display.field("parts"), |_, name| {
            self.part(&string_value(name), marks, time)
        })?;
        for part in entries(parts) {
            let part = whole(part, "slots", ".for")?;
            assign(self.slots(), part.field("slots"));
            assign(self.numbers(), part.field("numbers"));
            if part.yes("variant") {
                set(self.found, text("variant"), part.field("variant"))
            }
        }
        Ok(())
    }
}

/// What `kind` of `look` shows for `values`: the dates `selected`, `end`,
/// `shown`, `today`, `first` and `last`, the time `hour` and `minute`, the
/// timer's `seconds`, the `mode`. A mode can be another kind of control.
/// `open` names the values that do not say enough. Nothing when the control
/// has no such format or a needed value is missing.
pub(super) fn calendar(control: Js, given: Js) -> Outcome {
    let locale = control.field("locale");
    let locale = if locale == NONE { text(LOCALE) } else { locale };
    let variant = control.field("variant");
    let request = object([
        (
            "group",
            field_name(control.field("platform"), "/", control.field("look")),
        ),
        ("kind", control.field("kind")),
        ("variant", variant),
        ("mode", need(given, "mode")?),
        (
            "translated",
            boolean(given.field("words").yes("isTranslated")),
        ),
        ("regional", boolean(given.yes("weekLocale"))),
    ]);
    let format = start(request)?;
    let rule = format.field("rule");
    let values = completed(given, format.field("weekSource"), locale)?;
    if !truth(rule) {
        return Ok(NONE);
    }
    // Texts that a hand entered. Those that pass the check close the dialog,
    // and nothing is left.
    let mut entered = NONE;
    if rule.yes("entered") && values.yes("entered") {
        let input = format.field("inputFormat");
        let writer = if truth(input) {
            writers::utc_writer(locale, input)?
        } else {
            input
        };
        entered = entries::facts(rule.field("entered"), values, writer)?;
        if !truth(entered) {
            return Ok(NONE);
        }
        assign(values, entered.field("values"))
    }
    let selected = values.field("selected");
    let shown = shown_date(values)?;
    let slots = fresh();
    let lengths = fresh();
    let dated = write(values, "shown", shown);
    let rules = rule.field("texts");
    if !absent(rules) {
        for slot in rules.fields() {
            let entry = get(rules, slot);
            let written = if entry.yes("fields") {
                texts::fields(entry, values, locale)?
            } else {
                texts::date(entry, dated, locale)?
            };
            if written == NONE {
                continue;
            }
            set(slots, slot, flat_one(list(&[written])));
            set(lengths, slot, written.field("length"))
        }
    }
    let time = if values.field("hour") == NONE && truth(selected) {
        object([
            ("hour", utc_part(selected, "Hours")?),
            ("minute", utc_part(selected, "Minutes")?),
        ])
    } else {
        values
    };
    let clock = values.field("words").field("clock");
    let display = plan(
        Calendar::Display,
        object([
            ("rule", rule),
            ("variant", variant),
            ("lengths", lengths),
            ("entered", boolean(truth(entered))),
            ("range", boolean(truth(selected) && values.yes("end"))),
            ("shown", boolean(truth(shown))),
            ("allowed", boolean(values.yes("allowed"))),
            ("weekStart", boolean(values.field("weekStart") != NONE)),
            ("week", boolean(values.is("choice", "week"))),
            ("decorations", boolean(values.yes("decorations"))),
            ("localized", boolean(!equal(locale, text(LOCALE)))),
            ("hour", boolean(time.field("hour") != NONE)),
            ("seconds", boolean(values.field("seconds") != NONE)),
            ("empty", boolean(values.yes("isEmpty"))),
            ("separator", clock.field("separator")),
            ("periodFirst", boolean(clock.yes("isPeriodFirst"))),
        ]),
    )?;
    let found = need(display, "header")?;
    set(found, text("slots"), slots);
    let screen = Screen {
        rule,
        values,
        shown,
        locale,
        found,
    };
    screen.fill(display.field("grid"))?;
    screen.append(display, time)?;
    assign(slots, texts::own_digits(rule, values, found)?);
    let mut slots = slots;
    if display.yes("empty") {
        slots = without(slots, &["hour", "minute"]);
        set(found, text("slots"), slots)
    }
    if truth(entered) {
        assign(slots, entered.field("slots"));
        if display.yes("states") {
            set(found, text("states"), display.field("states"))
        } else {
            assign(found.field("numbers"), entered.field("numbers"))
        }
    }
    Ok(found)
}
