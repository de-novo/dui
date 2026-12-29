//! Audit the original publications, including cells unrelated to Android.
use super::*;
const PIN: &str = "440c5c082a897726f3939678f0b8b7c77e5a1689";
const INSET: &str = "eb9a0dd600c21084486091d837a72ce567785a4f";
const BASE: &str = "45972090b38e49ba2fac0a9571fc28e776f18c67";
const COLUMN: &str = "rules/render/gpui.json";
const MATRIX: &str = "rules/support-matrix.v1.json";
const WEB: &str = "rules/render/web.json";
const PICTURES: &str = "adapters/render-gpui/fixtures/picture-verdicts.json";
const FINDINGS: &str = ".github/pr-evidence/android-lengths/findings.json";
fn git(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git").args(args).output()?;
    ensure!(
        output.status.success() && output.stdout.len() <= 32 * 1024 * 1024,
        "git {args:?} failed or exceeded limit"
    );
    Ok(output.stdout)
}

fn show(pin: &str, path: &str) -> Result<Vec<u8>> {
    git(&["show", &format!("{pin}:{path}")])
}

fn prior(pin: &str, path: &str) -> Result<V> {
    Ok(serde_json::from_slice(&show(pin, path)?)?)
}

fn historical() -> Result<()> {
    // The publication is immutable evidence. Execute its unmodified pinned audit
    // against the original six inputs, never a replacement from the live tree.
    let tmp = tempfile::tempdir()?;
    let audit = ".github/pr-evidence/compose-style-controls/registration/check.mjs";
    for file in [
        audit,
        LEDGER,
        COLUMN,
        MATRIX,
        ".github/pr-evidence/compose-style-controls/results/candidates.json",
        FINDINGS,
    ] {
        let path = tmp.path().join(file);
        fs::create_dir_all(path.parent().ok_or("missing parent")?)?;
        fs::write(path, show(PIN, file)?)?;
    }
    let dir = String::from_utf8(git(&["rev-parse", "--absolute-git-dir"])?)?;
    run(Command::new("node")
        .arg(audit)
        .current_dir(tmp.path())
        .env("GIT_DIR", dir.trim()))
}

fn gains(file: &str) -> Result<BTreeSet<String>> {
    let mut old = prior(PIN, file)?;
    let next = prior(INSET, file)?;
    let mut names = BTreeSet::new();
    for (i, r) in old["cells"]
        .as_array_mut()
        .ok_or("missing cells")?
        .iter_mut()
        .enumerate()
    {
        let cell = word(&r["cell"])?;
        let Some((property, form)) = cell.split_once('=') else {
            continue;
        };
        if !matches!(
            property,
            "style.textDecorationInsetStart" | "style.textDecorationInsetEnd"
        ) || form == "unresolved"
        {
            continue;
        }
        let current = &next["cells"][i];
        ensure!(
            r["status"] == "unsupported"
                && r["reason"] == "no-official-renderer-proof"
                && current["cell"] == cell
                && current["status"] == "supported",
            "invalid inset gain {cell}"
        );
        ensure!(
            names.insert(cell.replacen('=', "--", 1).replacen(':', "@", 1)),
            "duplicate inset {cell}"
        );
        *r = current.clone();
    }
    ensure!(old == next, "unrelated {file} changes");
    for side in ["Start", "End"] {
        ensure!(
            names
                .iter()
                .filter(|n| n.starts_with(&format!("style.textDecorationInset{side}--")))
                .count()
                == 37,
            "wrong {side} count"
        );
    }
    Ok(names)
}

fn controls(names: &BTreeSet<String>) -> Result<()> {
    let mut needed = BTreeSet::new();
    for n in names {
        for w in [390, 1440] {
            needed.insert(format!("{w}/{n}.json"));
        }
    }
    let text = fs::read_to_string(".github/pr-evidence/web-decoration-insets/measurements.tsv")?;
    ensure!(
        text.trim_end().lines().count() == 149,
        "wrong measurement count"
    );
    for line in text.trim_end().lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        ensure!(
            fields.len() == 14
                && needed.remove(&format!("{}/{}", fields[0], fields[1]))
                && fields[2] == "0"
                && fields[3] == "true",
            "unexpected inset measurement {line}"
        );
        for (i, n) in fields[4..].iter().enumerate() {
            let n = n.parse::<u64>()?;
            ensure!(
                n <= 9007199254740991 && n > if i >= 6 { 8 } else { 0 },
                "invalid inset effect"
            );
        }
    }
    ensure!(needed.is_empty(), "missing inset controls");
    Ok(())
}

