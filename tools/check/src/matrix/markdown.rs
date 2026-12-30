use crate::Result;
use serde_json::Value;

fn code(name: &str) -> String {
    format!("`{name}`")
}
fn list(values: &Value, quoted: bool) -> String {
    let names = values
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|s| if quoted { code(s) } else { s.to_owned() })
        .collect::<Vec<_>>();
    if names.is_empty() {
        "—".into()
    } else {
        names.join(", ")
    }
}
fn yes(value: &Value) -> String {
    if *value == true {
        "yes".into()
    } else {
        "no".into()
    }
}
fn row(cells: Vec<String>) -> String {
    format!(
        "| {} |",
        cells
            .into_iter()
            .map(|v| v.replace('|', "\\|").replace('\n', " "))
            .collect::<Vec<_>>()
            .join(" | ")
    )
}
fn fraction(c: &Value) -> String {
    format!("{}/{}", c["supported"], c["total"])
}
fn viewer(layout: bool, c: &Value) -> String {
    match (layout, c["total"].as_u64().unwrap_or_default() > 0) {
        (true, true) => format!("layout {}", fraction(c)),
        (true, false) => "layout".into(),
        (false, true) => fraction(c),
        (false, false) => "—".into(),
    }
}
fn attribution(s: &Value) -> String {
    let e = &s["gpuiExamples"];
    let h = &s["hostComparisons"];
    let raw = &h["raw"];
    let distinct = &h["distinctCells"];
    format!(
        "Of the supported GPUI style cells, {} use Chrome as the primary reference, {} use a native host and {} have no classified reference. Of {} placeholders, {} mark `=unresolved` and {} stand in for concrete values. Another {} cells have no official renderer proof and {} are otherwise unsupported. {} more are equality only. The legacy `gpuiChromeTestable` total includes native host matches.\n\nAcross {} host variants, the raw verdicts record {} direct matches, {} equivalent pictures, {} cases with no visible effect and {} with only unequal pictures. Counting each cell once across all hosts gives {} direct matches, {} equivalent pictures, {} with no visible effect and {} unequal.",
        e["chrome"],
        e["nativeHost"],
        e["unattributed"],
        e["placeholder"],
        e["unresolved"],
        e["concretePlaceholder"],
        e["noOfficialProof"],
        e["otherUnsupported"],
        e["equalityOnly"],
        h["variants"],
        raw["direct"],
        raw["equivalent"],
        raw["noVisibleEffect"],
        raw["unequal"],
        distinct["direct"],
        distinct["equivalent"],
        distinct["noVisibleEffect"],
        distinct["unequal"]
    )
}

/// The equality only cells of a renderer by property.
fn values(without: &Value) -> impl Iterator<Item = (&String, &Vec<Value>)> {
    let names = without["equalityOnly"].as_object().into_iter().flatten();
    names.filter_map(|(name, all)| Some((name, all.as_array()?)))
}

fn equality_only(s: &Value) -> String {
    let rows = values(&s["withoutEffect"]["web"]).map(|(name, all)| {
        let named = all.iter().filter(|value| *value != "").cloned().collect();
        let named = list(&Value::Array(named), true);
        row(vec![code(name), all.len().to_string(), named])
    });
    rows.collect::<Vec<_>>().join("\n")
}

fn tests(s: &Value) -> String {
    let mut rows = vec![];
    for (name, proof) in s["propertiesProvenByTest"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let text = |key: &str| proof[key].as_str().unwrap_or("—");
        let (file, test) = (text("file"), text("test"));
        rows.push(row(vec![
            code(name),
            format!("[`{test}`](../../{file})"),
            text("limit").to_owned(),
            yes(&Value::Bool(proof["notRunByCi"] != true)),
        ]));
    }
    rows.join("\n")
}

