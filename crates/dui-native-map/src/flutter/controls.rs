//! Effects of one content argument. Indices refer to the source facts
//! a panel passes to its cards, which the caller removes by identity.
use super::{F, V, json, last, text};
use crate::foundation::number::js_text;
use serde::Serialize;
use std::collections::BTreeMap;

pub(super) const ACTIONS: &[&str] = &[
    "tabItems",
    "lying",
    "fieldLines",
    "spelling",
    "panels",
    "treeRows",
    "wheelBands",
];

#[derive(Default, Serialize)]
pub struct Content {
    numbers: BTreeMap<String, f64>,
    children: Vec<V>,
    content: Option<Vec<V>>,
    labels: Vec<Label>,
    bands: Option<Vec<V>>,
    handed: Vec<usize>,
}

// Asking for a translated label records its language on the screen.
// Only request the labels that will actually appear.
#[derive(Serialize)]
struct Label {
    key: String,
    uppercase: bool,
}

impl Content {
    fn set(&mut self, k: &str, n: f64) {
        self.numbers.insert(k.into(), n);
    }

    fn lines(&mut self, given: &V) -> Option<()> {
        let read = |k: &str, d: f64| {
            if given[k].is_null() {
                return Some(d);
            }
            given[k].as_f64().filter(|v| v.fract() == 0. && *v > 0.)
        };
        // Explicit null allows growth without a limit. Omission means a single line.
        let most = read(
            "maxLines",
            if given.get("maxLines").is_some() {
                0.
            } else {
                1.
            },
        )?;
        for (key, n) in [
            ("lines", read("minLines", most.max(1.))?),
            ("most-lines", most),
            ("hint-lines", read("hintMaxLines", most)?),
        ] {
            if n != 1. {
                self.set(key, n);
            }
        }
        Some(())
    }

    fn tabs(&mut self, items: &[V], given: &V) {
        let shifting = if given["type"].is_null() {
            items.len() >= 4
        } else {
            last(&given["type"]) == "shifting"
        };
        if shifting {
            self.set("shifting", 1.);
        }
        if !given["showUnselectedLabels"].as_bool().unwrap_or(!shifting) {
            self.set("without-other-labels", 1.);
        }
        self.content = Some(items.to_vec());
    }

    fn landscape(&mut self, v: &V, given: &V) -> Option<()> {
        let layout = last(v);
        if layout == "spread" || v.is_null() || last(&given["orientation"]) == "portrait" {
            return Some(());
        }
        if last(&given["orientation"]) != "landscape" {
            return None;
        }
        match layout {
            "linear" => self.set("in-line", 1.),
            "centered" => self.set("widest", given["windowHeight"].as_f64()?),
            _ => return None,
        }
        Some(())
    }

    fn suggestions(&mut self, values: &[V], rule: &V) -> Option<()> {
        if !values.iter().all(V::is_string) {
            return None;
        }
        let count = rule["most"].as_u64().map_or(values.len(), |n| n as usize);
        let shown = values[..count.min(values.len())].to_vec();
        if shown.is_empty()
            && let Some(key) = rule["none"].as_str()
        {
            self.labels.push(Label {
                key: key.into(),
                uppercase: false,
            });
        }
        if let Some(key) = rule["remove"].as_str() {
            self.set("delete", (shown.len() + self.labels.len()) as f64);
            self.labels.push(Label {
                key: key.into(),
                uppercase: true,
            });
        }
        self.content = Some(shown);
        Some(())
    }

    fn panels(&mut self, panels: &[V], ctx: &V) -> Option<()> {
        let rule = &ctx["rule"]["panels"];
        let open = &ctx["given"][text(&rule["opened"])];
        let flag = rule["open"].as_str()?;
        let mut cards: Vec<Vec<V>> = vec![];
        let mut previous = false;
        for p in panels {
            p["type"].as_str()?;
            let mut panel = p.clone();
            if !open.is_null() {
                if !panel["arguments"].is_object() {
                    panel["arguments"] = json!({});
                }
                panel["arguments"][flag] = json!(p["arguments"][text(&rule["value"])] == *open);
            }
            let active = panel["arguments"][flag] == true;
            if cards.is_empty() || active || previous {
                cards.push(vec![])
            }
            cards.last_mut()?.push(panel);
            previous = active;
        }
        let keys = rule["hands"].as_array()?;
        let mut handed = vec![];
        for (i, f) in ctx["facts"].as_array()?.iter().enumerate() {
            if keys.contains(&f["path"]) {
                self.handed.push(i);
                handed.push(f);
            }
        }
        let card = |content: Vec<V>| {
            json!({
                "control": {"kind":rule["card"]},
                "content":content, "facts":handed, "platform":ctx["platform"]
            })
        };
        self.content = Some(cards.into_iter().map(card).collect());
        Some(())
    }
}

// https://api.flutter.dev/flutter/widgets/TreeSliver/defaultTreeNodeBuilder.html
fn row(title: String, parent: bool, open: bool) -> Option<V> {
    static TREE: std::sync::LazyLock<serde_json::Result<V>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../../rules/input/flutter-tree.v1.json"))
    });
    let tree = TREE.as_ref().ok()?;
    let mut icons = Vec::new();
    if parent {
        let mut icon = tree["arrow"].clone();
        if open {
            icon["declares"].as_array_mut()?.push(tree["turn"].clone());
        }
        icons.push(icon);
    }
    let mut place = tree["place"].clone();
    place["children"] = V::Array(icons);
    let mut row = tree["row"].clone();
    row["children"] = json!([place, title]);
    Some(row)
}

