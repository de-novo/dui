//! Invert only declared destinations. Names of arguments, constants,
//! enclosing objects and similarly named renderer cells are not routes.
use super::evidence::{Evidence, Examples};
use super::{Deserialize, Map, Result, Serialize, Set, Value, files, fs, json};

#[derive(Deserialize)]
struct Registry {
    entries: Vec<Binding>,
    #[serde(default)]
    unconverted: Vec<Gap>,
}

#[derive(Deserialize)]
struct Gap {
    input: String,
    reason: String,
}

#[derive(Deserialize)]
struct Binding {
    input: String,
    #[serde(flatten)]
    single: Write,
    writes: Option<Vec<Write>>,
    list: Option<Write>,
}

#[derive(Deserialize)]
struct Write {
    property: Option<String>,
    also: Option<Vec<String>>,
    mirrored: Option<Value>,
    by: Option<Selector>,
}

#[derive(Deserialize)]
struct Selector {
    cases: Map<String, Option<Write>>,
}

// Only an explicit mirrored write permits the opposite side. These are
// the same pairs used by inputWrites in adapters/native-map/style-facts.mjs.
fn opposite(property: &str) -> Result<String> {
    for (side, other) in [
        ("Left", "Right"),
        ("Right", "Left"),
        ("left", "right"),
        ("right", "left"),
    ] {
        if property.contains(side) {
            return Ok(property.replacen(side, other, 1));
        }
    }
    for (side, other) in [("Start", "End"), ("End", "Start")] {
        if let Some(prefix) = property.strip_suffix(side) {
            return Ok(format!("{prefix}{other}"));
        }
    }
    Err(format!("unknown mirrored property {property}").into())
}

impl Write {
    fn destinations(&self, form: &Write, names: &mut Set<String>) -> Result {
        if let Some(name) = form.property.as_ref().or(self.property.as_ref()) {
            names.insert(name.clone());
            if let Some(value) = form.mirrored.as_ref().or(self.mirrored.as_ref()) {
                if value == true || value == "swapped" {
                    names.insert(opposite(name)?);
                } else if value != false {
                    return Err(format!("unknown mirrored flag for {name}").into());
                }
            }
        }
        if let Some(also) = form.also.as_ref().or(self.also.as_ref()) {
            names.extend(also.iter().cloned());
        }
        Ok(())
    }
}

impl Binding {
    fn properties(&self) -> Result<Set<String>> {
        let mut names = Set::new();
        let writes = self
            .writes
            .as_deref()
            .unwrap_or(std::slice::from_ref(&self.single));
        for write in writes.iter().chain(&self.list) {
            if let Some(by) = &write.by {
                // A null case skips this write. An empty object inherits it.
                for case in by.cases.values().flatten() {
                    write.destinations(case, &mut names)?;
                }
            } else {
                write.destinations(write, &mut names)?;
            }
        }
        Ok(names)
    }
}

#[derive(Deserialize)]
struct File {
    platforms: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    platform: String,
    aliases: Vec<Alias>,
    bundles: Vec<Bundle>,
    unconverted: Vec<Unconverted>,
}

#[derive(Deserialize)]
struct Alias {
    #[serde(rename = "as")]
    name: String,
    from: Option<String>,
    inputs: Vec<String>,
}

#[derive(Deserialize)]
struct Bundle {
    of: String,
    inputs: Vec<String>,
}

#[derive(Deserialize)]
struct Unconverted {
    reason: String,
    inputs: Vec<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    registered: usize,
    linked: usize,
    aliases: usize,
    bundles: usize,
    no_writes: usize,
    unconverted: usize,
    mapped_properties: usize,
    without_gpui_example: usize,
    partial_gpui: usize,
    gpui_examples: Examples,
}

