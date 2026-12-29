//! The clock, seed and locale evidence of a model and a Chrome reference.

use crate::js::{self, literal, number, safe_integer};
use serde_json::{Map, Value, json};

const DEFAULT_TIMEZONE: &str = "UTC";
pub const LEGACY: &str = "legacy unseeded reference";

pub fn named(value: &Value) -> Option<&str> {
    value.as_str().map(js::trim).filter(|text| !text.is_empty())
}

fn seed(value: &Value) -> Option<f64> {
    safe_integer(value).filter(|seed| (0. ..=f64::from(u32::MAX)).contains(seed))
}

fn version(value: &Value) -> Option<f64> {
    safe_integer(value).filter(|version| *version >= 1.)
}

/// The smallest font sizes a browser profile applies.
pub fn font_minimums(value: &Value) -> Option<Value> {
    let [hard, logical] =
        ["hardPx", "logicalPx"].map(|name| safe_integer(&value[name]).filter(|px| *px >= 0.));
    Some(json!({"hardPx": number(hard?), "logicalPx": number(logical?)}))
}

/// The inputs a reference was captured with, or the ones it lacks.
pub enum Reference {
    Seeded(Map<String, Value>),
    /// Captured before references recorded their clock and seed.
    Legacy(Vec<String>),
}

impl Reference {
    pub fn inspect(chrome: &Value) -> Self {
        let Some(recorded) = [&chrome["determinism"], &chrome["capture"]["determinism"]]
            .into_iter()
            .find(|value| value.is_object())
        else {
            return Self::Legacy(vec!["chrome.determinism".to_owned()]);
        };
        let mut out = Map::new();
        let mut missing = Vec::new();
        for (name, value) in [
            (
                "schemaVersion",
                version(&recorded["schemaVersion"]).map(number),
            ),
            ("fixedNow", safe_integer(&recorded["fixedNow"]).map(number)),
            ("seed", seed(&recorded["seed"]).map(number)),
            ("locale", named(&recorded["locale"]).map(Value::from)),
        ] {
            match value {
                Some(value) => {
                    out.insert(name.to_owned(), value);
                }
                None => missing.push(format!("chrome.determinism.{name}")),
            }
        }
        if !missing.is_empty() {
            return Self::Legacy(missing);
        }
        let timezone = named(&recorded["timezone"]).unwrap_or(DEFAULT_TIMEZONE);
        out.insert("timezone".to_owned(), timezone.into());
        for name in ["acceptLanguage", "uiLanguage"] {
            if let Some(language) = named(&recorded[name]) {
                out.insert(name.to_owned(), language.into());
            }
        }
        if let Some(minimums) = font_minimums(&recorded["fontMinimums"]) {
            out.insert("fontMinimums".to_owned(), minimums);
        }
        Self::Seeded(out)
    }

    pub fn is_legacy(&self) -> bool {
        matches!(self, Self::Legacy(_))
    }

    /// What the report says about the reference, with the number of rows left out for it.
    pub fn report(&self, excluded: usize) -> Value {
        match self {
            Self::Seeded(recorded) => json!({
                "status": "seeded",
                "legacy": false,
                "unseeded": false,
                "recorded": recorded,
                "excludedRows": excluded,
            }),
            Self::Legacy(missing) => json!({
                "status": "legacy-unseeded",
                "legacy": true,
                "unseeded": true,
                "missing": missing,
                "excludedRows": excluded,
            }),
        }
    }
}

/// The inputs of the execution that made the model, with its reads of clock and randomness.
fn model_evidence(model: &Value) -> Option<Value> {
    let recorded = &model["executedDocument"]["determinism"];
    let reads = |name: &str| {
        safe_integer(&recorded[name])
            .filter(|reads| *reads >= 0.)
            .map_or(json!(0), number)
    };
    Some(json!({
        "schemaVersion": number(version(&recorded["schemaVersion"])?),
        "fixedNow": number(safe_integer(&recorded["fixedNow"])?),
        "seed": number(seed(&recorded["seed"])?),
        "locale": named(&recorded["locale"])?,
        "timezone": named(&recorded["timezone"])?,
        "clockReads": reads("clockReads"),
        "randomReads": reads("randomReads"),
    }))
}

pub struct Comparison {
    pub status: &'static str,
    pub model: Option<Value>,
    pub chrome: Option<Map<String, Value>>,
    pub missing: Vec<String>,
    pub conflicts: Vec<&'static str>,
}

impl Comparison {
    pub fn new(model: &Value, chrome: &Value) -> Self {
        let evidence = model_evidence(model);
        let unknown = js::truthy(&model["executedDocument"]) && evidence.is_none();
        let model_missing = unknown.then(|| "model.determinism".to_owned());
        let recorded = match Reference::inspect(chrome) {
            Reference::Seeded(recorded) => recorded,
            Reference::Legacy(mut missing) => {
                missing.extend(model_missing);
                return Self {
                    status: "legacy-unseeded",
                    model: evidence,
                    chrome: None,
                    missing,
                    conflicts: Vec::new(),
                };
            }
        };
        let conflicts: Vec<_> = ["fixedNow", "seed", "locale", "timezone"]
            .into_iter()
            .filter(|name| {
                evidence.as_ref().is_some_and(|model| {
                    Some(js::lower(&model[*name])) != recorded.get(*name).map(js::lower)
                })
            })
            .collect();
        Self {
            status: if conflicts.is_empty() {
                "matched"
            } else {
                "mismatched"
            },
            model: evidence,
            chrome: Some(recorded),
            missing: model_missing.into_iter().collect(),
            conflicts,
        }
    }

