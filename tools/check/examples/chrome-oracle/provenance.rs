//! Whether a model and a reference describe the same build, route, size and moment.
//! Comparison evidence is independent of alignment, verification exclusions and scoring.

use crate::{
    determinism::Comparison,
    js::{self, items, number},
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use url::Url;

pub const USAGE: &str =
    "[--model-build-sha256 HEX] [--chrome-build-sha256 HEX] [--model-width PX] [--model-height PX]";

/// What the caller recorded about the two sides, as given on the command line.
#[derive(Clone, Default)]
pub struct Options {
    pub model_build: Option<String>,
    pub chrome_build: Option<String>,
    pub model_width: Option<String>,
    pub model_height: Option<String>,
}

fn digest(value: Option<&String>) -> Option<Value> {
    let hex = |value: &&String| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit());
    value
        .filter(hex)
        .map(|value| value.to_ascii_lowercase().into())
}

fn dimension(value: f64) -> Option<Value> {
    (value.is_finite() && value > 0.).then(|| number(value))
}

/// Compare the final path across origins. Retain query and fragment differences without
/// copying credentials, query parameters or fragment values into a second artifact.
fn route(url: &Url) -> Option<Value> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let mut suffix = String::new();
    for (mark, part) in [('?', url.query()), ('#', url.fragment())] {
        if let Some(part) = part.filter(|part| !part.is_empty()) {
            suffix.push(mark);
            suffix.push_str(part);
        }
    }
    // The path percent-encode set of the URL Standard holds `^`, which this parser leaves as is.
    let path = url.path().replace('^', "%5E");
    if suffix.is_empty() {
        return Some(path.into());
    }
    let hash = Sha256::digest(suffix.as_bytes());
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    Some(format!("{path}?sha256={hex}").into())
}

fn page_route(url: &Value) -> Option<Value> {
    route(&Url::parse(url.as_str()?).ok()?)
}

fn screen_route(screen: &Value) -> Option<Value> {
    let path = screen["route"].as_str()?;
    if screen["origin"] == "inferred" || !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    route(
        &Url::parse("https://example.invalid")
            .ok()?
            .join(path)
            .ok()?,
    )
}

fn model_phase(model: &Value, component: &str, screen: &Value) -> Option<&'static str> {
    let reported = |code: &str| {
        items(&model["diagnostics"])
            .iter()
            .any(|item| item["code"] == code)
    };
    if reported("never-settled-time-dependent") {
        return Some("unsettled");
    }
    let document = &model["executedDocument"];
    let selection = &document["time"]["selection"];
    let after = selection["afterSettleMs"].as_f64();
    if selection["kind"] == "settle"
        && selection["provenance"] == "time:settle"
        && after == Some(0.)
    {
        return Some("settled");
    }
    if selection["kind"] == "time" && after.is_some_and(|after| after > 0.) {
        return Some("post-settle");
    }
    // The default combined execution can include changes after settle.
    if js::truthy(document) || reported("browserless-execution") {
        return None;
    }
    let root = items(&model["components"])
        .iter()
        .find(|entry| entry["id"] == component)
        .map_or(&Value::Null, |entry| &entry["root"]);
    let file = &root["location"]["file"];
    let html_file = root["tag"] == "html"
        && js::truthy(file)
        && items(&model["files"])
            .iter()
            .any(|entry| entry["path"] == *file && entry["language"] == "html");
    let before_scripts = js::truthy(&screen["id"])
        && items(&model["documentStyle"]["styleEvidence"])
            .iter()
            .any(|entry| {
                entry["screen"] == screen["id"]
                    && items(&entry["observed"]).contains(&json!("unproven-script"))
            });
    (html_file || before_scripts).then_some("initial")
}

/// Report only the reference capture policy and bounded numeric evidence.
/// Never copy page-supplied animation names or infer a phase for old dumps.
fn style_animations(value: &Value) -> Option<Value> {
    const MODE: &str = "finish-finite-hold-infinite-at-zero";
    if value["mode"] != MODE {
        return None;
    }
    let mut out = Map::from_iter([("mode".to_owned(), json!(MODE))]);
    for name in [
        "finishedTransitions",
        "finishedAnimations",
        "heldAtStart",
        "failed",
        "running",
    ] {
        let count = js::safe_integer(&value[name]).filter(|count| *count >= 0.)?;
        out.insert(name.to_owned(), number(count));
    }
    Some(out.into())
}

pub struct Provenance {
    pub status: &'static str,
    model: Value,
    chrome: Value,
    determinism: Comparison,
    pub missing: Vec<String>,
    pub conflicts: Vec<String>,
}

