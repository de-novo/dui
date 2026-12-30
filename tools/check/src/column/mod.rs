//! Derive the GPUI column from web cells, picture comparisons and host evidence.
mod apple;
pub(crate) mod apple_controls;
pub(crate) mod apple_safe;
pub(crate) mod arrows;
mod catalyst;
mod compose;
mod docs;
mod ledger;
mod replicators;
pub(crate) mod shape_controls;
use crate::{Result, gpui_style, output};
pub(crate) use apple::FIXTURE as APPLE_METRICS;
pub(crate) use catalyst::{FIXTURE as CATALYST_METRICS, HOST as CATALYST_HOST};
pub(crate) use compose::FIXTURE as COMPOSE_METRICS;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    process::Command,
};
const COLUMN: &str = "rules/render/gpui.json";
const UNRESOLVED: &str = "an unresolved value is drawn as a labelled placeholder, so there is no value to compare with Chrome";
const NO_CHROME: &str = "Chrome cannot draw this value, so no picture of Chrome proves it; this says nothing about whether dui draws it";
const EQUALITY_ONLY: &str = "equality-only";
const NO_PROOF: &str = "no-official-renderer-proof";

#[derive(Deserialize)]
struct Verdicts {
    chrome: String,
    options: Vec<String>,
    pictures: BTreeMap<String, String>,
}
#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
struct Proofs {
    #[serde(deserialize_with = "ledger::unique")]
    hosts: BTreeMap<String, Host>,
    #[serde(deserialize_with = "ledger::unique")]
    cells: BTreeMap<String, String>,
    #[serde(
        default,
        deserialize_with = "ledger::series",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    series: Series,
}

/// Optional required comparisons across all scales of a host. A passing
/// example remains a raw observation even when another control fails.
pub(crate) type Series = BTreeMap<String, BTreeMap<String, String>>;

pub(crate) fn incomplete_series(series: &Series, host: &str, cell: &str) -> Option<String> {
    let rows = series.get(&format!("{host} {cell}"))?;
    let passed = rows.values().filter(|outcome| *outcome == "equal").count();
    (passed < rows.len()).then(|| format!("{passed}/{} required comparisons equal", rows.len()))
}

