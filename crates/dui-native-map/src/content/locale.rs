//! Locale resolution for the app-provided delegates and supported locales.
//! https://api.flutter.dev/flutter/widgets/basicLocaleListResolution.html
use serde_json::{Value as V, json};

#[derive(Default)]
pub(super) struct Locale {
    pub language: String,
    pub script: Option<String>,
    pub region: Option<String>,
}

fn letters(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}

impl Locale {
    pub fn parse(value: &V) -> Option<Self> {
        if value["type"].is_string() && value["arguments"].is_object() {
            let args = &value["arguments"];
            return Some(Self {
                language: args["languageCode"].as_str()?.into(),
                script: args["scriptCode"].as_str().map(String::from),
                region: args["countryCode"].as_str().map(String::from),
            });
        }
        let mut parts = value.as_str()?.split(['-', '_']).peekable();
        let lang = parts.next()?;
        if !(2..=3).contains(&lang.len()) || !letters(lang) {
            return None;
        }
        let script = parts
            .next_if(|s| s.len() == 4 && letters(s))
            .map(String::from);
        let region = parts
            .next_if(|s| match s.len() {
                2 => letters(s),
                3 => s.bytes().all(|b| b.is_ascii_digit()),
                _ => false,
            })
            .map(str::to_ascii_uppercase);
        parts.next().is_none().then(|| Self {
            language: lang.to_ascii_lowercase(),
            script,
            region,
        })
    }

    pub fn name(&self, script: bool, region: bool) -> String {
        let mut name = self.language.clone();
        for part in [
            self.script.as_ref().filter(|_| script),
            self.region.as_ref().filter(|_| region),
        ]
        .into_iter()
        .flatten()
        {
            name.push('_');
            name.push_str(part);
        }
        name
    }

    fn rank(&self, other: &Self) -> u8 {
        if self.language != other.language {
            return 4;
        }
        if self.script == other.script && self.region == other.region {
            return 0;
        }
        if self.script.is_some() && self.script == other.script {
            return 1;
        }
        if self.region.is_some() && self.region == other.region {
            return 2;
        }
        3
    }
}

fn list(v: &V) -> &[V] {
    if v.is_null() {
        &[]
    } else {
        v.as_array()
            .map_or_else(|| std::slice::from_ref(v), Vec::as_slice)
    }
}

/// Only consume an argument once all its delegates or languages are known.
/// The tool keeps the original child references, including application code.
pub fn language(input: &V) -> V {
    let rule = &input["rule"];
    let args = &input["args"];
    let read = |key: &str| &args[rule[key].as_str().unwrap_or_default()];
    let mut take = Vec::new();
    let mut consume = |key: &str| {
        if !read(key).is_null() {
            take.push(&rule[key]);
        }
    };
    let mut environment = json!({});
    let supported = if rule["supported"].is_string() {
        let items = if read("supported").is_null() {
            &rule["usual"]
        } else {
            read("supported")
        };
        list(items)
            .iter()
            .map(Locale::parse)
            .collect::<Option<Vec<_>>>()
    } else {
        Some(vec![])
    };
    if let Some(options) = supported {
        if let Some(wanted) = Locale::parse(read("locale")) {
            let best = options
                .iter()
                .min_by_key(|one| wanted.rank(one))
                .unwrap_or(&wanted);
            environment["locale"] = json!(best.name(true, true));
            consume("locale");
        }
        consume("supported");
    }
    let delegates = list(read("delegates"));
    let mut known = true;
    for one in delegates {
        if let Some(name) = one.as_str() {
            if name.contains("Global") {
                environment["isGlobal"] = json!(true)
            }
            continue;
        }
        let Some(kind) = one["type"]
            .as_str()
            .filter(|t| t.ends_with("Localizations"))
        else {
            known = false;
            continue;
        };
        let lower = kind.to_lowercase();
        let Some(lib) = input["libraries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(V::as_str)
            .find(|s| lower.contains(s))
        else {
            known = false;
            continue;
        };
        if environment["words"].is_null() {
            environment["words"] = input["words"]
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into();
        }
        if let Some(fields) = one["arguments"].as_object() {
            for (key, value) in fields {
                environment["words"][format!("{lib}.{key}")] = value.clone();
            }
        }
    }
    if known && !delegates.is_empty() {
        consume("delegates")
    }
    if take.is_empty() && environment == json!({}) {
        V::Null
    } else {
        json!({"take":take,"environment":environment})
    }
}