impl Provenance {
    pub fn compare(model: &Value, component: &str, chrome: &Value, options: &Options) -> Self {
        Self::with_render_size(model, component, chrome, options, [None; 2])
    }

    pub fn with_render_size(
        model: &Value,
        component: &str,
        chrome: &Value,
        options: &Options,
        render: [Option<f64>; 2],
    ) -> Self {
        let mut screens = items(&model["screens"])
            .iter()
            .filter(|screen| screen["component"] == component);
        let screen = match (screens.next(), screens.next()) {
            (Some(only), None) => only,
            _ => &Value::Null,
        };
        let determinism = Comparison::new(model, chrome);
        let size = |text: &Option<String>| dimension(js::parse_number(text.as_deref()?));
        let document = &model["executedDocument"];
        let viewport = |axis: &str| chrome["viewport"][axis].as_f64().and_then(dimension);
        let settled = chrome["settle"]["settled"].as_bool();
        let fields = [
            (
                "buildSha256",
                digest(options.model_build.as_ref()),
                digest(options.chrome_build.as_ref()),
            ),
            (
                "route",
                if js::truthy(document) {
                    page_route(&document["url"])
                } else {
                    screen_route(screen)
                },
                page_route(&chrome["url"]),
            ),
            ("width", size(&options.model_width), viewport("width")),
            ("height", size(&options.model_height), viewport("height")),
            (
                "phase",
                model_phase(model, component, screen).map(Value::from),
                settled.map(|settled| if settled { "settled" } else { "unsettled" }.into()),
            ),
        ];
        let mut candidate = Map::new();
        let mut reference = Map::new();
        if let Some(evidence) = &determinism.model {
            candidate.insert("determinism".to_owned(), evidence.clone());
        }
        if let Some(evidence) = &determinism.chrome {
            reference.insert("determinism".to_owned(), evidence.clone().into());
        }
        if let Some(animations) = style_animations(&chrome["settle"]["styleAnimations"]) {
            reference.insert("styleAnimations".to_owned(), animations);
        }
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();
        let mut both_unsettled = false;
        for (name, model, chrome) in fields {
            if model.is_none() {
                missing.push(format!("model.{name}"));
            }
            if chrome.is_none() {
                missing.push(format!("chrome.{name}"));
            }
            if model.is_some() && chrome.is_some() && model != chrome {
                conflicts.push(name.to_owned());
            }
            both_unsettled |= name == "phase"
                && model == chrome
                && model.as_ref().is_some_and(|phase| phase == "unsettled");
            candidate.insert(name.to_owned(), model.into());
            reference.insert(name.to_owned(), chrome.into());
        }
        conflicts.extend(
            determinism
                .conflicts
                .iter()
                .map(|name| format!("determinism.{name}")),
        );
        // A render can contradict the reference size, but cannot prove the expansion size.
        for (axis, size) in ["width", "height"].into_iter().zip(render) {
            if let Some(size) = size {
                let Some(size) = dimension(size) else {
                    missing.push(format!("render.{axis}"));
                    continue;
                };
                let recorded = [&reference[axis], &candidate[axis]]
                    .into_iter()
                    .find(|v| !v.is_null());
                if recorded.is_some_and(|value| value != &size) {
                    conflicts.push(format!("render.{axis}"));
                }
            }
        }
        // Two failed settle attempts cannot establish a common state.
        if both_unsettled {
            missing.extend(["model.settle", "chrome.settle"].map(str::to_owned));
        }
        Self {
            status: if !conflicts.is_empty() {
                "inconsistent"
            } else if !missing.is_empty() {
                "insufficient"
            } else {
                "matched"
            },
            model: candidate.into(),
            chrome: reference.into(),
            determinism,
            missing,
            conflicts,
        }
    }

    pub fn exploratory(&self) -> bool {
        self.status != "matched"
    }

    pub fn report(&self) -> Value {
        json!({
            "status": self.status,
            "exploratory": self.exploratory(),
            "model": self.model,
            "chrome": self.chrome,
            "determinism": self.determinism.report(),
            "missing": self.missing,
            "conflicts": self.conflicts,
        })
    }

    pub fn summary(&self) -> String {
        let mut parts = vec![format!("provenance {}", self.status)];
        if self.exploratory() {
            parts.push("exploratory".to_owned());
        }
        parts.push(if self.determinism.legacy() {
            "reference legacy/unseeded".to_owned()
        } else {
            format!("determinism {}", self.determinism.status)
        });
        for (name, fields) in [("conflicts", &self.conflicts), ("missing", &self.missing)] {
            if !fields.is_empty() {
                parts.push(format!("{name} {}", fields.join(", ")));
            }
        }
        parts.join("; ")
    }
}

#[cfg(test)]
mod tests;
