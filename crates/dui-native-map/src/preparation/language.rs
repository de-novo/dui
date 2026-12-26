//! Resolve the language named by a widget against its declared supported
//! locales. Actual words, plural forms and regional week data stay on the host.
use super::*;

#[derive(Default)]
struct Locale {
    language: String,
    script: Option<String>,
    region: Option<String>,
}

fn alpha(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}

impl Locale {
    fn read(v: &F) -> Option<Self> {
        if node(v) && v.at("arguments").is_object() {
            let args = v.at("arguments");
            return Some(Self {
                language: args.string("languageCode")?.to_owned(),
                script: args.string("scriptCode").map(str::to_owned),
                region: args.string("countryCode").map(str::to_owned),
            });
        }
        let mut parts = v.text()?.split(['-', '_']).peekable();
        let lang = parts.next()?;
        if !(2..=3).contains(&lang.len()) || !alpha(lang) {
            return None;
        }
        let script = parts
            .next_if(|s| s.len() == 4 && alpha(s))
            .map(str::to_owned);
        let region = parts
            .next_if(|s| {
                (s.len() == 2 && alpha(s))
                    || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
            })
            .map(str::to_ascii_uppercase);
        parts.next().is_none().then(|| Self {
            language: lang.to_ascii_lowercase(),
            script,
            region,
        })
    }
    fn name(&self, with_script: bool, with_region: bool) -> String {
        let mut name = self.language.clone();
        for (include, value) in [(with_script, &self.script), (with_region, &self.region)] {
            if include
                && let Some(value) = value
                && !value.is_empty()
            {
                name.push('_');
                name.push_str(value);
            }
        }
        name
    }
    fn distance(&self, other: &Self) -> u8 {
        if self.language != other.language {
            4
        } else if self.script == other.script && self.region == other.region {
            0
        } else if self.script.is_some() && self.script == other.script {
            1
        } else if self.region.is_some() && self.region == other.region {
            2
        } else {
            3
        }
    }
}

pub(super) fn resolve(v: &F) -> Option<F> {
    let supported = v
        .at("supported")
        .items()
        .iter()
        .map(Locale::read)
        .collect::<Option<Vec<_>>>();
    let mut out = F::object([("valid", F::Bool(supported.is_some()))]);
    if let Some(wanted) = Locale::read(v.at("wanted"))
        && let Some(choices) = supported
    {
        let found = if v.has("supported") {
            choices.iter().min_by_key(|item| wanted.distance(item))?
        } else {
            &wanted
        };
        out.put("locale", F::Text(found.name(true, true)));
    }
    Some(out)
}

pub(super) fn names(v: &F) -> Option<F> {
    let parts = Locale::read(v).unwrap_or_else(|| Locale {
        language: "en".to_owned(),
        ..Locale::default()
    });
    let mut names = Vec::new();
    for (script, region) in [(true, true), (false, true), (true, false), (false, false)] {
        let key = parts.name(script, region);
        let name = text(match key.as_str() {
            "zh_Hant" | "zh_Hant_TW" => "zh_TW",
            "zh_Hant_HK" => "zh_HK",
            _ => &key,
        });
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Some(F::object([
        ("names", F::List(names)),
        ("regional", F::Text(parts.name(false, true))),
        ("language", F::Text(parts.language)),
    ]))
}

pub(super) fn clock(given: &str) -> Option<F> {
    let format = match last(given) {
        "HH_colon_mm" => "HH:mm",
        "HH_dot_mm" => "HH.mm",
        "H_colon_mm" => "H:mm",
        "h_colon_mm_space_a" => "h:mm a",
        "a_space_h_colon_mm" => "a h:mm",
        "frenchCanadian" => "HH 'h' mm",
        _ => given,
    };
    let mark = format
        .match_indices(['.', 'h'])
        .find(|(at, _)| {
            format[at + 1..]
                .trim_start_matches([' ', '\''])
                .starts_with("mm")
        })
        .map_or(":", |(_, s)| s);
    let clock = F::object([
        ("separator", text(mark)),
        ("isPeriodFirst", F::Bool(format.starts_with('a'))),
    ]);
    Some(F::object([
        ("is24Hour", F::Bool(format.starts_with('H'))),
        ("clock", clock),
    ]))
}

pub(super) fn word(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let args = v.at("args");
    if v.at("current") != &F::Null
        || rule
            .at("unless")
            .items()
            .iter()
            .any(|item| item.text().is_some_and(|key| args.at(key) != &F::Null))
    {
        return None;
    }
    let sort = rule.string("by").and_then(|key| args.string(key)).map(last);
    let label = rule
        .string("word")
        .or_else(|| rule.at("of").string(sort?))?;
    if label.is_empty()
        || !rule
            .at("with")
            .items()
            .iter()
            .all(|item| item.text().is_some_and(|key| args.string(key).is_some()))
    {
        return None;
    }
    let label = if label.contains('.') {
        text(label)
    } else {
        F::Text(format!(
            "{}.{label}",
            v.string("library").unwrap_or("undefined")
        ))
    };
    let upper = rule
        .at("upper")
        .items()
        .iter()
        .any(|item| item.text() == sort);
    Some(F::object([("label", label), ("upper", F::Bool(upper))]))
}

pub(super) fn slots(v: &F) -> Option<F> {
    let mut result = F::object([]);
    merge(&mut result, v.at("usual"));
    merge(&mut result, v.at("variant"));
    let filled = v.field("filled")?.items();
    let F::Record(entries) = &mut result else {
        return None;
    };
    entries.retain(|(name, value)| {
        *value != F::Null && !filled.iter().any(|s| s.text() == Some(name.as_str()))
    });
    Some(result)
}
