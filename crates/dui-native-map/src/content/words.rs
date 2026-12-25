//! Platform labels, language provenance and widget defaults. An app's
//! own label does not change the recorded language of the screen.
use super::locale::Locale;
use serde_json::{Value as V, json};
use std::sync::LazyLock;

pub(super) static META: LazyLock<serde_json::Result<V>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../rules/native-language.v1.json"))
});
static DATA: LazyLock<serde_json::Result<V>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../rules/input/flutter-words.v1.json"
    ))
});

pub(super) fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}

pub(super) fn entries(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}

pub(super) fn list(v: &V) -> impl Iterator<Item = &V> {
    v.as_array().into_iter().flatten()
}

pub(super) struct Speaker<'a> {
    pub names: Vec<&'static V>,
    pub english: &'static V,
    pub words: &'a V,
    pub locale: Option<&'a str>,
    pub translated: bool,
    pub parts: Locale,
    noted: bool,
}

fn word<'a>(language: &'a V, label: &str) -> Option<&'a str> {
    let (lib, name) = label.split_once('.')?;
    language[lib][name].as_str()
}

fn filled(template: &str, values: &V) -> String {
    let mut parts = template.split('$');
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(part.len());
        let (name, rest) = part.split_at(end);
        match &values[name] {
            V::Null => {
                result.push('$');
                result.push_str(name);
            }
            V::String(s) => result.push_str(s),
            v @ (V::Number(_) | V::Bool(_) | V::Object(_) | V::Array(_)) => {
                result.push_str(&v.to_string())
            }
        }
        result.push_str(rest);
    }
    result
}

impl<'a> Speaker<'a> {
    fn new(input: &'a V) -> Option<Self> {
        let aliases = &META.as_ref().ok()?["aliases"];
        let languages = &DATA.as_ref().ok()?["languages"];
        let locale = input["locale"].as_str();
        let parts = Locale::parse(&input["locale"]).unwrap_or_else(|| Locale {
            language: "en".into(),
            ..Locale::default()
        });
        let mut names = vec![];
        for (script, region) in [(true, true), (false, true), (true, false), (false, false)] {
            let name = parts.name(script, region);
            let key = aliases[&name].as_str().unwrap_or(&name);
            if let Some(data) = languages.get(key) {
                names.push(data)
            }
        }
        Some(Self {
            names,
            english: &languages["en"],
            words: &input["words"],
            locale,
            translated: locale.is_some() && (input["isGlobal"] == true || parts.language != "en"),
            parts,
            noted: false,
        })
    }

    pub fn known(&self, key: &str) -> bool {
        self.locale.is_some() || self.words.get(key).is_some()
    }

    pub fn has(&self, key: &str) -> bool {
        self.names.iter().any(|l| word(l, key).is_some())
    }

    pub fn lookup(&self, key: &str) -> Option<&'static str> {
        let default = word(self.english, key).filter(|w| !w.is_empty())?;
        Some(
            self.names
                .iter()
                .find_map(|l| word(l, key))
                .unwrap_or(default),
        )
    }

    pub fn say(&mut self, key: &str) -> String {
        if let Some(s) = self.words[key].as_str() {
            return s.into();
        }
        if let Some(s) = self.lookup(key) {
            self.noted = true;
            return s.into();
        }
        String::new()
    }

    fn note(&self) -> V {
        if !self.noted {
            return V::Null;
        }
        match self.locale {
            Some(language) => json!({"language":language.replace('_',"-"),"source":"state"}),
            None => json!({"language":"en","source":"default"}),
        }
    }

    fn chosen(&mut self, rule: &V, args: &V, lib: &str) -> Option<V> {
        let sort = text(&args[text(&rule["by"])]).rsplit('.').next()?;
        let key = rule["word"]
            .as_str()
            .or_else(|| rule["of"][sort].as_str())?;
        if list(&rule["with"]).any(|k| !args[text(k)].is_string()) {
            return None;
        }
        let name = if key.contains('.') {
            key.to_owned()
        } else {
            format!("{lib}.{key}")
        };
        let value = filled(&self.say(&name), args);
        Some(V::String(if list(&rule["upper"]).any(|v| v == sort) {
            value.to_uppercase()
        } else {
            value
        }))
    }

    fn complete(&mut self, rules: &V, node: &V, lib: &str) -> V {
        let mut args = node["arguments"]
            .as_object()
            .cloned()
            .map_or_else(|| json!({}), V::Object);
        for (key, rule) in entries(&rules[text(&node["type"])]) {
            if let Some(inner) = rule["inside"].as_str() {
                let child = &args[key];
                if let Some(kind) = child["type"].as_str()
                    && rules.get(kind).is_some()
                {
                    args[key]["arguments"] = self.complete(rules, child, inner);
                }
            } else if args[key].is_null()
                && list(&rule["unless"]).all(|k| args[text(k)].is_null())
                && let Some(value) = self.chosen(rule, &args, lib)
            {
                args[key] = value;
            }
        }
        args
    }

    fn slots(&mut self, input: &V) -> V {
        let mut patch = json!({});
        let mut labels = serde_json::Map::new();
        for group in list(&input["groups"]) {
            labels.extend(entries(group).map(|(k, v)| (k.clone(), v.clone())));
        }
        for (name, label) in labels {
            if !label.is_null() && !list(&input["filled"]).any(|s| s == &name) {
                let key = text(&label);
                let value = self.say(key);
                if self.known(key) {
                    patch[name] = json!([value]);
                }
            }
        }
        patch
    }
}

/// The Node proof tool supplies only locale data it already gets from Intl.
/// Effects are returned as data, never as a request to run application code.
pub fn localize(input: &V) -> Option<V> {
    let mut speaker = Speaker::new(&input["state"])?;
    let key = text(&input["label"]);
    let result = match text(&input["action"]) {
        "say" => {
            json!({"known":speaker.known(key),"word":filled(&speaker.say(key),&input["values"])})
        }
        "complete" => speaker.complete(&input["rules"], &input["node"], text(&input["library"])),
        "slots" => speaker.slots(input),
        "dates" => speaker.dates(input)?,
        "count" => V::String(speaker.counted(key, text(&input["form"]))?),
        _ => return None,
    };
    Some(json!({"result":result,"language":speaker.note()}))
}
