//! Input names, structured values, and groups common to the source readers.
use crate::{FactValue as F, foundation::rules::Rules};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
mod arguments;
mod bundles;
mod colors;
mod constraints;
pub mod declarations;
pub mod groups;
mod named;
mod paint;
pub mod placement;
mod react_native;
mod register;
mod sdk;
pub mod shapes;
mod transforms;

pub use constraints::inputs as frame_inputs;
pub use named::{canonical, every_state};
pub use register::AREA;
pub use sdk::{font_gap, outline_gap};

fn table() -> Option<&'static serde_json::Value> {
    static TABLE: LazyLock<serde_json::Result<serde_json::Value>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../../rules/native-sdk.v1.json"))
    });
    TABLE.as_ref().ok()
}

// Lookup is indexed, iteration follows the declaration order of the SDK
// tables. The inventory and the proof fixtures both visit rows in this order.
#[derive(Default)]
struct Table {
    rows: BTreeMap<String, F>,
    order: Vec<String>,
}

impl Table {
    fn insert(&mut self, key: String, value: F) -> Option<F> {
        let old = self.rows.insert(key.clone(), value);
        if old.is_none() {
            self.order.push(key)
        }
        old
    }

    fn get(&self, key: &str) -> Option<&F> {
        self.rows.get(key)
    }

    fn contains_key(&self, key: &str) -> bool {
        self.rows.contains_key(key)
    }
}

impl Serialize for Table {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.order
                .iter()
                .filter_map(|k| self.get(k).map(|v| (k, v))),
        )
    }
}

type Result<T> = std::result::Result<T, String>;

#[derive(Serialize)]
pub struct Inputs {
    aliases: Table,
    bundles: Table,
    gaps: Table,
    calls: Table,
    values: Table,
    themes: Table,
    #[serde(skip)]
    families: Vec<(String, String)>,
    #[serde(skip)]
    platforms: BTreeSet<String>,
    #[serde(skip)]
    registry: Rules,
}

pub static INPUTS: LazyLock<Result<Inputs>> = LazyLock::new(Inputs::read);

macro_rules! data {
    ($name:literal) => {
        serde_json::from_str::<F>(include_str!(concat!(
            "../../../../rules/input/",
            $name,
            ".v1.json"
        )))
        .map_err(|e| e.to_string())?
    };
}

impl Inputs {
    fn read() -> Result<Self> {
        let mut db = Self {
            aliases: Table::default(),
            bundles: Table::default(),
            gaps: Table::default(),
            calls: Table::default(),
            values: Table::default(),
            themes: Table::default(),
            platforms: BTreeSet::new(),
            families: Vec::new(),
            registry: Rules::read().map_err(|e| format!("{e:?}"))?,
        };
        for file in [
            data!("native-inputs/android"),
            data!("native-inputs/apple"),
            data!("native-inputs/apple-states"),
            data!("native-inputs/desktop"),
            data!("native-inputs/flutter"),
            data!("native-inputs/react-native"),
        ] {
            for group in file.at("platforms").items() {
                db.register(group)?
            }
            for family in file.at("families").items() {
                let from = required(family, "from")?;
                for t in family.at("types").items().iter().filter_map(F::text) {
                    db.families.push((format!("{t}."), format!("{from}.")));
                }
            }
        }
        db.families.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
        for group in data!("native-values/android").at("platforms").items() {
            let platform = required(group, "platform")?;
            db.platforms.insert(platform.to_owned());
            for list in group.at("values").items() {
                for (path, node) in list.at("values").pairs() {
                    let key = format!("{platform}/{path}");
                    let mut entry = F::object([
                        ("node", node.clone()),
                        ("theme", F::Bool(list.at("theme") == &F::Bool(true))),
                    ]);
                    for k in ["use", "sample"] {
                        entry.assign(k, list.field(k))
                    }
                    if db.values.insert(key.clone(), entry).is_some() {
                        return Err(format!("Duplicate named value {key}"));
                    }
                }
            }
            for (key, map) in [("calls", &mut db.calls), ("themes", &mut db.themes)] {
                for (k, v) in group.at(key).pairs() {
                    map.insert(format!("{platform}/{k}"), v.clone());
                }
            }
        }
        Ok(db)
    }