impl Source {
    fn observe(&mut self, examples: &Examples) {
        self.mapped_properties += 1;
        self.gpui_examples.add(examples);
        if examples.supported() == 0 {
            self.without_gpui_example += 1;
        } else if examples.no_official_proof + examples.other_unsupported > 0 {
            self.partial_gpui += 1;
        }
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Native {
    aliases: Map<String, String>,
    bundles: Map<String, String>,
    no_writes: Set<String>,
    unconverted: Map<String, String>,
}

#[derive(Default)]
pub(super) struct Catalog {
    seen: Set<String>,
    native: Native,
    routes: Map<String, Map<String, Set<String>>>,
    sources: Map<String, Source>,
}

impl Catalog {
    pub fn read() -> Result<Self> {
        let registry = serde_json::from_slice(&fs::read("rules/input/native.v1.json")?)?;
        let mut groups = vec![];
        for path in files("rules/input/native-inputs")? {
            groups.extend(serde_json::from_slice::<File>(&fs::read(path)?)?.platforms);
        }
        Self::build(registry, groups)
    }

    fn build(registry: Registry, groups: Vec<Group>) -> Result<Self> {
        let mut catalog = Self::default();
        let mut definitions = Map::new();
        for entry in registry.entries {
            let properties = entry.properties()?;
            catalog.binding(&entry.input, &properties, None)?;
            definitions.insert(entry.input, properties);
        }
        for gap in registry.unconverted {
            catalog.gap(gap.input, &gap.reason)?;
        }
        for group in groups {
            let platform = group.platform;
            for alias in group.aliases {
                let home = alias.from.as_ref().unwrap_or(&platform);
                let id = format!("{home}/{}", alias.name);
                let names = definitions
                    .get(&id)
                    .ok_or_else(|| format!("unknown defining input {id}"))?;
                for path in alias.inputs {
                    catalog.binding(&format!("{platform}/{path}"), names, Some(&id))?;
                }
            }
            for bundle in group.bundles {
                for path in bundle.inputs {
                    let id = format!("{platform}/{path}");
                    let source = catalog.register(&id)?;
                    source.registered += 1;
                    source.bundles += 1;
                    catalog.native.bundles.insert(id, bundle.of.clone());
                }
            }
            for gap in group.unconverted {
                for path in gap.inputs {
                    catalog.gap(format!("{platform}/{path}"), &gap.reason)?;
                }
            }
        }
        Ok(catalog)
    }

    fn register(&mut self, id: &str) -> Result<&mut Source> {
        let (platform, _) = id
            .split_once('/')
            .filter(|(p, name)| !p.is_empty() && !name.is_empty())
            .ok_or_else(|| format!("invalid native input {id}"))?;
        if !self.seen.insert(id.into()) {
            return Err(format!("duplicate native input {id}").into());
        }
        Ok(self.sources.entry(platform.into()).or_default())
    }

    fn gap(&mut self, id: String, reason: &str) -> Result {
        self.register(&id)?.unconverted += 1;
        self.native.unconverted.insert(id, reason.into());
        Ok(())
    }

    fn binding(&mut self, id: &str, names: &Set<String>, alias: Option<&str>) -> Result {
        let source = self.register(id)?;
        source.registered += 1;
        source.aliases += usize::from(alias.is_some());
        source.no_writes += usize::from(names.is_empty());
        source.linked += usize::from(!names.is_empty());
        if let Some(home) = alias {
            self.native.aliases.insert(id.into(), home.into());
        }
        if names.is_empty() {
            self.native.no_writes.insert(id.into());
        }
        let (platform, _) = id.split_once('/').ok_or("missing platform")?;
        for name in names {
            self.routes
                .entry(name.clone())
                .or_default()
                .entry(platform.into())
                .or_default()
                .insert(id.into());
        }
        Ok(())
    }

    pub fn attach(mut self, matrix: &mut Value, mut evidence: Evidence) -> Result {
        let mut web = Set::new();
        let mut totals = Examples::default();
        for row in matrix["modelProperties"]
            .as_array_mut()
            .ok_or("missing properties")?
        {
            let key = row["property"].as_str().ok_or("missing property")?;
            let mut routes = self.routes.remove(key).unwrap_or_default();
            let css: Set<String> =
                serde_json::from_value(row["effectiveChromeCssInputNames"].clone())?;
            if !css.is_empty() {
                web.extend(css.iter().cloned());
                routes.insert("Web".into(), css);
            }
            let examples = evidence.examples.remove(key).unwrap_or_default();
            let comparisons = evidence.comparisons.remove(key).unwrap_or_default();
            totals.add(&examples);
            for source in routes.keys() {
                self.sources
                    .entry(source.clone())
                    .or_default()
                    .observe(&examples);
            }
            row["sourceInputs"] = json!(routes);
            row["gpuiExamples"] = json!(examples);
            row["hostComparisons"] = json!(comparisons);
        }
        if let Some(key) = self.routes.keys().chain(evidence.examples.keys()).next() {
            return Err(
                format!("unknown model property {key} in native inputs or GPUI evidence").into(),
            );
        }
        let css = self.sources.entry("Web".into()).or_default();
        css.unconverted = matrix["styleGaps"]
            .as_array()
            .ok_or("missing CSS gaps")?
            .len();
        css.registered = web.len() + css.unconverted;
        css.linked = web.len();
        matrix["inputConverters"]["native"] = json!(self.native);
        matrix["summary"]["sourcePlatforms"] = json!(self.sources);
        matrix["summary"]["gpuiExamples"] = json!(totals);
        matrix["summary"]["hostComparisons"] = json!({
            "variants":evidence.variants, "raw":evidence.raw,
            "distinctCells":evidence.distinct_cells, "byPlatform":evidence.platforms
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(entries: Value, groups: Value) -> Result<Catalog> {
        Catalog::build(
            serde_json::from_value(json!({"entries":entries}))?,
            serde_json::from_value(groups)?,
        )
    }

    fn matrix() -> Value {
        json!({
            "modelProperties":[
                {"property":"a","effectiveChromeCssInputNames":["one"],"canonicalCssProperty":"fallback"},
                {"property":"b","effectiveChromeCssInputNames":["one"]},
                {"property":"c","effectiveChromeCssInputNames":[]}
            ],
            "styleGaps":[{"cssProperty":"two"}]
        })
    }

    #[test]
    fn distinct_routes_aliases_and_unlinked_inputs() -> Result {
        let mut m = matrix();
        catalog(
            json!([
                {"input":"Android/simple","property":"a","also":["b"]},
                {"input":"Android/compound","writes":[
                    {"property":"a","by":{"cases":{"x":{},"y":{"property":"b"},"z":null}}},
                    {"property":"a","partial":true},
                    {"property":"unused","by":{"cases":{"x":{"property":"b"}}}}
                ], "list":{"property":"c"}},
                {"input":"Android/inert","writes":[],"noEffect":["none"]}
            ]),
            json!([{
                "platform":"Compose",
                "aliases":[{"as":"simple","from":"Android","inputs":["alias"]}],
                "bundles":[{"of":"Object","inputs":["box"]}],
                "unconverted":[{"reason":"context","inputs":["gap"]}]
            }]),
        )?
        .attach(&mut m, Evidence::default())?;
        let rows = &m["modelProperties"];
        assert_eq!(
            rows[0]["sourceInputs"],
            json!({"Web":["one"],"Android":["Android/compound","Android/simple"],"Compose":["Compose/alias"]})
        );
        assert_eq!(rows[0]["sourceInputs"], rows[1]["sourceInputs"]);
        assert_eq!(
            rows[2]["sourceInputs"],
            json!({"Android":["Android/compound"]})
        );
        let summary = &m["summary"]["sourcePlatforms"];
        assert_eq!(summary["Android"]["registered"], 3);
        assert_eq!(summary["Android"]["linked"], 2);
        assert_eq!(summary["Android"]["withoutGpuiExample"], 3);
        assert_eq!(summary["Compose"]["registered"], 2);
        assert_eq!(summary["Compose"]["linked"], 1);
        assert_eq!(summary["Compose"]["mappedProperties"], 2);
        assert_eq!(summary["Web"]["registered"], 2);
        assert_eq!(summary["Web"]["linked"], 1);
        assert_eq!(
            m["inputConverters"]["native"],
            json!({
                "aliases":{"Compose/alias":"Android/simple"},"bundles":{"Compose/box":"Object"},
                "noWrites":["Android/inert"],"unconverted":{"Compose/gap":"context"}
            })
        );
        Ok(())
    }

    #[test]
    fn only_explicit_mirroring_adds_the_opposite_side() -> Result {
        let binding: Binding = serde_json::from_value(json!({
            "input":"Android/edges","writes":[
                {"property":"left"},
                {"property":"borderTopLeftRadius","mirrored":"swapped"},
                {"by":{"cases":{"a":{"property":"marginStart","mirrored":true},"b":null}}},
                {"property":"ignored","also":["other"],"by":{"cases":{"off":null}}}
            ]
        }))?;
        assert_eq!(
            json!(binding.properties()?),
            json!([
                "borderTopLeftRadius",
                "borderTopRightRadius",
                "left",
                "marginEnd",
                "marginStart"
            ])
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_properties_duplicate_ids_and_missing_alias_targets() -> Result {
        let bad = catalog(json!([{"input":"Qt/x","property":"unknown"}]), json!([]))?;
        assert!(bad.attach(&mut matrix(), Evidence::default()).is_err());
        assert!(catalog(json!([{"input":"Qt/x"},{"input":"Qt/x"}]), json!([])).is_err());
        assert!(catalog(json!([]),json!([{
            "platform":"Qt","aliases":[{"as":"missing","inputs":["x"]}],"bundles":[],"unconverted":[]
        }])).is_err());
        Ok(())
    }

    #[test]
    fn chrome_match_and_mixed_examples_do_not_create_host_proof() -> Result {
        let mut m = matrix();
        let cells = serde_json::from_value::<Vec<super::super::Cell>>(json!([
            {"cell":"style.a=x","status":"supported","fixture":"adapters/render-web/picture"},
            {"cell":"style.a=y","status":"unsupported","reason":"no-official-renderer-proof"},
            {"cell":"style.b=x","status":"supported","fixture":"rules/controls/measured/ios.v1.json"},
            {"cell":"style.b=unresolved","status":"unsupported","reason":"placeholder-only"},
            {"cell":"style.c=x","status":"unsupported","reason":"assertion-failed"}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            serde_json::from_value(json!({"hosts":{},"cells":{}}))?,
        )?;
        catalog(json!([{"input":"Qt/test","property":"a"}]), json!([]))?
            .attach(&mut m, evidence)?;
        let s = &m["summary"];
        assert_eq!(s["sourcePlatforms"]["Web"]["partialGpui"], 1);
        assert_eq!(s["sourcePlatforms"]["Qt"]["gpuiExamples"]["chrome"], 1);
        assert_eq!(
            s["gpuiExamples"],
            json!({"chrome":1,"nativeHost":1,"unattributed":0,"placeholder":1,"noOfficialProof":1,"otherUnsupported":1})
        );
        assert_eq!(s["hostComparisons"]["byPlatform"], json!({}));
        Ok(())
    }
}