impl Proofs {
    fn validate_series(&self) -> Result {
        for (key, rows) in &self.series {
            let (host, cell) = key
                .split_once(' ')
                .ok_or_else(|| format!("invalid comparison series {key}"))?;
            if rows.is_empty()
                || !self.hosts.iter().any(|(variant, entry)| {
                    entry.host == host && self.cells.contains_key(&format!("{variant} {cell}"))
                })
            {
                return Err(format!("empty or unknown comparison series {key}").into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Host {
    host: String,
    source: String,
    options: Vec<String>,
}
#[derive(Serialize)]
struct Row<'a> {
    cell: &'a str,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mapping: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}
fn unsupported<'a>(cell: &'a str, reason: &'static str, detail: impl Into<String>) -> Row<'a> {
    Row {
        cell,
        status: "unsupported",
        mapping: None,
        fixture: None,
        check: None,
        reason: Some(reason),
        detail: Some(detail.into()),
    }
}
const LEDGER: &str = "adapters/render-gpui/fixtures/platform-verdicts.json";

fn register(proofs: &mut Proofs, write: bool, platform: gpui_style::Platform) -> Result {
    let host = gpui_style::HOST;
    let row = Host {
        host: host.into(),
        source: platform.source(),
        options: vec![],
    };
    let key = format!("{host} {}", gpui_style::CELL);
    let prefix = format!("{host} ");
    if proofs
        .cells
        .keys()
        .any(|name| name.starts_with(&prefix) && name != &key)
        || proofs
            .hosts
            .iter()
            .any(|(name, h)| name != host && h.host == host)
    {
        return Err("unverified GPUI Style claim in host ledger".into());
    }
    if write {
        proofs.hosts.insert(host.into(), row);
        proofs.cells.insert(key, gpui_style::FINDING.into());
    } else if proofs.hosts.get(host) != Some(&row)
        || proofs.cells.get(&key).map(String::as_str) != Some(gpui_style::FINDING)
    {
        return Err("missing or stale GPUI Style ledger entry".into());
    }
    Ok(())
}

fn verified_proofs(write: bool) -> Result<Proofs> {
    let platform = gpui_style::check()?;
    let mut proofs: Proofs = serde_json::from_slice(&fs::read(LEDGER)?)?;
    register(&mut proofs, write, platform)?;
    validate_proofs(&proofs)?;
    Ok(proofs)
}

fn validate_proofs(proofs: &Proofs) -> Result {
    proofs.validate_series()?;
    replicators::verify(proofs)?;
    let web = serde_json::from_slice(&fs::read("rules/render/web.json")?)?;
    apple::verify(proofs, &web)?;
    arrows::verify(proofs, &web)?;
    apple_controls::verify(proofs)?;
    shape_controls::verify(proofs, &web)?;
    apple_safe::verify(proofs)?;
    catalyst::verify(proofs, &web)?;
    compose::verify(proofs, &web)
}

pub(crate) fn style_ledger(write: bool) -> Result {
    let proofs = verified_proofs(write)?;
    if write {
        fs::write(
            LEDGER,
            format!("{}\n", serde_json::to_string_pretty(&proofs)?),
        )?;
    }
    Ok(())
}

fn from_host<'a>(cell: &'a str, proofs: &Proofs) -> Row<'a> {
    let mut notes = vec![];
    for (key, host) in &proofs.hosts {
        let Some(finding) = proofs.cells.get(&format!("{key} {cell}")) else {
            continue;
        };
        if let Some(summary) = incomplete_series(&proofs.series, &host.host, cell) {
            notes.push(format!("{key} host: {finding} ({summary})"));
            continue;
        }
        let (picture, detail) = if let Some(picture) = finding.strip_prefix("shown in ") {
            (
                picture,
                format!(
                    "{}: dui's picture of {picture} is equal to the host's, and drawing it without the value changes it",
                    host.source
                ),
            )
        } else if let Some(same) = finding.strip_prefix("same picture as the proven ") {
            (
                same.split(" with ").next().unwrap_or(same),
                format!(
                    "{}: {finding}, whose picture is equal to the host's",
                    host.source
                ),
            )
        } else {
            if !finding.is_empty() {
                notes.push(format!("{key} host: {finding}"))
            }
            continue;
        };
        if key == gpui_style::HOST {
            return Row {
                cell,
                status: "supported",
                mapping: Some(
                    "GPUI Style paints the frame border above its child and below the later sibling"
                        .into(),
                ),
                fixture: Some(gpui_style::FIXTURE.into()),
                check: Some("cargo run --locked --quiet -p dui-check -- gpui-style".into()),
                reason: None,
                detail: Some(detail),
            };
        }
        if shape_controls::HOSTS.contains(&key.as_str()) {
            return shape_controls::comparison(key, cell, detail);
        }
        if apple_controls::HOSTS.contains(&key.as_str()) {
            return apple_controls::comparison(key, cell, detail);
        }
        if apple_safe::HOSTS.contains(&key.as_str()) {
            return apple_safe::comparison(key, cell, detail);
        }
        if key == arrows::HOST {
            return Row {
                cell,
                status: "supported",
                mapping: Some("Directly set signed offset of the application's triangle in a detached custom UIKit Background on Mac Catalyst".into()),
                fixture: Some(arrows::FIXTURE.into()),
                check: Some("cargo run --locked --quiet -p dui-check -- custom-arrows".into()),
                reason: None,
                detail: Some(detail),
            };
        }
        let mut command = vec![
            "cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host",
            &host.host,
        ];
        command.extend(host.options.iter().map(String::as_str));
        // The Android XML checker accepts only the entire capture set.
        if host.host != "android-lengths" {
            command.extend(["--filter", picture.split(' ').next().unwrap_or(picture)]);
        }
        return Row {
            cell,
            status: "supported",
            mapping: Some(format!(
                "dui paints the cell's model as the {} host's toolkit draws it",
                host.host
            )),
            fixture: Some(if key == apple::KEY {
                APPLE_METRICS.into()
            } else if key == catalyst::KEY {
                CATALYST_METRICS.into()
            } else if key == compose::KEY {
                COMPOSE_METRICS.into()
            } else {
                format!("rules/controls/measured/{}.v1.json", host.host)
            }),
            check: Some(command.join(" ")),
            reason: None,
            detail: Some(detail),
        };
    }
    if notes.is_empty() {
        notes.push("no host picture uses it".into())
    }
    unsupported(cell, NO_PROOF, format!("{NO_CHROME}; {}", notes.join("; ")))
}
// A generated check is a shell command. Keep a multi-word CSS value
// in one filename when the command is pasted into a terminal.
fn picture_filter(name: &str) -> String {
    let file = format!("{name}.json");
    if file
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"@._=-".contains(&b))
    {
        file
    } else {
        format!("'{}'", file.replace('\'', "'\\''"))
    }
}

fn text<'a>(row: &'a Value, key: &str) -> Result<&'a str> {
    Ok(row[key]
        .as_str()
        .ok_or_else(|| format!("{}: no {key}", row["cell"]))?)
}

