//! Assemble measured facts without inferring support from property names.
mod consumers;
mod evidence;
mod markdown;
mod replay;
mod sources;
use crate::{Result, output};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs,
    process::Command,
};

const PICTURE_CHECK: &str = "adapters/render-web/model-validator/picture-check.json";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Expand {
    model_properties: Vec<Property>,
    chrome_properties: Vec<Chrome>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    property: String,
    css_property: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chrome {
    css_property: String,
    model_properties: Vec<String>,
    effective_model_properties: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    model_properties: Vec<Geometry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Geometry {
    property: String,
    affects_geometry: bool,
    inherited: bool,
}
#[derive(Deserialize)]
struct Renderer {
    platform: String,
    cells: Vec<Cell>,
}
#[derive(Deserialize)]
struct Cell {
    cell: String,
    status: String,
    reason: Option<String>,
    detail: Option<String>,
    fixture: Option<String>,
}
#[derive(Default, Copy, Clone, Serialize)]
struct Count {
    supported: usize,
    total: usize,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Testable {
    supported: usize,
    total: usize,
    placeholder: usize,
    no_web_form: usize,
    reference_cannot_draw: usize,
    equality_only: usize,
}
/// The test that proves a property none of whose cells shows an effect.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Proof {
    file: String,
    test: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<String>,
    #[serde(default)]
    not_run_by_ci: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PictureCheck {
    proven_by_test: Map<String, Proof>,
}
#[derive(Default)]
struct Summary {
    styles: Map<String, Count>,
    /// By property or role, the values of its cells that are equality only.
    equality_only: Map<String, Vec<String>>,
    /// Properties with a wrong picture.
    wrong: Set<String>,
    other: Map<String, Value>,
    testable: Testable,
}

impl Summary {
    /// The cells that only equal Chrome's picture, and the properties without any proof. No
    /// picture shows an effect of an unverified property. A failing one has a wrong picture.
    fn without_effect(&self, tests: &Map<String, Proof>) -> Value {
        let proven = |name: &String| {
            let property = name.strip_prefix("style.").unwrap_or_default();
            tests.contains_key(name) || self.styles.get(property).is_some_and(|c| c.supported > 0)
        };
        let failing: Set<_> = self.wrong.iter().filter(|name| !proven(name)).collect();
        let unverified = self.equality_only.keys().filter(|name| !proven(name));
        let unverified: Set<_> = unverified.filter(|name| !failing.contains(name)).collect();
        json!({
            "equalityOnly":self.equality_only,
            "unverifiedProperties":unverified,
            "failingProperties":failing
        })
    }
}

fn summarize(cells: Vec<Cell>) -> Result<Summary> {
    let mut summary = Summary::default();
    let mut seen = Set::new();
    for Cell {
        cell,
        status,
        reason,
        detail,
        ..
    } in cells
    {
        if !seen.insert(cell.clone()) {
            return Err(format!("duplicate renderer cell {cell}").into());
        }
        let yes = match status.as_str() {
            "supported" => true,
            "unsupported" | "unverified" => false,
            _ => return Err(format!("renderer cell {cell} has unknown status {status}").into()),
        };
        if reason.as_deref() == Some("equality-only") {
            let (name, value) = cell.split_once('=').unwrap_or((&cell, ""));
            let values = summary.equality_only.entry(name.to_owned()).or_default();
            values.push(value.to_owned());
        }
        let Some(style) = cell.strip_prefix("style.") else {
            let mut item = json!({"status":status});
            if let Some(reason) = reason {
                item["reason"] = reason.into()
            }
            summary.other.insert(cell, item);
            continue;
        };
        let (key, _) = style
            .split_once('=')
            .filter(|(k, _)| !k.is_empty())
            .ok_or_else(|| format!("malformed style cell {cell}"))?;
        let count = summary.styles.entry(key.to_owned()).or_default();
        count.total += 1;
        count.supported += usize::from(yes);
        if matches!(
            reason.as_deref(),
            Some("picture-check-failed" | "assertion-failed")
        ) {
            summary.wrong.insert(format!("style.{key}"));
        }
        let t = &mut summary.testable;
        let proof = !yes && reason.as_deref() == Some("no-official-renderer-proof");
        let note = detail.unwrap_or_default();
        if !yes && reason.as_deref() == Some("placeholder-only") {
            t.placeholder += 1
        } else if proof && note.starts_with("Chrome cannot draw") {
            t.no_web_form += 1
        } else if proof && note.starts_with("the web renderer") {
            t.reference_cannot_draw += 1
        } else {
            t.total += 1;
            t.supported += usize::from(yes);
            t.equality_only += usize::from(reason.as_deref() == Some("equality-only"))
        }
    }
    Ok(summary)
}

fn effect(name: &str, effects: &Value) -> Value {
    match effects.get(name) {
        Some(e) => {
            json!({"cssProperty":name,"category":e["category"],"affectsPaint":e["affectsPaint"],"affectsLayout":e["affectsLayout"],"classified":true})
        }
        None => {
            json!({"cssProperty":name,"category":"conservative","affectsPaint":true,"affectsLayout":true,"classified":false})
        }
    }
}

#[derive(Default)]
struct Inputs {
    direct: Set<String>,
    effective: Set<String>,
    layout: Option<Geometry>,
}

fn mappings(expand: &Expand, layout: Layout) -> Result<Map<String, Inputs>> {
    let mut by_name = Map::new();
    for fact in &expand.model_properties {
        if by_name
            .insert(fact.property.clone(), Inputs::default())
            .is_some()
        {
            return Err(format!(
                "duplicate model property {} in expansion facts",
                fact.property
            )
            .into());
        }
    }
    for row in layout.model_properties {
        let name = row.property.clone();
        let inputs = by_name
            .get_mut(&name)
            .ok_or_else(|| format!("layout facts contain unknown model property {name}"))?;
        if inputs.layout.replace(row).is_some() {
            return Err(format!("duplicate model property {name} in layout facts").into());
        }
    }
    let mut seen = Set::new();
    for css in &expand.chrome_properties {
        let name = &css.css_property;
        if !seen.insert(name) {
            return Err(format!("duplicate Chrome CSS property {name}").into());
        }
        for (effective, properties) in [
            (false, &css.model_properties),
            (true, &css.effective_model_properties),
        ] {
            for property in properties {
                let row = by_name.get_mut(property).ok_or_else(|| {
                    format!("Chrome CSS property {name} maps to unknown model property {property}")
                })?;
                let names = if effective {
                    &mut row.effective
                } else {
                    &mut row.direct
                };
                names.insert(name.clone());
            }
        }
    }
    Ok(by_name)
}

fn build(
    expand: Expand,
    layout: Layout,
    effects: &Value,
    renderers: Map<String, Summary>,
    entries: Set<String>,
    tests: &Map<String, Proof>,
) -> Result<Value> {
    let inputs = mappings(&expand, layout)?;
    let mut rows = vec![];
    let mut totals = renderers
        .keys()
        .map(|k| (k, Count::default()))
        .collect::<Map<_, _>>();
    let mut unsupported = 0;
    for fact in expand.model_properties {
        let key = fact.property;
        let mapping = &inputs[&key];
        let geometry = mapping
            .layout
            .as_ref()
            .ok_or_else(|| format!("layout facts are missing model property {key}"))?;
        let names = mapping
            .effective
            .iter()
            .chain(fact.css_property.iter())
            .collect::<Set<_>>();
        let details = names.iter().map(|s| effect(s, effects)).collect::<Vec<_>>();
        let classes = details
            .iter()
            .filter_map(|e| e["category"].as_str())
            .collect::<Set<_>>();
        let mut counts = Map::new();
        for (name, total) in &mut totals {
            let count = renderers[*name]
                .styles
                .get(&key)
                .copied()
                .unwrap_or_default();
            total.supported += count.supported;
            total.total += count.total;
            counts.insert(*name, count);
        }
        if counts.values().all(|c| c.supported == 0) && !tests.contains_key(&format!("style.{key}"))
        {
            unsupported += 1
        }
        rows.push(json!({
            "property":key,"canonicalCssProperty":fact.css_property,
            "directChromeCssInputNames":mapping.direct,"effectiveChromeCssInputNames":mapping.effective,
            "cssInputNames":names,"effectClasses":classes,"effectDetails":details,
            "affectsGeometry":geometry.affects_geometry,"inherited":geometry.inherited,
            "renderers":counts,"viewerCssProperty":null
        }));
    }
    let mut gaps = expand
        .chrome_properties
        .iter()
        .filter(|c| c.effective_model_properties.is_empty())
        .map(|c| effect(&c.css_property, effects))
        .collect::<Vec<_>>();
    gaps.sort_by(|a, b| a["cssProperty"].as_str().cmp(&b["cssProperty"].as_str()));
    let mut other = Map::<_, Map<_, _>>::new();
    for (name, renderer) in &renderers {
        for (cell, status) in &renderer.other {
            other.entry(cell).or_default().insert(name, status);
        }
    }
    let cells = other
        .into_iter()
        .map(|(cell, r)| json!({"cell":cell,"renderers":r}))
        .collect::<Vec<_>>();
    let mut summary = json!({
        "modelProperties":rows.len(),"chromePropertiesMeasured":expand.chrome_properties.len(),
        "unmappedChromeProperties":gaps.len(),"modelPropertiesWithoutRendererSupport":unsupported,
        "inputConverterRegistryEntries":entries.len(),"renderers":totals,
        "propertiesProvenByTest":tests,
        "withoutEffect":renderers.iter().map(|(name, renderer)| {
            (name, renderer.without_effect(tests))
        }).collect::<Map<_, _>>()
    });
    if let Some(gpui) = renderers.get("gpui") {
        summary["gpuiChromeTestable"] = json!(gpui.testable)
    }
    Ok(
        json!({"schemaVersion":1,"inputConverters":{"registryPattern":"rules/input/*.json","entries":entries},
        "modelProperties":rows,"styleGaps":gaps,"nonStyleCells":cells,"summary":summary}),
    )
}

fn facts(name: &str, args: &[&str]) -> Result<String> {
    output(
        Command::new("cargo")
            .args([
                "run",
                "--locked",
                "-q",
                "-p",
                &format!("dui-{name}"),
                "--example",
                &format!("{name}-support-facts"),
                "--",
            ])
            .args(args),
    )
}

fn files(dir: &str) -> Result<Set<String>> {
    let mut found = Set::new();
    for file in fs::read_dir(dir)? {
        let entry = file?;
        if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|s| s == "json") {
            found.insert(format!("{dir}/{}", entry.file_name().to_string_lossy()));
        }
    }
    Ok(found)
}

pub fn run(check: bool) -> Result {
    let effects: Value = serde_json::from_slice(&fs::read(
        "crates/dui-css/rules/css-property-effects.v1.json",
    )?)?;
    if !effects["properties"].is_object() {
        return Err("css-property-effects.v1.json has no properties object".into());
    }
    let mut renderers = Map::new();
    let mut evidence = evidence::Evidence::default();
    for file in files("rules/render")? {
        if file == "rules/render/schema.json" {
            continue;
        }
        let r: Renderer = serde_json::from_slice(&fs::read(&file)?)
            .map_err(|e| format!("{file} is not a renderer matrix: {e}"))?;
        if r.platform == "gpui" {
            evidence = evidence::Evidence::read(&r.cells)?;
        }
        if renderers
            .insert(r.platform.clone(), summarize(r.cells)?)
            .is_some()
        {
            return Err(format!("duplicate renderer platform {}", r.platform).into());
        }
    }
    let entries = if std::path::Path::new("rules/input").exists() {
        files("rules/input")?
    } else {
        Set::new()
    };
    let pictures: PictureCheck = serde_json::from_slice(&fs::read(PICTURE_CHECK)?)?;
    let mut matrix = build(
        serde_json::from_str(&facts(
            "expand",
            &[
                "schemas/source-model.v1.schema.json",
                "rules/browser-chromium-support.v1.json",
            ],
        )?)?,
        serde_json::from_str(&facts("layout", &[])?)?,
        &effects["properties"],
        renderers,
        entries,
        &pictures.proven_by_test,
    )?;
    sources::Catalog::read()?.attach(&mut matrix, evidence)?;
    matrix["replayCases"] = replay::catalog()?;
    matrix["projectReplayCases"] = crate::replay_project::matrix()?;
    crate::schema::validate("rules/support-matrix.schema.json", &matrix)?;
    let paths = ["rules/support-matrix.v1.json", "docs/en/support-matrix.md"];
    let mut diffs = vec![];
    for (path, text) in paths.into_iter().zip([
        format!("{}\n", serde_json::to_string_pretty(&matrix)?),
        markdown::render(&matrix)?,
    ]) {
        if !check {
            fs::write(path, text)?
        } else if fs::read_to_string(path).ok().as_ref() != Some(&text) {
            diffs.push(path)
        }
    }
    if !diffs.is_empty() {
        return Err(format!("support matrix drift: {}", diffs.join(", ")).into());
    }
    let key = if check { "checked" } else { "written" };
    println!("{}", json!({"ok":true,(key):paths}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_malformed_duplicates_and_unknown_status() {
        for cells in [
            json!([{"cell":"style.color","status":"supported"}]),
            json!([{"cell":"other","status":"ok"}]),
            json!([{"cell":"other","status":"supported"},{"cell":"other","status":"unsupported"}]),
        ] {
            assert!(summarize(serde_json::from_value(cells).expect("cells")).is_err());
        }
    }

    #[test]
    fn only_unavailable_pictures_leave_chrome_totals() -> Result {
        let r = summarize(serde_json::from_value(json!([
            {"cell":"style.a=x","status":"supported"},
            {"cell":"style.a=y","status":"unsupported","reason":"assertion-failed"},
            {"cell":"style.a=b","status":"unsupported","reason":"placeholder-only"},
            {"cell":"style.a=c","status":"unsupported","reason":"no-official-renderer-proof","detail":"Chrome cannot draw x"},
            {"cell":"style.a=d","status":"unsupported","reason":"no-official-renderer-proof","detail":"the web renderer cannot draw x"},
            {"cell":"style.a=e","status":"unverified","reason":"equality-only","detail":"same"},
            {"cell":"other","status":"supported"}
        ]))?)?;
        assert_eq!(r.styles["a"].total, 6);
        assert_eq!(r.styles["a"].supported, 1);
        assert_eq!(r.other["other"]["status"], "supported");
        assert_eq!(
            json!(r.testable),
            json!({"supported":1,"total":3,"placeholder":1,"noWebForm":1,"referenceCannotDraw":1,"equalityOnly":1})
        );
        Ok(())
    }

    #[test]
    fn a_property_without_proof_is_unverified_or_failing() -> Result {
        let cell =
            |cell: &str, reason: &str| json!({"cell":cell,"status":"unverified","reason":reason});
        let cells: Vec<Cell> = serde_json::from_value(json!([
            cell("style.same=x", "equality-only"),
            cell("style.tested=x", "equality-only"),
            cell("style.wrong=x", "picture-check-failed"),
            cell("style.wrong=inherit", "equality-only"),
            {"cell":"style.proven=x","status":"supported"},
            cell("style.proven=inherit", "equality-only"),
            cell("style.other=x", "no-official-renderer-proof"),
            cell("role.list", "equality-only"),
            cell("role.item", "equality-only")
        ]))?;
        let proof = json!({"file":"a.rs","test":"b"});
        let tests = serde_json::from_value(json!({"style.tested":proof,"role.item":proof}))?;
        assert_eq!(
            summarize(cells)?.without_effect(&tests),
            json!({
                "equalityOnly":{
                    "role.item":[""], "role.list":[""],
                    "style.proven":["inherit"], "style.same":["x"], "style.tested":["x"],
                    "style.wrong":["inherit"]
                },
                "unverifiedProperties":["role.list", "style.same"],
                "failingProperties":["style.wrong"]
            })
        );
        Ok(())
    }

    #[test]
    fn combines_effective_and_canonical_names_and_records_gaps() -> Result {
        let expand = json!({"modelProperties":[{"property":"a","cssProperty":"base"}],"chromeProperties":[
            {"cssProperty":"x","modelProperties":[],"effectiveModelProperties":["a"]},
            {"cssProperty":"y","modelProperties":["a"],"effectiveModelProperties":[]}
        ]});
        let layout =
            json!({"modelProperties":[{"property":"a","inherited":false,"affectsGeometry":true}]});
        let effects = json!({"x":{"category":"paint","affectsPaint":true,"affectsLayout":false}});
        let assemble = |e: Value, l: Value| {
            build(
                serde_json::from_value(e)?,
                serde_json::from_value(l)?,
                &effects,
                Map::new(),
                Set::new(),
                &Map::new(),
            )
        };
        let result = assemble(expand.clone(), layout.clone())?;
        let row = &result["modelProperties"][0];
        assert_eq!(row["cssInputNames"], json!(["base", "x"]));
        assert_eq!(row["effectClasses"], json!(["conservative", "paint"]));
        assert_eq!(row["directChromeCssInputNames"], json!(["y"]));
        assert_eq!(row["effectiveChromeCssInputNames"], json!(["x"]));
        assert_eq!(row["viewerCssProperty"], Value::Null);
        assert_eq!(result["styleGaps"][0]["cssProperty"], "y");
        assert_eq!(
            result["summary"]["modelPropertiesWithoutRendererSupport"],
            1
        );
        assert!(assemble(expand.clone(), json!({"modelProperties":[]})).is_err());
        let mut invalid = expand;
        invalid["chromeProperties"][0]["modelProperties"] = json!(["unknown"]);
        assert!(assemble(invalid, layout).is_err());
        Ok(())
    }
}
