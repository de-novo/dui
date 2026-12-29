//! The committed proofs of the platform hosts for the render cells whose value Chrome cannot
//! draw. A host picture proves a cell only when the picture is equal to the host's own, its model
//! declares the cell's value, and drawing the same model without that declaration changes dui's
//! picture: a value that has no visible effect in a picture proves nothing there.
//!
//! The file is kept small and stable: each host with its version and options, then one line
//! per host and cell, sorted, with no times and no pixel counts.
use super::{
    Result,
    json::{Json, obj, read},
    order,
};
use std::{collections::HashSet, fs, path::Path};

/// The most equal pictures of one host, each of another case, drawn again without a value.
pub const MOST_TRIED: usize = 8;

/// The name a cell gives a model value, as adapters/render-web/src/cells.ts names it.
pub fn cell_form(value: &Json) -> Option<String> {
    match value["kind"].str()? {
        "length" => Some(format!("length:{}", value["unit"].shown())),
        "keyword" => Some(value["value"].shown()),
        kind @ ("clamp" | "number" | "color" | "token" | "fillLayers" | "transforms"
        | "filters") => Some(kind.into()),
        _ => None,
    }
}

/// The names of the render cells.
pub struct Cells(HashSet<String>);

impl Cells {
    /// `web` are the render cells of the repository (`rules/render/web.json`).
    pub fn of(web: &Json) -> Self {
        let names = web["cells"].items().iter();
        Cells(names.map(|row| row["cell"].shown()).collect())
    }

    fn of_declaration(&self, declaration: &Json) -> Option<String> {
        let value = &declaration["value"];
        let property = declaration["property"].shown();
        let cell = format!("style.{property}={}", cell_form(value)?);
        // A property that takes any text has one cell for all of it.
        let any = format!("style.{property}=text");
        let is_text = value["kind"].is("keyword") && !self.0.contains(&cell);
        Some(if is_text && self.0.contains(&any) {
            any
        } else {
            cell
        })
    }

    /// The style cells whose values a model tree declares.
    pub fn uses(&self, root: &Json) -> HashSet<String> {
        fn visit(cells: &Cells, node: &Json, found: &mut HashSet<String>) {
            let style = node["style"].items().iter();
            found.extend(style.filter_map(|one| cells.of_declaration(one)));
            for child in node["children"].items() {
                visit(cells, child, found);
            }
        }
        let mut found = HashSet::new();
        visit(self, root, &mut found);
        found
    }

    /// Takes the declarations of one cell out of a model tree.
    pub fn remove(&self, node: &mut Json, cell: &str) {
        if let Some(Json::Arr(style)) = node.get_mut("style") {
            style.retain(|one| self.of_declaration(one).as_deref() != Some(cell));
        }
        for child in node.items_mut("children") {
            self.remove(child, cell);
        }
    }
}

/// A drawn picture of a case, and the cells it says something of.
#[derive(Debug, Default)]
pub struct Picture {
    pub name: String,
    pub case: String,
    pub is_equal: bool,
    /// The cells of the values that the case itself declares, and all that its model uses.
    pub own: HashSet<String>,
    pub uses: HashSet<String>,
}

/// The pictures to draw again for each wanted cell, at most MOST_TRIED: the cases in turn, so
/// that every case is tried before a second scene of any, the cases that declare the value
/// themselves first, then by name. A value can show in one scene of a case and not in another
/// (a hover band on a light surface only), so a case's other scenes come after.
pub fn tried_pictures<'a>(
    pictures: &[&'a Picture],
    wanted: &[String],
) -> Vec<(String, Vec<&'a Picture>)> {
    let mut sorted = pictures.to_vec();
    sorted.sort_by(|a, b| order::by_name(&a.name, &b.name));
    let mut tried = Vec::new();
    for cell in wanted {
        let using = || sorted.iter().filter(|one| one.uses.contains(cell));
        let first = using().filter(|one| one.own.contains(cell));
        let first = first.chain(using().filter(|one| !one.own.contains(cell)));
        let mut cases: Vec<Vec<&Picture>> = Vec::new();
        for picture in first {
            match cases.iter_mut().find(|one| one[0].case == picture.case) {
                Some(scenes) => scenes.push(picture),
                None => cases.push(vec![picture]),
            }
        }
        let rounds = cases.iter().map(Vec::len).max().unwrap_or(0);
        let turns =
            (0..rounds).flat_map(|round| cases.iter().filter_map(move |one| one.get(round)));
        let turns: Vec<&Picture> = turns.copied().take(MOST_TRIED).collect();
        if !turns.is_empty() {
            tried.push((cell.clone(), turns));
        }
    }
    tried
}