fn derive<'a>(cell: &'a str, web: &Value, verdicts: &Verdicts, proofs: &Proofs) -> Result<Row<'a>> {
    if cell.ends_with("=unresolved") {
        return Ok(unsupported(cell, "placeholder-only", UNRESOLVED));
    }
    if web["status"] != "supported" {
        return Ok(match web["reason"].as_str().unwrap_or_default() {
            NO_PROOF => from_host(cell, proofs),
            "not-implemented" => unsupported(
                cell,
                NO_PROOF,
                "the web renderer does not draw this value yet, so Chrome gives no picture to compare",
            ),
            "assertion-failed" => unsupported(
                cell,
                NO_PROOF,
                "the web renderer's picture of this value differs from Chrome's own drawing, so Chrome's picture of the model proves nothing",
            ),
            "placeholder-only" => unsupported(cell, "placeholder-only", UNRESOLVED),
            // A host picture must not hide a picture that differs from Chrome's.
            "picture-check-failed" => {
                unsupported(cell, "picture-check-failed", text(web, "detail")?)
            }
            EQUALITY_ONLY => {
                let native = from_host(cell, proofs);
                if native.status == "supported" {
                    native
                } else {
                    Row {
                        status: "unverified",
                        ..unsupported(cell, EQUALITY_ONLY, text(web, "detail")?)
                    }
                }
            }
            reason => return Err(format!("{cell}: no words for the web reason {reason}").into()),
        });
    }
    let name = cell.replace('=', "--").replace(':', "@");
    let verdict = verdicts
        .pictures
        .get(&name)
        .ok_or_else(|| format!("no picture verdict for {cell}; run the comparison"))?;
    if verdict == "equal" {
        // A second proof does not move a native cell into the Chrome count.
        // Require the Web verdict first so a missing or failed comparison
        // cannot be hidden by a successful host picture.
        let native = from_host(cell, proofs);
        if native.status == "supported" {
            return Ok(native);
        }
        return Ok(Row {
            cell,
            status: "supported",
            mapping: Some(
                "dui paints the cell's model as Chrome paints it through the web renderer".into(),
            ),
            fixture: web["fixture"].as_str().map(str::to_owned),
            check: Some(format!(
                "cargo run --locked -q -p dui-check --example gpui-pictures -- {} --filter {}",
                verdicts.options.join(" "),
                picture_filter(&name)
            )),
            reason: None,
            detail: None,
        });
    }
    if verdict.starts_with("not drawn by Chrome") {
        return Ok(unsupported(
            cell,
            NO_PROOF,
            format!("Chrome cannot draw this model ({verdict})"),
        ));
    }
    if let Some(reason) = verdict.strip_prefix("no picture: ") {
        return Ok(unsupported(
            cell,
            "assertion-failed",
            format!("dui draws no picture of this model: {reason}"),
        ));
    }
    let reports = verdict
        .strip_prefix("differs")
        .filter(|s| s.starts_with("; "))
        .unwrap_or_default();
    Ok(unsupported(
        cell,
        "assertion-failed",
        format!("dui's picture of this model differs from Chrome's{reports}"),
    ))
}