    fn register(&mut self, group: &F) -> Result<()> {
        let platform = required(group, "platform")?;
        for kind in ["aliases", "bundles", "unconverted"] {
            for entry in group.at(kind).items() {
                let mut spec = F::object([]);
                let keys: &[&str] = match kind {
                    "aliases" => {
                        let from = entry.string("from").unwrap_or(platform);
                        spec.put("as", F::Text(format!("{from}/{}", required(entry, "as")?)));
                        &["on", "part", "state", "value"]
                    }
                    "bundles" => {
                        spec.put(
                            "type",
                            F::Text(format!("{platform}/{}", required(entry, "of")?)),
                        );
                        &["on", "state", "value", "style"]
                    }
                    _ => &["reason", "needs"],
                };
                for k in keys {
                    spec.assign(k, entry.field(k))
                }
                for name in entry.at("inputs").items().iter().filter_map(F::text) {
                    let key = format!("{platform}/{name}");
                    if self.registry.rule(&key).is_some()
                        || self.registry.unconverted(&key).is_some()
                    {
                        return Err(format!("Duplicate style binding {key}"));
                    }
                    if let Some(alias) = spec.string("as")
                        && self.registry.rule(alias).is_none()
                    {
                        return Err(format!("Unknown defining input {alias}"));
                    }
                    if let Some(reason) = spec.string("reason")
                        && self.registry.reason(reason).is_none()
                    {
                        return Err(format!("Unknown reason {reason}"));
                    }
                    if self.direct(&key) {
                        return Err(format!("Duplicate native input {key}"));
                    }
                    let map = match kind {
                        "aliases" => &mut self.aliases,
                        "bundles" => &mut self.bundles,
                        _ => &mut self.gaps,
                    };
                    map.insert(key, spec.clone());
                }
            }
        }
        Ok(())
    }

    fn direct(&self, k: &str) -> bool {
        self.aliases.contains_key(k) || self.bundles.contains_key(k) || self.gaps.contains_key(k)
    }

    /// Breadth first, most specific family first at each level.
    pub fn candidates(&self, input: &str) -> Vec<String> {
        let mut queue = vec![input.to_string()];
        queue.extend(self.inherited_view_style(input));
        let mut i = 0;
        while i < queue.len() {
            for (prefix, from) in &self.families {
                if let Some(tail) = queue[i].strip_prefix(prefix) {
                    let next = format!("{from}{tail}");
                    if !queue.contains(&next) {
                        queue.push(next)
                    }
                }
            }
            i += 1
        }
        queue
    }

    fn known(&self, name: &str) -> bool {
        self.direct(name)
            || self.registry.rule(name).is_some()
            || self.registry.unconverted(name).is_some()
    }

    pub fn family(&self, input: &str) -> String {
        if self.known(input) {
            input.to_owned()
        } else {
            self.lookup(input).1
        }
    }

    /// Keep all three views of a name together when the surrounding tool
    /// has an additional registry of its own.
    pub fn lookup(&self, input: &str) -> (Vec<String>, String, String) {
        let candidates = self.candidates(input);
        let name = candidates
            .iter()
            .find(|k| self.known(k))
            .map_or(input, String::as_str);
        let target = self
            .aliases
            .get(name)
            .and_then(|v| v.string("as"))
            .unwrap_or(name);
        let (name, target) = (name.to_owned(), target.to_owned());
        (candidates, name, target)
    }
}

fn required<'a>(v: &'a F, k: &str) -> Result<&'a str> {
    v.string(k)
        .ok_or_else(|| format!("Missing {k} in input table"))
}

/// Inputs owned by the element. The proof tools supply them explicitly
/// until the element reader can populate these from the source facts.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct ElementInputs {
    /// Constructor identity supplied by the SDK reader, independent of the value.
    #[serde(rename = "sdkType")]
    pub sdk_type: Option<String>,
    pub direction: Option<String>,
    /// Resolved facts keyed by their role in the rule. A role such as
    /// surface can be supplied by the last of several named inputs.
    pub siblings: BTreeMap<String, serde_json::Value>,
}
