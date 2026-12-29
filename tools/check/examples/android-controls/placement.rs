use super::*;
mod audit;
pub mod controls;
#[cfg(test)]
mod tests;
use controls::{Case, cases, resources};

pub fn run(mode: &str, dir: &Path, renderer: &Renderer) -> Result<()> {
    match mode {
        "placement-compare" => compare(dir, renderer),
        "placement-regression" => audit::regression(dir),
        "placement-audit" => {
            let rows = read(dir.join("results.json"))?;
            let groups = audit::inventory(list(&rows)?)?;
            println!(
                "{} independent groups {} exact windows",
                groups.iter().filter(|g| g.rejected.is_empty()).count(),
                groups.iter().map(|g| g.exact).sum::<usize>()
            );
            for group in groups {
                if !group.rejected.is_empty() {
                    println!("{} {}", group.id, group.rejected.join(", "));
                }
            }
            Ok(())
        }
        _ => Err(
            "expected placement-host, placement-compare, placement-audit or placement-regression"
                .into(),
        ),
    }
}
fn problems(node: &V, issues: &mut Vec<V>) -> Result<()> {
    if let Some(open) = node.get("unresolvedStyle") {
        issues.extend_from_slice(list(open)?);
    }
    for child in list(&node["children"])? {
        problems(child, issues)?;
    }
    Ok(())
}
struct Converted {
    inputs: Inputs,
    hashes: BTreeMap<String, String>,
    missing: BTreeSet<String>,
}
fn convert_all(res: &Path, cases: &[Case]) -> Result<Converted> {
    let mut resources = resources(cases)?;
    let mut calls = vec![json!([
        "scripts/platforms/android-app.mjs#appResources",
        [res.canonicalize()?]
    ])];
    for (id, xml) in &resources.drawables {
        ensure!(
            fs::read_to_string(res.join(format!("drawable/{id}.xml")))? == *xml,
            "changed bitmap {id}"
        );
        calls.push(json!(["invoke",[{"$reply":[0]},format!("@drawable/{id}")]]));
    }
    let replies = batch(&calls)?;
    let mut missing = BTreeSet::new();
    for ((id, _), reply) in resources.drawables.iter().zip(&replies[1..]) {
        let resolved: V = serde_json::from_str(reply.get())?;
        if resolved.is_null()
            || resolved["$undefined"] == true
            || resolved == false
            || resolved == ""
            || resolved == 0
        {
            missing.insert(id.clone());
        }
    }
    for (name, xml) in &resources.layouts {
        if missing.contains(name) {
            ensure!(
                fs::read_to_string(res.join(format!("layout/{name}.xml")))? == *xml,
                "changed layout {name}"
            );
        }
    }
    resources
        .layouts
        .retain(|(name, _)| !missing.contains(name));
    let (inputs, hashes) = convert_with_hashes(res, &resources, None)?;
    Ok(Converted {
        inputs,
        hashes,
        missing,
    })
}
fn counts(data: &Converted, c: &Case, screen: Screen, sdk: &Path, out: &Path) -> Result<V> {
    let files = PHASES.map(|p| c.name(p));
    let images = files
        .iter()
        .map(|f| image(sdk, f))
        .collect::<Result<Vec<_>>>()?;
    for img in &images {
        img.screen(screen)?;
    }
    let change = [
        images[0].diff(&images[1])?,
        images[0].diff(&images[2])?,
        images[1].diff(&images[2])?,
    ];
    let mut all = vec![];
    for (i, name) in files.iter().enumerate() {
        if data.missing.contains(name) {
            all.push(json!({"error":"bitmap XML drawable is not resolved by the application resource reader"}));
            continue;
        }
        let r = report(out, name)?;
        ensure!(
            r.get("error").is_none()
                && !list(&r["boxes"])?.is_empty()
                && r["fontUnits"].is_object(),
            "incomplete {name}"
        );
        let mut issues = vec![];
        problems(&data.inputs[name].0["node"], &mut issues)?;
        for k in ["open", "unrenderable", "unresolved"] {
            issues.extend_from_slice(list(&r[k])?);
        }
        let actual = image(out, name)?;
        all.push(
            json!({"diff":actual.diff(&images[i])?,"wrong":actual.diff(&images[usize::from(i==0)])?,
"issues":issues,"model":data.hashes[name],"rgba":hash(&actual.pixels)}),
        );
    }
    let digests: Vec<_> = images.iter().map(|img| hash(&img.pixels)).collect();
    Ok(json!({"key":key(screen),"id":c.id,"change":change,"all":all,"sdk":digests}))
}
fn compare(dir: &Path, renderer: &Renderer) -> Result<()> {
    let cases = cases()?;
    let data = convert_all(&dir.join("res"), &cases)?;
    let mut rows = vec![];
    for screen in WINDOWS {
        let sdk = dir.join("sdk").join(key(screen));
        let out = dir.join("dui").join(key(screen));
        let docs = data
            .inputs
            .keys()
            .map(|name| Ok((name.clone(), model(&data.inputs, name, screen)?)))
            .collect::<Result<Docs>>()?;
        renderer.draw(&out, screen, &docs)?;
        for c in &cases {
            rows.push(counts(&data, c, screen, &sdk, &out)?);
        }
        println!("{} {} models compared", key(screen), docs.len());
    }
    wire::write(&dir.join("results.json"), &rows, false)
}