fn write(rows: &[Row<'_>], verdicts: &Verdicts) -> Result {
    #[derive(Serialize)]
    struct Renderer {
        name: &'static str,
        version: &'static str,
        environment: String,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Column<'a> {
        schema_version: u32,
        platform: &'static str,
        renderer: Renderer,
        source_model_commit: String,
        cells: &'a [Row<'a>],
    }
    let commit = output(Command::new("git").args([
        "log",
        "-1",
        "--format=%H",
        "--",
        "schemas/source-model.v1.schema.json",
        "crates/dui-core/src/source_model",
    ]))
    .unwrap_or_default();
    let commit = if commit.trim().len() == 40 {
        commit
    } else {
        output(Command::new("git").args(["rev-parse", "HEAD"]))?
    };
    let renderer = Renderer {
        name: "GPUI (zed-industries/zed crates.io gpui)",
        version: "gpui 0.3.0; zed source revision 531fd5df2f7fb9c6f8406f885c5254dfa5755ba9",
        environment: format!(
            "macOS 26.5.2 (25F84), Xcode 26.6 (17F113), Apple M1 Pro Metal 4, rustc 1.100.1, cargo 1.100.1; font scale fixture input, default 1.0; pictures drawn without a window by tools/draw-models and compared with {} drawing the same models through the web renderer, {}; values Chrome cannot draw are compared with the pictures of the platform hosts in fixtures/platform-verdicts.json",
            verdicts.chrome,
            verdicts.options.join(" ")
        ),
    };
    let column = Column {
        schema_version: 1,
        platform: "gpui",
        renderer,
        source_model_commit: commit.trim().to_owned(),
        cells: rows,
    };
    fs::write(
        COLUMN,
        format!("{}\n", serde_json::to_string_pretty(&column)?),
    )?;
    Ok(())
}