fn rows(nodes: &[V], out: &mut Vec<V>) -> Option<()> {
    for node in nodes {
        node["type"].as_str()?;
        let args = &node["arguments"];
        let label = &args["content"];
        let title = if let Some(s) = label.as_str() {
            s.to_owned()
        } else {
            js_text(label.as_f64()?)
        };
        let children = args["children"].as_array();
        let open = args["expanded"] == true;
        let parent = children.is_some_and(|a| !a.is_empty());
        out.push(row(title, parent, open)?);
        if open && args.get("children").is_some() {
            rows(children?, out)?
        }
    }
    Some(())
}

pub fn action(name: &str, ctx: &V) -> Option<Content> {
    let v = &ctx["value"];
    let given = &ctx["given"];
    let mut out = Content::default();
    match name {
        "wheelBands" => {
            if !v.is_null() {
                out.bands = Some(v.as_array()?.clone());
            }
        }
        "tabItems" => out.tabs(v.as_array()?, given),
        "lying" => out.landscape(v, given)?,
        "fieldLines" => out.lines(given)?,
        "spelling" => out.suggestions(v.as_array()?, &ctx["rule"]["spelling"])?,
        "panels" => out.panels(v.as_array()?, ctx)?,
        "treeRows" => {
            if given.get("treeNodeBuilder").is_none() {
                rows(v.as_array()?, &mut out.children)?
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Preserve the source order of arguments the selected widget cannot read.
pub fn adapt(input: &F) -> Option<V> {
    let node = input.at("node");
    let rules = input.at("rules");
    let rule = rules.at("types").field(node.string("type")?)?;
    let target = input
        .at("theme")
        .string(rules.string("by")?)?
        .rsplit('.')
        .next()?;
    if target.is_empty() {
        return None;
    }
    let mut other = node.to_json();
    let args = node.at("arguments");
    if !rules
        .at("platforms")
        .items()
        .iter()
        .any(|p| p.text() == Some(target))
    {
        let mut a = args.to_json();
        if let Some(obj) = a.as_object_mut() {
            obj.remove(rule.string("only").unwrap_or_default());
        } else {
            a = json!({});
        }
        other["arguments"] = a;
        return Some(other);
    }
    let mut taken = json!({});
    let mut read = vec![];
    for (name, from) in rule.at("takes").pairs() {
        let key = from.text()?;
        read.push(key);
        if let Some(v) = args.field(key) {
            taken[name] = v.to_json();
        }
    }
    let size = rule.at("box").at("height");
    read.extend(size.string("by"));
    read.extend(rule.at("drops").items().iter().filter_map(F::text));
    let unread = args
        .pairs()
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| !read.contains(k))
        .collect::<Vec<_>>();
    other["type"] = json!(rule.string("type")?);
    other["arguments"] = taken;
    if !unread.is_empty() {
        other["unread"] = json!(unread);
    }
    if !rule.has("box") {
        return Some(other);
    }
    let name = last(&args.at(size.string("by")?).to_json()).to_owned();
    let height = size
        .at("of")
        .field(&name)
        .unwrap_or_else(|| size.at("else"));
    let mut output = json!({
        "type":"box",
        "declares":[
            ["width",rule.at("box").at("width")],["height",height],["display","flex"],
            ["alignItems","center"],["justifyContent","center"]
        ],
        "children":[other]
    });
    if let Some(loc) = node.field("location") {
        output["location"] = loc.to_json();
    }
    Some(output)
}

/// Overlay builders return one result per visible wheel in display order.
/// A null result keeps the corresponding wheel free of a band.
pub fn wheel_bands(v: &V) -> Option<V> {
    let mut result = json!({"control":v["control"],"slots":v["slots"]});
    if v["bands"].is_null() {
        return Some(result);
    }
    v["control"].as_object()?;
    v["slots"].as_object()?;
    let n = &v["control"]["numbers"];
    if !n.is_null() && !n.is_object() {
        return None;
    }
    let mark = |name: &str| n[name].as_f64().is_some_and(|x| x != 0.);
    let mut days = ["month", "day", "year"]
        .into_iter()
        .enumerate()
        .map(|(i, key)| (n[format!("{key}-at")].as_f64().unwrap_or(i as f64), key))
        .collect::<Vec<_>>();
    days.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut order = days.iter().map(|(_, name)| *name).collect::<Vec<_>>();
    if !mark("date-last") {
        order.push("date")
    }
    if mark("period-first") {
        order.extend(["period", "hour", "minute"])
    } else {
        order.extend(["hour", "minute", "second", "period"])
    }
    if mark("date-last") {
        order.push("date")
    }
    order.retain(|&name| v["slots"][name].as_array().is_some_and(|a| !a.is_empty()));
    let bands = v["bands"].as_array()?;
    if bands.len() != order.len() {
        return None;
    }
    result["control"]["numbers"]["banded"] = json!(1);
    for (name, band) in order.into_iter().zip(bands) {
        if !band.is_null() {
            result["slots"][format!("{name}-selection")] = json!([band]);
        }
    }
    Some(result)
}
