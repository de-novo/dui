//! Lengths of Compose written in other units, proven by a whole replay of archived pictures.
//! The archive (`.github/pr-evidence/compose-style-controls`) keeps the host's facts and
//! pictures and the replay that draws each rewritten length. Only an unfiltered run may write
//! proofs. No application or renderer reads any of this.
use super::{
    Result,
    args::Options,
    json::{Json, obj, read},
    lengths::{draw_tool, fresh, given, path, proofs},
    native::{Native, call, reply},
    order::by_units,
    proofs::{read_proofs, write_host_proofs, write_series},
    run::Run,
};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, ffi::OsString, fs, path::Path, process::Command};

const HOME: &str = ".github/pr-evidence/compose-style-controls";
const HOST: &str = "compose-styles";
const VARIANT: &str = "compose-styles@metrics";
const PICTURES: &str = ".github/pr-evidence/compose-style-controls/native/pictures";
const MEASURED: &str = "rules/controls/measured/compose-styles.v1.json";
const SCREENS: [(usize, usize); 2] = [(390, 844), (1440, 920)];
/// The fields of a replay that must be those of the archived one. The set of cells that no host
/// proves yet changes with every publication; what was measured does not.
const MEASUREMENTS: [&str; 4] = ["cells", "scores", "rows", "failures"];

fn require(is_so: bool, what: impl Into<String>) -> Result<()> {
    if is_so {
        Ok(())
    } else {
        Err(what.into().into())
    }
}

fn views() -> impl Iterator<Item = (usize, usize, usize)> {
    SCREENS
        .into_iter()
        .flat_map(|(width, height)| [1, 2].map(|scale| (width, height, scale)))
}

fn view_name((width, height, scale): (usize, usize, usize)) -> String {
    format!("{width}x{height}@{scale}x")
}

/// What the archive says, checked against the bytes it was published with.
pub struct Archive {
    entry: Json,
    /// The host's cases of each cell: the value, another amount of it, and none.
    pub names: Json,
    pub replay: Json,
    pub verdicts: String,
    web: Json,
}

fn pinned(repo: &Path, file: &str, hash: &str) -> Result<String> {
    let bytes = fs::read(repo.join(HOME).join(file))?;
    let own = format!("{:x}", Sha256::digest(&bytes));
    require(own == hash, format!("changed Compose evidence {file}"))?;
    Ok(String::from_utf8(bytes)?)
}

/// What the cells of a replay prove, and the comparisons that each proof needs.
#[derive(Debug, PartialEq)]
pub struct Proof {
    pub findings: Vec<(String, String)>,
    pub series: Vec<(String, Json)>,
}

/// Both marker clamps choose each of their three operands at each of the two amounts that the
/// host measured. `clamps` is no part of the archived replay, so nothing else checks it.
fn check_clamps(report: &Json) -> Result<()> {
    let clamps = report["clamps"].items();
    require(clamps.len() == 8, "expected eight clamps")?;
    for (width, height, scale) in views() {
        for property in ["listMarkerGap", "listMarkerSize"] {
            let is_own = |row: &&Json| {
                row["width"].num() == Some(width as f64)
                    && row["height"].num() == Some(height as f64)
                    && row["scale"].num() == Some(scale as f64)
                    && row["property"].is(property)
            };
            let mut own = clamps.iter().filter(is_own);
            let (Some(clamp), None) = (own.next(), own.next()) else {
                return Err(format!("{property}: expected one clamp of each view").into());
            };
            let mut scores = report["scores"].items().iter().filter(is_own);
            let score = scores
                .find(|row| row["series"].is("device"))
                .ok_or("no score")?;
            let wrong = clamp["wrongDoseMarks"].num().ok_or("no wrong amount")?;
            require(
                wrong > 8.0 && score["changes"][0].num() == Some(wrong),
                "the wrong amount shows no other picture",
            )?;
            let trials = clamp["trials"].items();
            require(trials.len() == 6, "expected six trials")?;
            for px in [5.0, 10.0] {
                for branch in ["low", "middle", "high"] {
                    check_trial(trials, property, branch, px)?;
                }
            }
        }
    }
    Ok(())
}

fn check_trial(trials: &[Json], property: &str, branch: &str, px: f64) -> Result<()> {
    let is_own = |row: &&Json| row["px"].num() == Some(px) && row["branch"].is(branch);
    let mut own = trials.iter().filter(is_own);
    let (Some(trial), None) = (own.next(), own.next()) else {
        return Err(format!("{branch}: expected one trial").into());
    };
    let operands = trial["operands"].items();
    let numbers: Vec<f64> = operands.iter().filter_map(Json::num).collect();
    let (&[least, preferred, most], 3) = (&numbers[..], operands.len()) else {
        return Err("expected three operands".into());
    };
    let (is_branch, chosen) = match branch {
        "low" => (preferred < least, least),
        "middle" => (least < preferred && preferred < most, preferred),
        _ => (most < preferred, most),
    };
    require(
        least < most && is_branch && chosen == px,
        "another operand is chosen",
    )?;
    let width = if property == "listMarkerGap" { 5.0 } else { px };
    let marker = Json::from([23.0 - px, width].map(Json::from).to_vec());
    require(trial["marker"] == marker, "the marker stands elsewhere")
}