fn source_rows(s: &Value, sources: &[&String]) -> String {
    let mut rows = vec![];
    // A comparison host can have evidence without being an input registry.
    let other_hosts = s["hostComparisons"]["byPlatform"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.keys())
        .filter(|name| !sources.contains(name));
    for name in sources.iter().copied().chain(other_hosts) {
        let source = &s["sourcePlatforms"][name];
        let hosts = &s["hostComparisons"]["byPlatform"][name];
        let mut cells = vec![code(name)];
        let counts = |data: &Value, key: &str| {
            if data.is_null() {
                "—".into()
            } else {
                data[key].to_string()
            }
        };
        cells.extend(
            [
                "registered",
                "linked",
                "aliases",
                "bundles",
                "noWrites",
                "unconverted",
                "dedicatedProperties",
                "resetOnly",
                "noGpuiData",
                "noneSupportedGpui",
                "partialGpui",
            ]
            .map(|key| counts(source, key)),
        );
        cells.extend(
            ["direct", "equivalent", "noVisibleEffect", "unequal"].map(|key| counts(hosts, key)),
        );
        rows.push(row(cells));
    }
    rows.join("\n")
}

fn assessments(summary: &Value, sources: &[&String]) -> String {
    let native = sources
        .iter()
        .copied()
        .filter(|name| name.as_str() != "Web")
        .map(|name| (name, &summary["sourcePlatforms"][name]))
        .collect::<Vec<_>>();
    let mut header = vec!["Reason".into()];
    header.extend(native.iter().map(|(name, _)| code(name)));
    header.push("Total".into());
    let mut divider = vec!["---:".into(); header.len()];
    divider[0] = "---".into();
    let mut rows = vec![row(header), row(divider)];
    let reasons = native
        .iter()
        .filter_map(|(_, source)| source["unconvertedByReason"].as_object())
        .flat_map(|reasons| reasons.keys())
        .collect::<super::Set<_>>();
    let counts = |label: String, field: &str, reason: Option<&str>| {
        let mut cells = vec![label];
        let mut total = 0;
        for (_, source) in &native {
            if source["unconvertedByReason"].is_null() || source[field].is_null() {
                cells.push("—".into());
                continue;
            }
            let group = &source[field];
            let count = reason
                .map_or(group, |key| &group[key])
                .as_u64()
                .unwrap_or_default();
            total += count;
            cells.push(count.to_string());
        }
        cells.push(total.to_string());
        row(cells)
    };
    for reason in reasons {
        rows.push(counts(code(reason), "unconvertedByReason", Some(reason)));
    }
    rows.push(counts("**Assessed**".into(), "unconverted", None));
    rows.push(counts(
        "With separate rules (subset)".into(),
        "separateRuleInputs",
        None,
    ));
    rows.join("\n")
}