/// The pictures in which a value shows, and in which it does not.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub cell: String,
    pub shown: Option<String>,
    pub unseen: Option<String>,
}

/// What one host says of each wanted cell its pictures use: an equal picture the value changes,
/// an equal picture it does not change, or a picture that uses it where dui's picture is not
/// equal to the host's.
pub fn host_findings(
    wanted: &[String],
    pictures: &[Picture],
    shown: &[Shown],
) -> Vec<(String, String)> {
    let finding = |cell: &String| -> Option<String> {
        let proof = shown.iter().find(|one| one.cell == *cell);
        if let Some(name) = proof.and_then(|one| one.shown.as_ref()) {
            return Some(format!("shown in {name}"));
        }
        if let Some(name) = proof.and_then(|one| one.unseen.as_ref()) {
            return Some(format!("no visible effect in {name}"));
        }
        let using = || pictures.iter().filter(|one| one.uses.contains(cell));
        let others = using().filter(|one| !one.is_equal);
        let other = others.min_by(|a, b| order::by_units(&a.name, &b.name))?;
        let is_only = !using().any(|one| one.is_equal);
        is_only.then(|| format!("used only where the pictures are not equal: {}", other.name))
    };
    let named = wanted.iter();
    named
        .filter_map(|cell| Some((cell.clone(), finding(cell)?)))
        .collect()
}

pub fn read_proofs(file: &Path) -> Result<Json> {
    if file.exists() {
        read(file)
    } else {
        Ok(obj! { "hosts" => obj! {}, "cells" => obj! {} })
    }
}

/// Replaces what one host says, and writes the file with one host and cell a line.
pub fn write_host_proofs(
    host: &str,
    entry: Json,
    findings: &[(String, String)],
    file: &Path,
) -> Result<()> {
    let mut proofs = read_proofs(file)?;
    let mut hosts = proofs.take("hosts");
    hosts.set(host, entry);
    let own = format!("{host} ");
    let Json::Obj(mut cells) = proofs.take("cells") else {
        return Err(format!("{}: no cells", file.display()).into());
    };
    cells.retain(|(key, _)| !key.starts_with(&own));
    for (cell, finding) in findings {
        cells.push((format!("{own}{cell}"), finding.as_str().into()));
    }
    let lines = |entries: &[(String, Json)]| -> String {
        let mut sorted: Vec<_> = entries.iter().collect();
        sorted.sort_by(|(a, _), (b, _)| order::by_units(a, b));
        let line = |(key, value): &(String, Json)| {
            format!("  {}: {}", Json::from(key.as_str()).text(), value.text())
        };
        let lines: Vec<String> = sorted.into_iter().map(line).collect();
        if lines.is_empty() {
            String::new()
        } else {
            lines.join(",\n") + "\n"
        }
    };
    let (hosts, cells) = (lines(hosts.entries()), lines(&cells));
    let series = &proofs["series"];
    let series = if series.truthy() {
        format!(",\n\"series\": {}", series.indented(2))
    } else {
        String::new()
    };
    let text = format!("{{\n\"hosts\": {{\n{hosts}}},\n\"cells\": {{\n{cells}}}{series}\n}}\n");
    Ok(fs::write(file, text)?)
}