impl Archive {
    pub fn open(repo: &Path) -> Result<Self> {
        let names = pinned(
            repo,
            "results/candidates.json",
            "a25fb170b13f780c01ef35661240be57c78d3591003a30fe16840bea9f39ebb5",
        )?;
        let replay = pinned(
            repo,
            "results/replay.json",
            "79d8a6ce2d05826f4051989326748544ce9d6980a6dd8186c6edc59448ac94d9",
        )?;
        let source = read(&repo.join(MEASURED))?;
        Ok(Archive {
            entry: obj! {
                "host" => HOST, "source" => &source["source"], "options" => ["--metric-lengths"],
            },
            names: super::json::parse(&names)?,
            replay: super::json::parse(&replay)?,
            verdicts: pinned(
                repo,
                "results/controls.tsv",
                "1fe3ac6d9488f908825dc09fd0420f10c21aed0cac1b961575a8cfea366b43f0",
            )?,
            web: read(&repo.join("rules/render/web.json"))?,
        })
    }

    /// Checks a replay and the verdicts of its host's own pictures, and says what it proves.
    pub fn verify(&self, report: &Json, verdicts: &str) -> Result<Proof> {
        for field in MEASUREMENTS {
            require(
                report[field] == self.replay[field],
                format!("changed Compose {field}"),
            )?;
        }
        check_clamps(report)?;
        require(verdicts == self.verdicts, "changed SDK verdicts")?;
        let equal: HashSet<String> = verdicts
            .lines()
            .skip(1)
            .filter_map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                let [width, height, scale, id, "equal", ..] = fields[..] else {
                    return None;
                };
                Some(format!("{width}x{height}@{scale}x {id}"))
            })
            .collect();
        let open = self.web["cells"].items().iter();
        let open: HashSet<&str> = open
            .filter(|row| row["reason"].is("no-official-renderer-proof"))
            .filter_map(|row| row["cell"].str())
            .collect();
        let cells = report["cells"].items();
        require(cells.len() == self.names.entries().len(), "other cells")?;
        let (mut findings, mut series) = (Vec::new(), Vec::new());
        for cell in cells {
            let cell = cell.str().ok_or("a cell without a name")?;
            require(
                open.contains(cell),
                format!("not a host evidence gap: {cell}"),
            )?;
            let names = self.names[cell][0].items();
            let first = names.first().and_then(Json::str).ok_or("no control")?;
            let of = ["fixture", "word"]
                .into_iter()
                .find(|name| first.contains(name));
            let rows = report["rows"].items().iter();
            let rows: Vec<&Json> = rows
                .filter(|row| row["series"].is(of.unwrap_or("device")) && row["cell"].is(cell))
                .collect();
            require(
                rows.len() == 4,
                format!("{cell}: expected one row of each view"),
            )?;
            let mut views: Vec<String> = views().map(view_name).collect();
            views.sort();
            let mut checks = obj! {};
            for view in views {
                let is_own = |row: &&&Json| {
                    let [width, height, scale] =
                        ["width", "height", "scale"].map(|side| row[side].shown());
                    format!("{width}x{height}@{scale}x") == view
                };
                require(
                    rows.iter().any(|row| is_own(&row)),
                    format!("{cell}: no row of {view}"),
                )?;
                for name in names {
                    let name = name.shown();
                    require(
                        equal.contains(&format!("{view} {name}")),
                        format!("unproven native control {name}"),
                    )?;
                }
                checks.set(view, "equal");
            }
            let value = if first.contains("bullets") {
                "0.25 em"
            } else if cell.contains("Start=") || cell.contains("End=") {
                "3 dp"
            } else {
                "2 dp"
            };
            let finding = format!("same picture as the proven {first} (light) with {value}");
            findings.push((cell.to_owned(), finding));
            series.push((format!("{HOST} {cell}"), checks));
        }
        Ok(Proof { findings, series })
    }

    /// Whether a file of proofs says exactly what a replay proves.
    pub fn check_ledger(&self, ledger: &Json, proof: &Proof) -> Result<()> {
        require(ledger["hosts"][VARIANT] == self.entry, "another host entry")?;
        let own = format!("{VARIANT} ");
        let cells = ledger["cells"].entries().iter();
        let count = cells.filter(|(key, _)| key.starts_with(&own)).count();
        require(count == proof.findings.len(), "another number of cells")?;
        for (cell, finding) in &proof.findings {
            let known = &ledger["cells"][format!("{own}{cell}").as_str()];
            require(known.is(finding), format!("{cell}: another finding"))?;
        }
        for (key, checks) in &proof.series {
            require(
                ledger["series"][key.as_str()] == *checks,
                format!("{key}: other comparisons"),
            )?;
        }
        Ok(())
    }

    fn publish(&self, file: &Path, proof: &Proof) -> Result<()> {
        let before = read_proofs(file)?;
        let canonical = before.indented(2) + "\n";
        if file.exists() {
            require(
                fs::read_to_string(file)? == canonical,
                "noncanonical or duplicate ledger keys",
            )?;
        }
        if before["hosts"].has(VARIANT) {
            self.check_ledger(&before, proof)?;
        } else {
            let own = format!("{VARIANT} ");
            let mut cells = before["cells"].entries().iter();
            require(
                !cells.any(|(key, _)| key.starts_with(&own)),
                "cells without their host",
            )?;
            for (key, _) in &proof.series {
                require(
                    !before["series"].has(key),
                    format!("existing mandatory observation {key}"),
                )?;
            }
        }
        let parent = file.parent().ok_or("the file of proofs has no folder")?;
        let draft = tempfile::NamedTempFile::new_in(parent)?;
        fs::write(draft.path(), canonical)?;
        write_host_proofs(VARIANT, self.entry.clone(), &proof.findings, draft.path())?;
        write_series(draft.path(), &proof.series)?;
        let next = read_proofs(draft.path())?;
        self.check_ledger(&next, proof)?;
        for section in ["hosts", "cells", "series"] {
            for (key, value) in before[section].entries() {
                require(
                    next[section][key.as_str()] == *value,
                    format!("{key}: changed"),
                )?;
            }
        }
        draft.persist(file)?;
        Ok(())
    }
}