fn change(row: &mut V, path: &str, by: i64) -> Result<()> {
    let n = row
        .pointer_mut(path)
        .ok_or_else(|| format!("missing {path}"))?;
    *n = json!(n.as_i64().ok_or("invalid count")? + by);
    Ok(())
}

fn property<'a>(matrix: &'a mut V, name: &str) -> Result<&'a mut V> {
    matrix["modelProperties"]
        .as_array_mut()
        .ok_or("missing properties")?
        .iter_mut()
        .find(|r| r["property"] == name)
        .ok_or_else(|| format!("missing {name}").into())
}

fn insets() -> Result<()> {
    ensure!(
        prior(INSET, LEDGER)? == prior(PIN, LEDGER)?,
        "unexpected ledger delta"
    );
    let names = gains(COLUMN)?;
    ensure!(
        gains(WEB)? == names && read(WEB)? == prior(INSET, WEB)?,
        "web gains changed"
    );
    let mut pictures = prior(PIN, PICTURES)?;
    for n in &names {
        ensure!(pictures["pictures"].get(n).is_none(), "duplicate picture");
        pictures["pictures"][n] = json!("equal");
    }
    ensure!(
        pictures == prior(INSET, PICTURES)? && pictures == read(PICTURES)?,
        "picture verdicts changed"
    );
    controls(&names)?;
    let mut before = prior(PIN, MATRIX)?;
    for side in ["Start", "End"] {
        let row = property(&mut before, &format!("textDecorationInset{side}"))?;
        for path in [
            "/gpuiExamples/chrome",
            "/renderers/web/supported",
            "/renderers/gpui/supported",
        ] {
            change(row, path, 37)?;
        }
        change(row, "/gpuiExamples/noOfficialProof", -37)?;
    }
    let sum = &mut before["summary"];
    for path in [
        "/gpuiChromeTestable/supported",
        "/gpuiChromeTestable/total",
        "/gpuiExamples/chrome",
        "/renderers/gpui/supported",
        "/renderers/web/supported",
    ] {
        change(sum, path, 74)?;
    }
    for path in [
        "/gpuiChromeTestable/noWebForm",
        "/gpuiExamples/noOfficialProof",
    ] {
        change(sum, path, -74)?;
    }
    change(sum, "/modelPropertiesWithoutRendererSupport", -2)?;
    ensure!(prior(INSET, MATRIX)? == before, "inset matrix changed");
    Ok(())
}

fn offsets() -> Result<()> {
    for file in ["scores.json", "direct.json"] {
        let path = format!("{ARCHIVE}/{file}");
        let selected = |v: V| -> Result<Vec<V>> {
            Ok(list(&v)?
                .iter()
                .filter(|r| {
                    matches!(
                        r["property"].as_str(),
                        Some("initialScrollOffsetX" | "initialScrollOffsetY")
                    )
                })
                .cloned()
                .collect())
        };
        let before = selected(prior(PIN, &path)?)?;
        ensure!(
            before.len() == 8 && before == selected(read(&path)?)?,
            "offsets changed {file}"
        );
    }
    let files = String::from_utf8(git(&[
        "ls-tree",
        "-r",
        "--name-only",
        PIN,
        "--",
        &format!("{ARCHIVE}/dui"),
    ])?)?;
    let paths: Vec<_> = files
        .lines()
        .filter(|p| p.contains("/scroll_initial_"))
        .collect();
    ensure!(paths.len() == 24, "expected 24 offset pictures");
    for path in paths {
        ensure!(fs::read(path)? == show(PIN, path)?, "changed {path}");
    }
    Ok(())
}