/// Adds the verdicts of whole comparisons to a file of proofs, in the order of their names.
pub fn write_series(file: &Path, series: &[(String, Json)]) -> Result<()> {
    let mut proofs = read_proofs(file)?;
    let mut known = proofs["series"].clone();
    if known.is_none() {
        known = obj! {};
    }
    for (key, verdicts) in series {
        known.set(key.as_str(), verdicts);
    }
    if let Json::Obj(entries) = &mut known {
        entries.sort_by(|(a, _), (b, _)| order::by_units(a, b));
    }
    proofs.set("series", known);
    Ok(fs::write(file, proofs.indented(2) + "\n")?)
}

/// Whether a finding proves its cell: an equal picture it shows in, or the same picture.
pub fn is_proof(finding: &str) -> bool {
    finding.starts_with("shown in ") || finding.starts_with("same picture as the proven ")
}

/// The words a finding gives a value: `2 px`, `middle`.
pub fn value_words(value: &Json) -> String {
    match value["kind"].str() {
        Some("length") => format!("{} {}", value["value"].shown(), value["unit"].shown()),
        Some("keyword") => value["value"].shown(),
        Some(_) | None => value["kind"].shown(),
    }
}

/// The font size of an element and of the root, and the screen the picture is drawn in.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub font_size: Option<f64>,
    pub root_font_size: Option<f64>,
    pub screen: (f64, f64),
}

/// The same length as `value` in `form`, where its meaning there is known without font metrics.
pub fn same_length(value: &Json, form: &str, context: Context) -> Option<Json> {
    let is_plain = value["unit"].is("px") || value["unit"].is("dp");
    if !value["kind"].is("length") || !is_plain {
        return None;
    }
    let pixels = value["value"].number();
    if form == "clamp" {
        let bound = || obj! { "value" => pixels, "unit" => "px" };
        return Some(obj! {
            "kind" => "clamp", "min" => bound(), "preferred" => bound(), "max" => bound(),
        });
    }
    let unit = form.strip_prefix("length:")?;
    let of = |size: Option<f64>| size.filter(|size| *size != 0.0).map(|size| pixels / size);
    let (width, height) = context.screen;
    let part = |extent: f64| Some((pixels / extent) * 100.0);
    let amount = match unit {
        "px" | "dp" | "sp" => Some(pixels),
        "pt" => Some(pixels * 0.75),
        "rem" => of(context.root_font_size),
        "em" => of(context.font_size),
        "vw" | "svw" | "lvw" | "dvw" | "cqw" | "cqi" => part(width),
        "vh" | "svh" | "lvh" | "dvh" | "cqh" | "cqb" => part(height),
        "vmin" | "cqmin" => part(width.min(height)),
        "vmax" | "cqmax" => part(width.max(height)),
        _ => None,
    }?;
    Some(super::content::length(amount, unit))
}

/// The font size of an element, from its parent's and its own declaration.
fn font_size_of(node: &Json, inherited: Option<f64>, root: Option<f64>) -> Option<f64> {
    let mut style = node["style"].items().iter().rev();
    let own = style.find(|one| one["property"].is("fontSize"));
    let Some(value) = own
        .map(|one| &one["value"])
        .filter(|one| one["kind"].is("length"))
    else {
        return inherited;
    };
    let amount = value["value"].num()?;
    let times = |size: Option<f64>| size.filter(|size| *size != 0.0).map(|size| amount * size);
    match value["unit"].str()? {
        "px" | "dp" | "sp" => Some(amount),
        "em" => times(inherited),
        "percent" => inherited
            .filter(|size| *size != 0.0)
            .map(|size| (amount / 100.0) * size),
        "rem" => times(root),
        _ => None,
    }
}

const PROOF_TOKEN: &str = "host#sameValue";

/// The declarations of one cell written in another form with the same meaning.
struct Rewrite<'a> {
    cells: &'a Cells,
    proven: &'a str,
    form: &'a str,
    root_font_size: Option<f64>,
    screen: (f64, f64),
    has_failed: bool,
    original: Option<Json>,
}

