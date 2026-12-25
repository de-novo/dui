//! A formatting pass can request missing ICU data in one batch. The
//! caller supplies those records and repeats the same pure calculation.
//! Only Rust decides which formats, messages and numbers are used.
use super::{Date, F, has, merge, num, text};
use std::{cell::RefCell, collections::BTreeSet, sync::LazyLock};

static CLDR: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../rules/input/calendar-cldr.v1.json"
    ))
});

pub struct Locale<'a> {
    pub tag: &'a str,
    answers: &'a F,
    pending: RefCell<BTreeSet<String>>,
    pub language: RefCell<Option<F>>,
}

impl<'a> Locale<'a> {
    pub fn new(tag: &'a str, answers: &'a F) -> Self {
        Self {
            tag,
            answers,
            pending: RefCell::new(BTreeSet::new()),
            language: RefCell::new(None),
        }
    }

    pub fn ask(&self, kind: &str, tag: &str, value: &F, options: &F) -> &F {
        let Ok(key) = serde_json::to_string(&(kind, tag, value, options)) else {
            return &F::Null;
        };
        if let Some(value) = self.answers.field(&key) {
            return value;
        }
        self.pending.borrow_mut().insert(key);
        &F::Null
    }

    pub(crate) fn requests(self) -> Vec<String> {
        self.pending.into_inner().into_iter().collect()
    }

    pub fn finish(self, result: Option<F>) -> F {
        let pending = self.pending.into_inner();
        if !pending.is_empty() {
            return F::object([(
                "requests",
                F::List(pending.into_iter().map(F::Text).collect()),
            )]);
        }
        let mut out = F::object([]);
        out.assign("result", result.as_ref());
        out.assign("language", self.language.into_inner().as_ref());
        out
    }

    pub fn info(&self, tag: &str) -> &F {
        self.ask("locale", tag, &F::Null, &F::Null)
    }

    pub fn minimum(&self, tag: &str) -> i64 {
        let region = self.info(tag).string("region").unwrap_or_default();
        if CLDR
            .as_ref()
            .is_ok_and(|r| has(r.at("fourDayWeeks"), region))
        {
            4
        } else {
            1
        }
    }

    pub fn first(&self, tag: &str) -> Option<i64> {
        super::int(self.info(tag).at("firstDay")).map(|i| i % 7)
    }

    pub fn period(&self, parts: &[F]) -> Vec<F> {
        let lang = self.info(self.tag).string("language").unwrap_or_default();
        if !CLDR.as_ref().is_ok_and(|r| has(r.at("narrowPeriod"), lang)) {
            return parts.to_vec();
        }
        let space = |p: &F| {
            p.string("type") == Some("literal")
                && p.string("value").is_some_and(|s| s.trim().is_empty())
        };
        let period = |p: &F| p.string("type") == Some("dayPeriod");
        parts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let before = i > 0 && period(&parts[i - 1]) && (i < 2 || !space(&parts[i - 2]));
                if space(p) && (before || parts.get(i + 1).is_some_and(period)) {
                    merge(p, &F::object([("value", text("\u{202f}"))]))
                } else {
                    p.clone()
                }
            })
            .collect()
    }

    pub fn date(&self, date: Date, format: &F) -> &F {
        let options = merge(format, &F::object([("timeZone", text("UTC"))]));
        self.ask("date", self.tag, &date.value(), &options)
    }

    pub fn range(&self, start: Date, end: Date, format: &F) -> &F {
        let options = merge(format, &F::object([("timeZone", text("UTC"))]));
        self.ask(
            "range",
            self.tag,
            &F::List(vec![start.value(), end.value()]),
            &options,
        )
    }

    pub fn upper(&self, s: &str) -> String {
        self.ask("upper", self.tag, &text(s), &F::Null)
            .text()
            .unwrap_or_default()
            .into()
    }

    pub fn capital(&self, s: &str) -> String {
        let mut chars = s.chars();
        let Some(c) = chars.next() else {
            return String::new();
        };
        self.upper(&c.to_string()) + chars.as_str()
    }

    pub fn number(&self, n: i64, digits: usize) -> String {
        self.ask("number", self.tag, &num(n), &num(digits as i64))
            .text()
            .unwrap_or_default()
            .into()
    }

    pub fn label(&self, values: &F, group: &str, key: &str, count: Option<i64>) -> Option<F> {
        let data = values.at("words").at("labels");
        let state = data.at("state");
        let label = data.at(group).string(key)?;
        let mut input = F::object([("state", state.clone()), ("label", text(label))]);
        if let Some(n) = count {
            let tag = state.string("locale").unwrap_or("en").replace('_', "-");
            input.put("action", text("count"));
            input.put("form", self.ask("plural", &tag, &num(n), &F::Null).clone())
        } else {
            input.put("action", text("say"))
        }
        let output = crate::content::localize(&input.to_json())?;
        if let Some(language) = output.get("language").filter(|v| !v.is_null()) {
            let mut saved = self.language.borrow_mut();
            if saved.as_ref().and_then(|s| s.string("source")) != Some("default") {
                *saved = serde_json::from_value(language.clone()).ok()
            }
        }
        let result = if count.is_some() {
            &output["result"]
        } else {
            &output["result"]["word"]
        };
        result.as_str().map(text)
    }
}

pub fn joined(parts: &[F], sep: &str) -> String {
    parts
        .iter()
        .filter(|p| p.string("type") != Some("literal"))
        .filter_map(|p| p.string("value"))
        .collect::<Vec<_>>()
        .join(sep)
}