pub(super) fn render(matrix: &Value) -> Result<String> {
    let s = &matrix["summary"];
    let names = s["renderers"]
        .as_object()
        .ok_or("missing renderer summary")?
        .keys()
        .collect::<Vec<_>>();
    let sources = s["sourcePlatforms"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys())
        .collect::<Vec<_>>();
    let totals = names
        .iter()
        .map(|name| {
            let without = &s["withoutEffect"][*name];
            let unverified = without["unverifiedProperties"].as_array();
            row(vec![
                code(name),
                s["renderers"][*name]["supported"].to_string(),
                values(without)
                    .map(|(_, all)| all.len())
                    .sum::<usize>()
                    .to_string(),
                unverified.map_or(0, Vec::len).to_string(),
                s["renderers"][*name]["total"].to_string(),
            ])
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut header = [
        "Model property",
        "CSS input names",
        "Effect class",
        "Affects geometry",
        "Inherited",
    ]
    .map(str::to_owned)
    .to_vec();
    header.extend(sources.iter().map(|name| format!("Input {name}")));
    header.extend(names.iter().copied().cloned());
    header.push("GPUI viewer".into());
    let mut divider = vec!["---".to_owned(); 5];
    divider.extend(vec!["---:".to_owned(); sources.len() + names.len()]);
    divider.push("---".into());
    let mut styles = vec![row(header), row(divider)];
    let mut resets = vec![];
    let (mut layout, mut paint, mut unpainted, mut unrecorded) = (0, 0, 0, 0);
    for entry in matrix["modelProperties"]
        .as_array()
        .ok_or("missing model properties")?
    {
        let geometry = &entry["affectsGeometry"];
        let gpui = &entry["renderers"]["gpui"];
        if *geometry == true {
            layout += 1
        } else if gpui["supported"].as_u64().unwrap_or_default() > 0
            || !s["propertiesProvenByTest"]
                [format!("style.{}", entry["property"].as_str().unwrap_or_default())]
            .is_null()
        {
            paint += 1
        } else if gpui["total"].as_u64().unwrap_or_default() > 0 {
            unpainted += 1
        } else {
            unrecorded += 1
        }
        let mut cells = vec![
            code(entry["property"].as_str().ok_or("missing property")?),
            list(&entry["cssInputNames"], true),
            list(&entry["effectClasses"], false),
            yes(geometry),
            yes(&entry["inherited"]),
        ];
        let reset_only = entry["webResetOnly"] == true;
        if reset_only {
            resets.push(cells[0].clone());
        }
        cells.extend(sources.iter().map(|name| {
            if reset_only && name.as_str() == "Web" {
                return "reset only".into();
            }
            entry["sourceInputs"][*name]
                .as_array()
                .map_or_else(|| "—".into(), |ids| ids.len().to_string())
        }));
        cells.extend(names.iter().map(|n| fraction(&entry["renderers"][*n])));
        cells.push(viewer(*geometry == true, gpui));
        styles.push(row(cells));
    }
    let mut gaps = vec![];
    for gap in matrix["styleGaps"].as_array().ok_or("missing gaps")? {
        gaps.push(row(vec![
            code(gap["cssProperty"].as_str().ok_or("missing name")?),
            gap["category"]
                .as_str()
                .ok_or("missing category")?
                .to_owned(),
        ]));
    }
    let mut header = vec!["Cell".to_owned()];
    header.extend(names.iter().copied().cloned());
    let mut others = vec![row(header), row(vec!["---".into(); names.len() + 1])];
    for entry in matrix["nonStyleCells"]
        .as_array()
        .ok_or("missing non-style cells")?
    {
        let mut cells = vec![code(entry["cell"].as_str().ok_or("missing cell")?)];
        cells.extend(names.iter().map(|n| {
            entry["renderers"][*n]["status"]
                .as_str()
                .unwrap_or("—")
                .to_owned()
        }));
        others.push(row(cells));
    }
    let registry = if s["inputConverterRegistryEntries"] == 0 {
        "- Native input converters: no files match `rules/input/*.json`. No native style converter exists yet: the Swift and Flutter map adapters emit no styles, so this matrix has no native input rows.".to_owned()
    } else {
        format!(
            "- Top-level input registry files: {}. See the [platform inventory](platform-inventory.md) for input bindings and their independent renderer evidence.",
            list(&matrix["inputConverters"]["entries"], true)
        )
    };
    Ok(format!(
        include_str!("page.md"),
        registry = registry,
        props = s["modelProperties"],
        measured = s["chromePropertiesMeasured"],
        missing = s["unmappedChromeProperties"],
        unsupported = s["modelPropertiesWithoutRendererSupport"],
        inputs = s["inputConverterRegistryEntries"],
        totals = totals,
        attribution = attribution(s),
        sources = source_rows(s, &sources),
        assessments = assessments(s, &sources),
        tests = tests(s),
        equality_only = equality_only(s),
        unverified = list(&s["withoutEffect"]["gpui"]["unverifiedProperties"], true),
        failing = list(&s["withoutEffect"]["gpui"]["failingProperties"], true),
        concrete = list(&s["concretePlaceholderCells"], true),
        resets = if resets.is_empty() {
            "—".into()
        } else {
            resets.join(", ")
        },
        layout = layout,
        paint = paint,
        unpainted = unpainted,
        unrecorded = unrecorded,
        styles = styles.join("\n"),
        gaps = gaps.join("\n"),
        others = others.join("\n")
    ))
}

#[test]
fn viewer_uses_geometry_and_paint_independently() {
    let c = serde_json::json!({"supported":2,"total":3});
    assert_eq!(viewer(true, &c), "layout 2/3");
    assert_eq!(viewer(false, &c), "2/3");
    assert_eq!(viewer(true, &Value::Null), "layout");
    assert_eq!(viewer(false, &Value::Null), "—");
}

#[test]
fn markdown_counts_layout_paint_and_unproven_cells_separately() -> Result {
    let matrix = serde_json::json!({
        "summary":{"renderers":{"gpui":{"supported":1,"total":3}},"sourcePlatforms":{"GPUI":{},"Web":{}}},
        "modelProperties":[
            {"property":"a","sourceInputs":{"GPUI":["GPUI/x","GPUI/y"]},"renderers":{"gpui":{"supported":1,"total":2}}},
            {"property":"b","affectsGeometry":true,"renderers":{"gpui":{"supported":0,"total":0}}},
            {"property":"c","webResetOnly":true,"sourceInputs":{"Web":["all"]},"renderers":{"gpui":{"supported":0,"total":1}}}
        ],
        "styleGaps":[{"cssProperty":"gap","category":"conservative"}],
        "nonStyleCells":[]
    });
    let page = render(&matrix)?;
    assert_eq!(page, render(&matrix)?);
    for text in [
        "Generated by `cargo run --locked -p dui-check -- matrix`",
        "| Input GPUI | Input Web | gpui | GPUI viewer |",
        "| 2 | — | 1/2 | 1/2 |",
        "| — | reset only | 0/1 | 0/1 |",
        "Reset-only properties are `c`.",
        "| `gap` | conservative |",
        "- Consumed by dui-layout: 1",
        "- Paint only: 1",
        "- No proven gpui style cell and no geometry consumption: 1",
        "- Recorded by neither source: 0",
    ] {
        assert!(page.contains(text), "missing {text}");
    }
    assert!(!page.contains("| Canvas viewer |"));
    for (name, result) in [("a", "1/2"), ("b", "layout"), ("c", "0/1")] {
        assert!(
            page.lines()
                .any(|line| line.starts_with(&format!("| `{name}` |"))
                    && line.ends_with(&format!("| {result} |")))
        );
    }
    Ok(())
}

#[test]
fn assessment_table_distinguishes_zero_matches_from_missing_data() {
    let summary = serde_json::json!({"sourcePlatforms":{
        "A":{"unconvertedByReason":{"component":1},"unconverted":1,"separateRuleInputs":0},
        "B":{"unconvertedByReason":{"resource":2},"unconverted":2},
        "C":{}
    }});
    let sources = summary["sourcePlatforms"]
        .as_object()
        .expect("platforms")
        .keys()
        .collect::<Vec<_>>();
    let table = assessments(&summary, &sources);
    assert!(table.contains("| `component` | 1 | 0 | — | 1 |"));
    assert!(table.contains("| With separate rules (subset) | 0 | — | — | 0 |"));
}

#[test]
fn comparison_only_host_has_no_source_registry_counts() {
    let summary = serde_json::json!({
        "sourcePlatforms":{"iOS":{"registered":42}},
        "hostComparisons":{"byPlatform":{
          "Mac Catalyst attributed text":{"direct":0,"equivalent":20,"noVisibleEffect":0,"unequal":0},
          "iOS":{"direct":1,"equivalent":0,"noVisibleEffect":0,"unequal":0}
        }}
    });
    let sources = summary["sourcePlatforms"]
        .as_object()
        .expect("platforms")
        .keys()
        .collect::<Vec<_>>();
    let rows = source_rows(&summary, &sources);
    assert_eq!(rows.lines().count(), 2);
    assert!(rows.starts_with("| `iOS` | 42 |"));
    let host = rows.lines().nth(1).expect("comparison host");
    assert!(host.starts_with("| `Mac Catalyst attributed text` |"));
    assert_eq!(host.matches('—').count(), 11);
    assert!(host.ends_with("| 0 | 20 | 0 | 0 |"));
}