impl Rewrite<'_> {
    fn declaration(&mut self, one: &mut Json, context: Context, lifted: Option<&mut Vec<Json>>) {
        if self.cells.of_declaration(one).as_deref() != Some(self.proven) {
            return;
        }
        let value = one["value"].clone();
        self.original.get_or_insert_with(|| value.clone());
        let next = match self.form {
            "inherit" => {
                match lifted {
                    Some(lifted) => lifted.push(one.clone()),
                    None => self.has_failed = true,
                }
                super::content::keyword("inherit")
            }
            "token" => obj! { "kind" => "token", "token" => PROOF_TOKEN, "resolved" => value },
            form => same_length(&value, form, context).unwrap_or_else(|| {
                self.has_failed = true;
                Json::Absent
            }),
        };
        one.set("value", next);
    }

    /// Writes a node anew. A value to inherit goes into `lifted`, for the parent.
    fn node(
        &mut self,
        node: &mut Json,
        mut lifted: Option<&mut Vec<Json>>,
        inherited: Option<f64>,
    ) {
        let context = Context {
            font_size: font_size_of(node, inherited, self.root_font_size),
            root_font_size: self.root_font_size,
            screen: self.screen,
        };
        for one in node.items_mut("style") {
            self.declaration(one, context, lifted.as_deref_mut());
        }
        let mut own = Vec::new();
        for child in node.items_mut("children") {
            self.node(child, Some(&mut own), context.font_size);
        }
        for one in own {
            node.push("style", one);
        }
    }
}

/// An expanded model whose declarations of the proven cell are written in `form` with the same
/// meaning, with the value they had, or nothing when one of them has no such writing. `inherit`
/// moves the value to the parent; `token` names a token that resolves to it.
pub fn rewritten_model(
    cells: &Cells,
    model: &Json,
    proven: &str,
    form: &str,
    screen: (f64, f64),
) -> Option<(Json, Json)> {
    let mut rewrite = Rewrite {
        cells,
        proven,
        form,
        root_font_size: model["documentStyle"]["rootFontSize"]["value"].num(),
        screen,
        has_failed: false,
        original: None,
    };
    let mut copy = model.clone();
    let root_font_size = rewrite.root_font_size;
    for component in copy.items_mut("components") {
        if let Some(root) = component.get_mut("root") {
            rewrite.node(root, None, root_font_size);
        }
    }
    let original = rewrite.original.filter(|_| !rewrite.has_failed)?;
    if form == "token" {
        let token = obj! {
            "id" => PROOF_TOKEN, "name" => "sameValue", "group" => "other", "value" => &original,
            "syntax" => "theme", "location" => &model["components"][0]["location"],
        };
        copy.push("tokens", token);
    }
    Some((copy, original))
}

/// Another form of a proven cell, to be drawn with the value of the picture that proves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Try {
    pub cell: String,
    pub form: String,
    pub proven: String,
    pub picture: String,
}

/// The other forms of each proven cell's property to draw again: the wanted cells of that
/// property in another unit, as clamp, as a token or inherited.
pub fn same_value_tries(proven: &[(String, String)], wanted: &[String]) -> Vec<Try> {
    let mut tries = Vec::new();
    for (cell, picture) in proven {
        let Some((property, form)) = cell.split_once('=') else {
            continue;
        };
        for other in wanted {
            let own = other.split_once('=').filter(|(name, _)| *name == property);
            let Some((_, other_form)) = own else { continue };
            if proven.iter().any(|(cell, _)| cell == other) {
                continue;
            }
            let is_length = other_form.starts_with("length:") || other_form == "clamp";
            if (form.starts_with("length:") && is_length)
                || other_form == "token"
                || other_form == "inherit"
            {
                tries.push(Try {
                    cell: other.clone(),
                    form: other_form.into(),
                    proven: cell.clone(),
                    picture: picture.clone(),
                });
            }
        }
    }
    tries
}