    pub fn legacy(&self) -> bool {
        self.chrome.is_none()
    }

    pub fn report(&self) -> Value {
        json!({
            "status": self.status,
            "legacy": self.legacy(),
            "unseeded": self.legacy(),
            "model": self.model,
            "chrome": self.chrome,
            "missing": self.missing,
            "conflicts": self.conflicts,
        })
    }
}

/// Whether a value depends on the clock, on randomness, or on both.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Dependency {
    clock: bool,
    random: bool,
}

impl Dependency {
    fn known(self) -> Option<Self> {
        (self != Self::default()).then_some(self)
    }

    /// Why a row that depends on it is no evidence against a legacy reference.
    pub fn exclusion(self) -> String {
        let on = match (self.clock, self.random) {
            (true, true) => "clock- and random-dependent",
            (true, false) => "clock-dependent",
            (false, _) => "random-dependent",
        };
        format!("{LEGACY}: {on}")
    }
}

/// The dependency that the element or one of its ancestors is marked with.
pub fn marked<'a>(chain: impl Iterator<Item = &'a Value>) -> Option<Dependency> {
    let mut found = Dependency::default();
    for element in chain {
        let marker = &element["determinism"];
        found.clock |= marker["clockDependent"] == true;
        found.random |= marker["randomDependent"] == true;
        let prop = |name: &str| literal(&element["props"][name]);
        let on = |name: &str| prop(name).is_some_and(|value| *value == true || value == "true");
        found.clock |= on("data-dui-clock-dependent");
        found.random |= on("data-dui-random-dependent");
        let both = prop("data-dui-determinism").and_then(Value::as_str);
        let both = both.unwrap_or_default();
        found.clock |= matches!(both, "clock-dependent" | "clock-and-random-dependent");
        found.random |= matches!(both, "random-dependent" | "clock-and-random-dependent");
    }
    found.known()
}

/// The dependency of the whole execution, for a model without marked elements.
pub fn executed(model: &Value) -> Option<Dependency> {
    let reads = model_evidence(model).and_then(|evidence| {
        Dependency {
            clock: evidence["clockReads"] != 0,
            random: evidence["randomReads"] != 0,
        }
        .known()
    });
    reads.or_else(|| {
        let mut found = Dependency::default();
        for diagnostic in js::items(&model["diagnostics"]) {
            let code = diagnostic["code"].as_str().unwrap_or_default();
            found.clock |= matches!(code, "clock-dependent" | "clock-or-random-dependent");
            found.random |= matches!(code, "random-dependent" | "clock-or-random-dependent");
        }
        found.known()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_metadata_leaves_a_reference_unseeded() {
        let missing = |chrome: Value| match Reference::inspect(&chrome) {
            Reference::Legacy(missing) => missing,
            Reference::Seeded(_) => Vec::new(),
        };
        let bare = json!({"url":"https://example.invalid/", "viewport":{"width":800}});
        assert_eq!(missing(bare), ["chrome.determinism"]);
        assert_eq!(
            missing(json!({"determinism":{"schemaVersion":0, "fixedNow":12.5, "locale":""}})),
            [
                "chrome.determinism.schemaVersion",
                "chrome.determinism.fixedNow",
                "chrome.determinism.seed",
                "chrome.determinism.locale",
            ]
        );
        let seeded = json!({"capture":{"determinism":{
            "schemaVersion":1, "fixedNow":5, "seed":4294967295_u32, "locale":" ko-KR ",
            "fontMinimums":{"hardPx":0, "logicalPx":10}, "uiLanguage":"",
        }}});
        let Reference::Seeded(recorded) = Reference::inspect(&seeded) else {
            panic!("recorded in the capture")
        };
        assert_eq!(
            Value::Object(recorded),
            json!({
                "schemaVersion":1, "fixedNow":5, "seed":4294967295_u32, "locale":"ko-KR",
                "timezone":"UTC", "fontMinimums":{"hardPx":0, "logicalPx":10},
            })
        );
    }

    #[test]
    fn diagnostics_and_ancestors_mark_a_dependency() {
        let text = |found: Option<Dependency>| found.map(Dependency::exclusion);
        let codes = |codes: &[&str]| {
            let diagnostics: Vec<_> = codes.iter().map(|code| json!({"code":code})).collect();
            text(executed(&json!({"diagnostics": diagnostics})))
        };
        let clock = "legacy unseeded reference: clock-dependent";
        let both = "legacy unseeded reference: clock- and random-dependent";
        assert_eq!(codes(&["clock-dependent"]).as_deref(), Some(clock));
        assert_eq!(codes(&["clock-or-random-dependent"]).as_deref(), Some(both));
        assert_eq!(codes(&["other"]), None);
        let chain = [
            json!({"props":{"data-dui-clock-dependent":{"kind":"literal", "value":"true"}}}),
            json!({"determinism":{"randomDependent":true}}),
        ];
        assert_eq!(text(marked(chain.iter())).as_deref(), Some(both));
        assert_eq!(text(marked(chain[..1].iter())).as_deref(), Some(clock));
        assert_eq!(text(marked([json!({})].iter())), None);
    }
}