/// The facts of the archived host as the comparison reads them.
fn measured(repo: &Path, native: &Native<'_>) -> Result<Json> {
    let mut raw = read(&repo.join(HOME).join("native/facts-0.json"))?;
    let catalog = read(&repo.join(MEASURED))?;
    for part in ["system", "theme"] {
        require(
            raw[part] == catalog[part],
            format!("another {part} than that of the measured host"),
        )?;
    }
    let mut cases = raw.take("cases");
    let mut calls = vec![call(
        "scripts/platforms/android-look/probes.mjs#PROBES",
        Vec::<Json>::new(),
    )];
    let mut places = Vec::new();
    for (id, one) in cases.entries() {
        for (scheme, _) in one["scenes"].entries() {
            let base = repo.join(PICTURES).join(format!("{id}-{scheme}"));
            let base = base.to_str().ok_or("expected a UTF-8 path")?;
            let args = vec![base.into(), one.clone(), reply(0)];
            calls.push(call(
                "scripts/platforms/android-look/pictures.mjs#measure",
                args,
            ));
            places.push((id.clone(), scheme.clone()));
        }
    }
    let replies = native.batch(calls)?.into_iter().skip(1);
    for ((id, scheme), found) in places.into_iter().zip(replies) {
        let scenes = cases.get_mut(&id).and_then(|one| one.get_mut("scenes"));
        let scene = scenes
            .and_then(|scenes| scenes.get_mut(&scheme))
            .ok_or("no scene")?;
        *scene = obj! { "colors" => &scene["colors"], "measured" => found };
    }
    for id in ["style.bullets_default", "style.text_background_border"] {
        require(
            cases[id] == catalog["cases"][id],
            format!("{id}: other facts than those of the measured host"),
        )?;
    }
    Ok(catalog.with("cases", cases))
}

