//! Date and timer labels supplied to the calendar readers. Error text and
//! counted labels are deferred so unused labels cannot set the language.
use super::words::{META, Speaker, entries, list, text};
use serde_json::{Value as V, json};

fn clock(value: &str) -> Option<(bool, V)> {
    let name = value.rsplit('.').next()?;
    let format = META.as_ref().ok()?["clocks"][name]
        .as_str()
        .unwrap_or(value);
    let separator = format.match_indices(['.', 'h']).find_map(|(i, s)| {
        format[i + 1..]
            .trim_start_matches([' ', '\''])
            .starts_with("mm")
            .then_some(s)
    });
    let display =
        json!({"separator":separator.unwrap_or(":"),"isPeriodFirst":format.starts_with('a')});
    Some((format.starts_with('H'), display))
}

impl Speaker<'_> {
    fn forms(&self, label: &str) -> Option<String> {
        let own = &self.words[format!("{label}s")];
        let mut names = Vec::new();
        let mut push = |s: String| {
            if !names.contains(&s) {
                names.push(s)
            }
        };
        if own.is_array() {
            for form in list(own) {
                push(text(form).into())
            }
        } else {
            for kind in list(&META.as_ref().ok()?["forms"]) {
                let key = format!("{label}{}", text(kind));
                if self.has(&key)
                    && let Some(name) = self.lookup(&key)
                {
                    push(name.into())
                }
            }
        }
        Some(names.join("\n"))
    }

    pub fn counted(&mut self, label: &str, form: &str) -> Option<String> {
        if let Some(own) = self.words[label].as_str() {
            return Some(own.into());
        }
        let forms = &META.as_ref().ok()?["forms"];
        let suffix = list(forms).find(|s| text(s).eq_ignore_ascii_case(form))?;
        let key = format!("{label}{}", text(suffix));
        if self.has(&key) {
            Some(self.say(&key))
        } else {
            Some(self.say(&format!("{label}Other")))
        }
    }

    fn calendar(&self, input: &V, out: &mut V) -> Option<()> {
        let rule = &input["rule"];
        let dates = self.names.iter().find_map(|v| v.get("dates"));
        let locale = self
            .locale
            .map(|name| if dates.is_none() { "en" } else { name });
        let data = dates.unwrap_or(&self.english["dates"]);
        if let Some(name) = locale {
            let system = META.as_ref().ok()?["digits"][text(&data["zero"])]
                .as_str()
                .unwrap_or("latn");
            out["locale"] = json!(format!(
                "{}-u-ca-gregory-nu-{system}",
                name.replace('_', "-")
            ));
        }
        let weeks = rule["weeks"] == true;
        if weeks {
            let start = self.words["material.firstDayOfWeekIndex"].as_u64();
            if let Some(n) = start {
                out["weekStart"] = json!(n + 1)
            } else if locale.is_some() {
                let day = if dates.is_some() {
                    &input["firstDay"]
                } else {
                    &input["englishFirstDay"]
                };
                out["weekStart"] = json!(day.as_u64()? % 7 + 1);
            }
            if let Some(letters) = self
                .words
                .get("material.narrowWeekdays")
                .or_else(|| locale.and_then(|_| data.get("weekdays")))
            {
                out["words"]["weekdays"] = letters.clone();
            }
        }
        if self.translated {
            for key in ["wheels", "weeks"] {
                if rule[key] == true {
                    out["words"][if key == "weeks" { "dates" } else { key }] = data.clone();
                }
            }
            let zeros = &input["zeros"];
            if (weeks || rule["clock"].is_string())
                && let Some(zero) = zeros
                    .get(self.parts.name(false, true))
                    .or_else(|| zeros.get(&self.parts.language))
            {
                out["words"]["zero"] = zero.clone();
            }
        }
        Some(())
    }

    pub fn dates(&mut self, input: &V) -> Option<V> {
        let rule = &input["rule"];
        let mut out = json!({"words":{"isTranslated":self.translated}});
        self.calendar(input, &mut out)?;
        if let Some(key) = rule["clock"].as_str()
            && self.known(key)
        {
            let (is_24_hour, data) = clock(&self.say(key))?;
            out["is24Hour"] = V::Bool(is_24_hour);
            out["words"]["clock"] = data;
        }
        let words = &mut out["words"];
        if let Some(label) = rule["today"].as_str() {
            words["today"] = json!(self.say(label))
        }
        let mut labels =
            |items: &V| V::Array(list(items).map(|key| json!(self.say(text(key)))).collect());
        if let Some(items) = rule.get("periods") {
            words["periods"] = labels(items)
        }
        for (key, items) in entries(&rule["unset"]) {
            words["unset"][key] = labels(items);
        }
        for (key, label) in entries(&rule["timer"]) {
            words["timer"]["widest"][key] = json!(self.forms(text(label))?);
        }
        Some(out)
    }
}
