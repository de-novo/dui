//! Use the installed date dictionary and ICU plural categories. Delayed
//! timer words and error labels still update the invoking screen.
use super::*;
const FORMS: [&str; 6] = ["Zero", "One", "Two", "Few", "Many", "Other"];
fn dictionary(locale: Js) -> Outcome {
    for name in names(locale)? {
        let dates = get(languages()?, name).field("dates");
        if truth(dates) {
            return Ok(dates);
        }
    }
    Ok(NONE)
}
fn has(locale: Js, label: Js) -> Result<bool, Js> {
    let languages = languages()?;
    Ok(names(locale)?
        .into_iter()
        .any(|name| lookup(languages, name, label) != NONE))
}
pub(super) fn count(state: Js, label: Js, plural: Js, n: Js) -> Outcome {
    let explicit = member(state.field("words"), label);
    if is_string(explicit) {
        return Ok(explicit);
    }
    let category = super::plural(plural, n)?;
    let form = FORMS
        .into_iter()
        .find(|s| s.eq_ignore_ascii_case(&string_value(category)))
        .unwrap_or("Other");
    let candidate = add(label, text(form));
    let key = if has(state.field("locale"), candidate)? {
        candidate
    } else {
        add(label, text("Other"))
    };
    say(state, key, NONE)
}
fn timer(state: Js, columns: Js) -> Outcome {
    let locale = state.field("locale");
    let out = fresh();
    let widest = fresh();
    for key in columns.fields() {
        let label = get(columns, key);
        let plural = plurals(tag(fallback(locale, || text("en"))))?;
        define(out, key, bound(Speech::Count, &[state, label, plural]))
    }
    for key in columns.fields() {
        let label = get(columns, key);
        let mut values = member(state.field("words"), add(label, text("s")));
        if absent(values) {
            values = array();
            for form in FORMS {
                let k = add(label, text(form));
                if has(locale, k)? {
                    append(values, word(locale, k)?)
                }
            }
        }
        let distinct = array();
        for value in each(values)? {
            if !includes(distinct, value) {
                append(distinct, value)
            }
        }
        define(widest, key, joined(distinct, text("\n"))?)
    }
    set(out, text("widest"), widest);
    Ok(out)
}
/// The items of a list, or the letters of a text.
fn each(values: Js) -> Result<Vec<Js>, Js> {
    if is_string(values) {
        let words = string_value(values);
        return Ok(words.chars().map(|c| text(&c.to_string())).collect());
    }
    if !is_array(values) {
        return Err(failure("TypeError", "values is not iterable"));
    }
    Ok(entries(values).collect())
}
fn region_zero(locale: Js, zeros: Js) -> Outcome {
    if locale == NONE {
        return Ok(NONE);
    }
    let found = locale_names(locale)?;
    Ok(fallback(member(zeros, text(&found.regional)), || {
        member(zeros, text(&found.language))
    }))
}
pub(super) fn read(state: Js, keys: Js) -> Outcome {
    let rules = state.field("rules");
    let rule = member(rules.field("dates"), joined(keys, text("/"))?);
    if !truth(rule) {
        return Ok(fresh());
    }
    let named = state.field("locale");
    let translated = state.field("isTranslated");
    let mut locale = named;
    let mut dates = if truth(locale) {
        dictionary(locale)?
    } else {
        NONE
    };
    if dates == NONE {
        if truth(locale) {
            locale = text("en")
        }
        dates = languages()?.field("en").field("dates")
    }
    let words = object([("isTranslated", translated)]);
    let result = object([("words", words)]);
    if truth(locale) {
        let digits = match string_value(dates.field("zero")).as_str() {
            "٠" => "arab",
            "۰" => "arabext",
            "০" => "beng",
            "०" => "deva",
            "၀" => "mymr",
            _ => "latn",
        };
        set(
            result,
            text("locale"),
            field_name(tag(locale), "-u-ca-gregory-nu-", text(digits)),
        )
    }
    let given = state.field("words");
    let start = member(given, text("material.firstDayOfWeekIndex"));
    if rule.yes("weeks") && (truth(locale) || start != NONE) {
        let first = if absent(start) {
            week_start(tag(locale))?
        } else {
            start
        };
        set(result, text("weekStart"), add(first, numeric(1.)))
    }
    let letters = fallback(member(given, text("material.narrowWeekdays")), || {
        if truth(locale) {
            dates.field("weekdays")
        } else {
            NONE
        }
    });
    if rule.yes("weeks") && truth(letters) {
        set(words, text("weekdays"), letters)
    }
    let clock = rule.field("clock");
    if truth(clock) && known(state, clock) {
        let format = prepared(Text::ClockFormat, say(state, clock, NONE)?)?;
        set(result, text("is24Hour"), format.field("is24Hour"));
        set(words, text("clock"), format.field("clock"))
    }
    if truth(translated) {
        if rule.yes("wheels") {
            set(words, text("wheels"), dates)
        }
        if rule.yes("weeks") {
            set(words, text("dates"), dates)
        }
        let zero = region_zero(named, rules.field("digits").field("zero"))?;
        if truth(zero) && (rule.yes("weeks") || truth(clock)) {
            set(words, text("zero"), zero)
        }
    }
    let labels = |items: Js| mapped(items, |_, label| say(state, label, NONE));
    if rule.yes("periods") {
        set(words, text("periods"), labels(rule.field("periods"))?)
    }
    for key in ["unset", "errors"] {
        let fields = rule.field(key);
        if !truth(fields) {
            continue;
        }
        let out = fresh();
        for name in fields.fields() {
            let value = get(fields, name);
            define(
                out,
                name,
                if key == "errors" {
                    bound(Speech::Error, &[state, value])
                } else {
                    labels(value)?
                },
            )
        }
        set(words, text(key), out)
    }
    if rule.yes("today") {
        set(words, text("today"), say(state, rule.field("today"), NONE)?)
    }
    if rule.yes("timer") {
        set(words, text("timer"), timer(state, rule.field("timer"))?)
    }
    Ok(result)
}