fn validate(rows: &[Row<'_>]) -> Result {
    let column: Value = serde_json::from_slice(&fs::read(COLUMN)?)?;
    crate::schema::validate("rules/render/schema.json", &column)?;
    if column["platform"] != "gpui" {
        return Err(format!("expected platform gpui, got {}", column["platform"]).into());
    }
    let mut actual = BTreeMap::new();
    for entry in column["cells"].as_array().ok_or("missing cells")? {
        let id = entry["cell"].as_str().ok_or("missing cell id")?;
        if actual.insert(id, entry).is_some() {
            return Err(format!("cell inventory mismatch: duplicate {id}").into());
        }
    }
    let mut stale = vec![];
    for row in rows {
        let entry = actual
            .remove(row.cell)
            .ok_or_else(|| format!("cell inventory mismatch: missing {}", row.cell))?;
        if *entry != serde_json::to_value(row)? {
            stale.push(row.cell)
        }
    }
    if let Some(extra) = actual.keys().next() {
        return Err(format!("cell inventory mismatch: extra {extra}").into());
    }
    if let Some(first) = stale.first() {
        return Err(format!(
            "{} rows differ from the picture verdicts; run npm run generate:column, e.g. {first}",
            stale.len()
        )
        .into());
    }
    Ok(())
}

fn verdicts() -> Result<Verdicts> {
    Ok(serde_json::from_slice(&fs::read(
        "adapters/render-gpui/fixtures/picture-verdicts.json",
    )?)?)
}

fn inventory(web: &Value) -> Result<Vec<(&str, &Value)>> {
    let mut seen = BTreeSet::new();
    let mut items = vec![];
    for entry in web["cells"].as_array().ok_or("missing web cells")? {
        let cell = entry["cell"].as_str().ok_or("missing cell id")?;
        if !seen.insert(cell) {
            return Err(format!("duplicate cells: {cell}").into());
        }
        items.push((cell, entry));
    }
    Ok(items)
}

pub fn run(write_column: bool, list: bool) -> Result {
    let web: Value = serde_json::from_slice(&fs::read("rules/render/web.json")?)?;
    let items = inventory(&web)?;
    if list {
        #[derive(Serialize)]
        struct Inventory<'a> {
            count: usize,
            cells: Vec<&'a str>,
        }
        let cells = items.iter().map(|(name, _)| *name).collect::<Vec<_>>();
        println!(
            "{}",
            serde_json::to_string_pretty(&Inventory {
                count: cells.len(),
                cells
            })?
        );
        return Ok(());
    }
    let proofs = verified_proofs(false)?;
    let verdicts = verdicts()?;
    let mut rows = vec![];
    for (cell, entry) in items {
        rows.push(derive(cell, entry, &verdicts, &proofs)?);
    }
    if write_column {
        write(&rows, &verdicts)?
    } else {
        validate(&rows)?
    }
    let count = |status| rows.iter().filter(|r| r.status == status).count();
    println!(
        "render column ok: {} cells, {} supported, {} unsupported, {} unverified",
        rows.len(),
        count("supported"),
        count("unsupported"),
        count("unverified")
    );
    Ok(())
}