/// Compares the archived pictures at both sizes and scales, and gives their verdicts as the
/// archive keeps them.
fn compare(repo: &Path, native: &Native<'_>, (out, tool): (&Path, &Path)) -> Result<String> {
    let measured = measured(repo, native)?;
    let count = measured["cases"].entries().len();
    let mut lines = vec!["width\theight\tscale\tcase\tverdict\tmarks".to_owned()];
    for (width, height, scale) in views() {
        let name = format!("{width}-{scale}");
        let file = out.join(format!("{name}.json"));
        let options = Options {
            host: HOST.into(),
            scale: Some(scale),
            tool: Some(tool.into()),
            out: Some(out.join(&name)),
            json: Some(file.clone()),
            ..Options::default()
        };
        let screen = obj! { "width" => width, "height" => height };
        let system = measured["system"].clone().with("screen", screen);
        let mut run = Run::of(
            repo,
            &options,
            native,
            measured.clone().with("system", system),
        )?;
        run.host.pictures = PICTURES;
        run.fonts = Some(out.join("fonts"));
        run.has_font_units = true;
        require(run.run()?, "a known difference is gone")?;
        let rows = read(&file)?;
        let rows = rows.items();
        require(rows.len() == count, "a case is not compared")?;
        let mut shown = Vec::new();
        for row in rows {
            require(row["scene"].is("light"), "another scene")?;
            let [id, verdict, pixels] = ["id", "verdict", "pixels"].map(|field| row[field].shown());
            let is_equal = verdict == "equal";
            shown.push(if is_equal { ".".into() } else { pixels.clone() });
            lines.push(format!(
                "{width}\t{height}\t{scale}\t{id}\t{verdict}\t{pixels}"
            ));
        }
        println!("{width} {scale} {}", shown.join(" "));
    }
    Ok(lines.join("\n") + "\n")
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<()> {
    let known = [
        "--host",
        "--metric-lengths",
        "--filter",
        "--tool",
        "--out",
        "--proofs",
    ];
    let mut seen = HashSet::new();
    for arg in args.iter().map(|arg| arg.to_string_lossy()) {
        let is_known = known.contains(&&*arg) && seen.insert(arg.clone());
        require(
            !arg.starts_with("--") || is_known,
            format!("unknown or repeated option {arg}"),
        )?;
    }
    let archive = Archive::open(repo)?;
    let filter = given(args, "--filter");
    let filter = filter.map(|name| name.and_then(|name| name.to_str()).unwrap_or_default());
    let of = |filter: &str| format!("same picture as the proven {filter} (");
    if let Some(filter) = filter {
        let mut names = archive.names.entries().iter();
        require(
            names.any(|(_, names)| names[0][0].is(filter)),
            "unknown Compose picture",
        )?;
    }
    let file = proofs(repo, args)?;
    require(
        file.is_none() || filter.is_none(),
        "cannot publish a filtered run",
    )?;
    let out = fresh(
        &path(args, "--out", "target/compose-lengths".into())?,
        "proof-",
    )?;
    println!("Compose proof directory {}", out.display());
    let tool = draw_tool(repo, args)?;
    let usual = repo.join("target/android-host/compose/drawn/fonts");
    let given_fonts = std::env::var_os("DUI_DRAW_FONTS").map_or(usual, Into::into);
    let given_fonts = std::path::absolute(given_fonts)?;
    let archived = |name: &str, fonts: &Path| {
        let mut command = Command::new("node");
        command
            .arg(repo.join(HOME).join(name))
            .current_dir(repo)
            .env("DUI_DRAW_FONTS", fonts)
            .env("DUI_DRAW_BOXES", "1")
            .env("DUI_DRAW_FONT_UNITS", "1");
        command
    };
    let finish = |command: &mut Command| -> Result<()> {
        let status = command.status()?;
        require(
            status.success(),
            format!("the archived check ended with {status}"),
        )
    };
    pinned(
        repo,
        "sha256.json",
        "fc119ffeaf80ed11714ed6a2f926a5856e3d64a17010381444c7504f6ccd2182",
    )?;
    finish(&mut archived("native-check.mjs", &given_fonts))?;
    let fonts = out.join("fonts");
    fs::create_dir(&fonts)?;
    for face in ["Roboto-Regular.ttf", "ComingSoon.ttf"] {
        fs::copy(given_fonts.join(face), fonts.join(face))?;
    }
    let fallback = "DroidSansFallback.ttf";
    let own = repo.join("adapters/render-gpui/fonts").join(fallback);
    fs::copy(own, fonts.join(fallback))?;
    let native = Native::new(repo);
    let verdicts = compare(repo, &native, (&out, &tool))?;
    finish(
        archived("replay.mjs", &fonts)
            .arg(&out)
            .arg("--tool")
            .arg(&tool),
    )?;
    let proof = archive.verify(&read(&out.join("replay.json"))?, &verdicts)?;
    let committed = repo.join("adapters/render-gpui/fixtures/platform-verdicts.json");
    match &file {
        Some(file) => archive.publish(file, &proof)?,
        None => archive.check_ledger(&read_proofs(&committed)?, &proof)?,
    }
    let mut selected = obj! {};
    let mut findings = proof.findings;
    findings.sort_by(|(a, _), (b, _)| by_units(a, b));
    for (cell, finding) in findings {
        if filter.is_none_or(|filter| finding.starts_with(&of(filter))) {
            selected.set(cell, finding);
        }
    }
    fs::write(out.join("equivalences.json"), selected.indented(2) + "\n")?;
    let count = selected.entries().len();
    println!("{count} Compose equivalences, 0 direct additions");
    Ok(())
}