fn registration() -> Result<()> {
    let mut before = prior(BASE, LEDGER)?;
    let mut expected = prior(BASE, COLUMN)?;
    ensure!(
        before == prior(INSET, LEDGER)? && expected == prior(INSET, COLUMN)?,
        "unexpected base"
    );
    let mut findings = prior(PIN, FINDINGS)?;
    ensure!(
        findings.as_object().is_some_and(|m| m.len() == 22),
        "wrong offset count"
    );
    let rows = expected["cells"].as_array_mut().ok_or("missing cells")?;
    let template = rows
        .iter()
        .find(|r| r["cell"] == "style.initialScrollOffsetX=length:ch")
        .ok_or("missing template")?
        .clone();
    ensure!(template["status"] == "supported", "unsupported template");
    for unit in UNITS {
        let cell = format!("style.scrollEdgeEffectLength=length:{unit}");
        let finding = "same picture as the proven layout.fading_edge (light) with 24 dp";
        ensure!(
            !before["cells"]
                .as_object()
                .ok_or("missing cells")?
                .keys()
                .any(|k| k.ends_with(&format!(" {cell}"))),
            "already proven {cell}"
        );
        before["cells"][format!("android-lengths {cell}")] = json!(finding);
        findings[&cell] = json!(finding);
        let row = rows
            .iter_mut()
            .find(|r| r["cell"] == cell)
            .ok_or("missing cell")?;
        ensure!(
            row["status"] == "unsupported" && row["reason"] == "no-official-renderer-proof",
            "unexpected status {cell}"
        );
        *row = template.clone();
        row["cell"] = json!(cell);
        row["detail"] = json!(format!(
            "{}: {finding}, whose picture is equal to the host's",
            word(&before["hosts"]["android-lengths"]["source"])?
        ));
    }
    ensure!(
        findings == read(FINDINGS)? && before == read(LEDGER)? && expected == read(COLUMN)?,
        "unexpected registration changes"
    );
    Ok(())
}

fn coverage(matrix: &V, count: i64) -> Result<()> {
    let (mut supported, mut total, mut complete) = (0, 0, 0);
    for r in list(&matrix["modelProperties"])? {
        let gpui = &r["renderers"]["gpui"];
        let eligible = gpui["total"].as_i64().ok_or("total")?
            - r["gpuiExamples"]["unresolved"]
                .as_i64()
                .ok_or("unresolved")?;
        let n = gpui["supported"].as_i64().ok_or("supported")?;
        total += eligible;
        supported += n;
        complete += i64::from(n == eligible);
    }
    ensure!(
        (supported, total, complete) == (count, 8359, 370),
        "wrong coverage totals"
    );
    Ok(())
}

fn support() -> Result<()> {
    let mut expected = prior(BASE, MATRIX)?;
    let web = &expected["summary"]["sourcePlatforms"]["Web"];
    ensure!(
        web["linked"] == 610
            && web["dedicatedProperties"] == 332
            && expected["summary"]["hostComparisons"]
                == prior(INSET, MATRIX)?["summary"]["hostComparisons"],
        "unexpected attribution"
    );
    coverage(&expected, 7446)?;
    let row = property(&mut expected, "scrollEdgeEffectLength")?;
    for path in [
        "/gpuiExamples/nativeHost",
        "/renderers/gpui/supported",
        "/hostComparisons/Android/equivalent",
    ] {
        change(row, path, 10)?;
    }
    change(row, "/gpuiExamples/noOfficialProof", -10)?;
    let sum = &mut expected["summary"];
    for path in [
        "/gpuiExamples/nativeHost",
        "/sourcePlatforms/Android/gpuiExamples/nativeHost",
        "/renderers/gpui/supported",
        "/gpuiChromeTestable/supported",
        "/gpuiChromeTestable/total",
        "/hostComparisons/byPlatform/Android/equivalent",
        "/hostComparisons/distinctCells/equivalent",
        "/hostComparisons/raw/equivalent",
    ] {
        change(sum, path, 10)?;
    }
    for path in [
        "/gpuiExamples/noOfficialProof",
        "/sourcePlatforms/Android/gpuiExamples/noOfficialProof",
        "/gpuiChromeTestable/noWebForm",
    ] {
        change(sum, path, -10)?;
    }
    ensure!(expected == read(MATRIX)?, "unexpected matrix changes");
    coverage(&expected, 7456)
}

pub fn audit() -> Result<()> {
    historical()?;
    insets()?;
    offsets()?;
    registration()?;
    support()?;
    println!("10 fade equivalences added, all 22 offsets and unrelated rows preserved");
    Ok(())
}