pub use docs::update;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn android_length_commands_replay_the_whole_sdk_set() -> Result {
        let proofs: Proofs = serde_json::from_str(
            r#"{
            "hosts":{"android-lengths":{"host":"android-lengths","source":"SDK","options":["--metric-lengths"]}},
            "cells":{"android-lengths style.initialScrollOffsetX=length:ch":"same picture as the proven layout.scroll_initial_x (light) with 27 dp"}
        }"#,
        )?;
        let row = from_host("style.initialScrollOffsetX=length:ch", &proofs);
        assert_eq!(
            row.check.as_deref(),
            Some(
                "cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host android-lengths --metric-lengths"
            )
        );
        Ok(())
    }

    #[test]
    fn a_required_series_needs_every_control_and_a_visible_effect() -> Result {
        let cell = "style.scrollEdgeLine=start end";
        let mut proofs: Proofs = serde_json::from_value(json!({
            "hosts":{"android@2x":{"host":"android","source":"SDK","options":[]}},
            "cells":{"android@2x style.scrollEdgeLine=start end":"shown in narrow"},
            "series":{"android style.scrollEdgeLine=start end":{"narrow":"equal","wide":"near"}}
        }))?;
        proofs.validate_series()?;
        let row = from_host(cell, &proofs);
        assert_eq!(row.status, "unsupported");
        assert!(
            row.detail
                .is_some_and(|s| s.contains("1/2 required comparisons equal"))
        );
        let key = "android style.scrollEdgeLine=start end";
        proofs
            .series
            .get_mut(key)
            .expect("series")
            .insert("wide".into(), "equal".into());
        assert_eq!(from_host(cell, &proofs).status, "supported");
        proofs.cells.insert(
            format!("android@2x {cell}"),
            "no visible effect in narrow".into(),
        );
        assert_eq!(from_host(cell, &proofs).status, "unsupported");
        proofs.series.get_mut(key).expect("series").clear();
        assert!(proofs.validate_series().is_err());
        Ok(())
    }

    #[test]
    fn picture_commands_keep_multiword_values_together() -> Result {
        let verdicts = Verdicts {
            chrome: "chrome".into(),
            options: vec!["--line-height".into(), "24".into()],
            pictures: BTreeMap::from([("style.display--block math".into(), "equal".into())]),
        };
        let row = derive(
            "style.display=block math",
            &json!({"status":"supported", "fixture":"demo"}),
            &verdicts,
            &Proofs::default(),
        )?;
        assert_eq!(
            row.check.as_deref(),
            Some(
                "cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --filter 'style.display--block math.json'"
            )
        );
        assert_eq!(picture_filter("a'b"), r"'a'\''b.json'");
        Ok(())
    }

    #[test]
    fn only_a_host_proves_a_cell_whose_picture_shows_no_effect() -> Result {
        let cell = "style.a=b";
        let verdicts = Verdicts {
            chrome: "chrome".into(),
            options: Vec::new(),
            pictures: BTreeMap::from([("style.a--b".into(), "equal".into())]),
        };
        let host: Proofs = serde_json::from_value(json!({
            "hosts":{"uikit":{"host":"uikit","source":"SDK","options":[]}},
            "cells":{"uikit style.a=b":"shown in label"}
        }))?;
        let web = |reason: &str| json!({"status":"any","reason":reason,"detail":"why"});
        let row = |reason: &str, proofs: &Proofs| -> Result<_> {
            let web = web(reason);
            let row = derive(cell, &web, &verdicts, proofs)?;
            Ok((row.status, row.reason))
        };
        let none = Proofs::default();
        let unverified = ("unverified", Some(EQUALITY_ONLY));
        assert_eq!(row(EQUALITY_ONLY, &none)?, unverified);
        assert_eq!(row(EQUALITY_ONLY, &host)?, ("supported", None));
        let failed = ("unsupported", Some("picture-check-failed"));
        assert_eq!(row("picture-check-failed", &none)?, failed);
        assert_eq!(row("picture-check-failed", &host)?, failed);
        Ok(())
    }

    #[test]
    fn supported_requires_an_equal_picture() -> Result {
        let mut verdicts = Verdicts {
            chrome: "chrome".into(),
            options: vec!["--line-height".into(), "24".into()],
            pictures: BTreeMap::new(),
        };
        let proofs = Proofs::default();
        let web = json!({"status":"supported","fixture":"demo"});
        let cell = "style.color:hover=red";
        assert!(derive(cell, &web, &verdicts, &proofs).is_err());
        let id = "style.color@hover--red";
        verdicts.pictures.insert(id.into(), "equal".into());
        let row = derive(cell, &web, &verdicts, &proofs)?;
        assert_eq!(row.status, "supported");
        assert_eq!(row.fixture.as_deref(), Some("demo"));
        assert_eq!(
            row.check.as_deref(),
            Some(
                "cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --filter style.color@hover--red.json"
            )
        );
        verdicts
            .pictures
            .insert(id.into(), "differs; dui reports: color: odd".into());
        let row = derive(cell, &web, &verdicts, &proofs)?;
        assert_eq!(row.reason, Some("assertion-failed"));
        assert!(
            row.detail
                .is_some_and(|s| s.ends_with("differs from Chrome's; dui reports: color: odd"))
        );
        assert_eq!(
            derive("style.a=unresolved", &Value::Null, &verdicts, &proofs)?.reason,
            Some("placeholder-only")
        );
        Ok(())
    }

    #[test]
    fn a_second_picture_keeps_the_native_proof_and_requires_both_checks() -> Result {
        let proofs: Proofs = serde_json::from_value(json!({
            "hosts":{"compose":{"host":"compose","source":"Compose","options":[]}},
            "cells":{"compose style.fontSynthesisStyle=none":"shown in style.synthesis (dark)"}
        }))?;
        let mut verdicts = Verdicts {
            chrome: "chrome".into(),
            options: vec![],
            pictures: BTreeMap::new(),
        };
        let web = json!({"status":"supported","fixture":"web"});
        let cell = "style.fontSynthesisStyle=none";
        let id = "style.fontSynthesisStyle--none";
        assert!(derive(cell, &web, &verdicts, &proofs).is_err());
        verdicts.pictures.insert(id.into(), "equal".into());
        let row = derive(cell, &web, &verdicts, &proofs)?;
        assert_eq!(
            serde_json::to_value(row)?,
            serde_json::to_value(from_host(cell, &proofs))?
        );
        verdicts.pictures.insert(id.into(), "differs".into());
        assert_eq!(
            derive(cell, &web, &verdicts, &proofs)?.reason,
            Some("assertion-failed")
        );
        Ok(())
    }

    #[test]
    fn host_must_show_the_value() -> Result {
        let proofs: Proofs = serde_json::from_value(json!({
            "hosts":{
                "gtk":{"host":"gtk","source":"GTK 4","options":[]},
                "android":{"host":"android","source":"Android 17","options":[]}
            },
            "cells":{
                "gtk style.a=x":"shown in icon (dark)",
                "android style.a=x":"no visible effect in badge (dark)",
                "android style.b=x":"no visible effect in badge (dark)",
                "gtk style.d=x":"shown in icon (dark)",
                "android style.d=x":"same picture as the proven other (dark) with 2 px"
            }
        }))?;
        let web = json!({"status":"unsupported","reason":NO_PROOF});
        let verdicts = Verdicts {
            chrome: String::new(),
            options: vec![],
            pictures: BTreeMap::new(),
        };
        let row = derive("style.a=x", &web, &verdicts, &proofs)?;
        assert_eq!(row.status, "supported");
        assert_eq!(
            row.fixture.as_deref(),
            Some("rules/controls/measured/gtk.v1.json")
        );
        assert!(
            row.check
                .is_some_and(|s| s.ends_with("--host gtk --filter icon"))
        );
        // When multiple hosts prove a value, use the first in host name order.
        assert!(
            from_host("style.d=x", &proofs)
                .check
                .is_some_and(|s| s.ends_with("--host android --filter other"))
        );
        let missing = from_host("style.b=x", &proofs);
        assert_eq!(missing.reason, Some(NO_PROOF));
        assert!(
            missing
                .detail
                .is_some_and(|s| s.ends_with("; android host: no visible effect in badge (dark)"))
        );
        assert!(
            from_host("style.c=x", &proofs)
                .detail
                .is_some_and(|s| s.ends_with("; no host picture uses it"))
        );
        Ok(())
    }

    #[test]
    fn gpui_style_records_only_the_verified_order_cell() -> Result {
        let mut proofs = Proofs::default();
        assert!(register(&mut proofs, false, gpui_style::Platform::Linux).is_err());
        register(&mut proofs, true, gpui_style::Platform::Linux)?;
        assert!(register(&mut proofs, false, gpui_style::Platform::MacOS).is_err());
        register(&mut proofs, false, gpui_style::Platform::Linux)?;
        let web = serde_json::json!({"status":"unsupported","reason":NO_PROOF});
        let verdicts = Verdicts {
            chrome: String::new(),
            options: vec![],
            pictures: BTreeMap::new(),
        };
        let row = derive(gpui_style::CELL, &web, &verdicts, &proofs)?;
        assert_eq!(row.status, "supported");
        assert!(row.check.is_some_and(|s| s.ends_with("-- gpui-style")));
        assert_eq!(row.fixture.as_deref(), Some(gpui_style::FIXTURE));
        let extra = "style.opacity=number";
        assert_eq!(from_host(extra, &proofs).status, "unsupported");
        proofs.cells.insert(
            format!("{} {extra}", gpui_style::HOST),
            gpui_style::FINDING.into(),
        );
        assert!(register(&mut proofs, false, gpui_style::Platform::Linux).is_err());
        Ok(())
    }
}
