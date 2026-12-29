//! Validate the independent zero, true omission and alternate SDK controls before replay.
use super::*;
#[cfg(test)]
mod tests;
type Control = (&'static str, &'static str, &'static str);
#[derive(Clone, Copy)]
struct Group {
    picture: &'static str,
    given: &'static str,
    id: &'static str,
    controls: &'static [Control],
}
const GROUPS: [Group; 5] = [
    Group {
        picture: "style.size_steps-material3",
        given: "given",
        id: "case.0",
        controls: &[
            ("widthStep", "noWidth", "otherWidth"),
            ("heightStep", "noHeight", "otherHeight"),
        ],
    },
    Group {
        picture: "style.scrollbar_insets_left-material3",
        given: "left",
        id: "case.0",
        controls: &[
            ("scrollbarInsetTop", "leftNoTop", "leftOtherTop"),
            ("scrollbarInsetBottom", "leftNoBottom", "leftOtherBottom"),
            ("scrollbarInsetStart", "leftNoSide", "leftOtherSide"),
        ],
    },
    Group {
        picture: "style.scrollbar_insets-material3",
        given: "right",
        id: "case.0",
        controls: &[("scrollbarInsetEnd", "rightNoSide", "rightOtherSide")],
    },
    Group {
        picture: "style.caret_over_text-material3",
        given: "caret",
        id: "case.0",
        controls: &[
            ("caretOffsetX", "caretNoX", "caretOtherX"),
            ("caretOffsetY", "caretNoY", "caretOtherY"),
        ],
    },
    Group {
        picture: "style.lens_focus-material3",
        given: "lens",
        id: "case.0.1",
        controls: &[("lensFocusOffsetY", "lensNo", "lensOther")],
    },
];
fn amount(t: &V, p: &str, id: Option<&str>) -> Result<f64> {
    fn collect<'a>(t: &'a V, p: &str, nodes: &mut Vec<&'a V>) -> Result {
        if !writes(t, p)?.is_empty() {
            nodes.push(t)
        }
        for c in arr(&t["children"])? {
            collect(c, p, nodes)?
        }
        Ok(())
    }
    let mut nodes = vec![];
    collect(t, p, &mut nodes)?;
    let node = single(nodes.into_iter(), "ambiguous amount")?;
    let value = &declaration(node, p)?["value"];
    require!(
        id.is_none_or(|id| node["id"] == id) && form(value) == "length:dp",
        "unexpected metric value"
    );
    number(&value["value"])
}
type Docs = BTreeMap<String, V>;
impl Group {
    fn steps(self) -> bool {
        self.given == "given"
    }
    fn names(self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.given).chain(self.controls.iter().flat_map(|&(_, a, b)| [a, b]))
    }
    fn inputs(self, dir: &Path) -> Result<Docs> {
        let mut raw = self
            .names()
            .map(|n| read(file(dir, n, "json")))
            .collect::<Result<Vec<_>>>()?;
        let scrollbar = focus::classic(&raw[0]["tree"]);
        require!(
            raw.iter().all(|i| focus::classic(&i["tree"]) == scrollbar),
            "different environment"
        );
        let known = &ledger::fixture("flutter-styles")?["cases"][self.picture];
        if self.steps() {
            let mut item = raw[0]["tree"]["children"][0].clone();
            item["facts"]
                .as_array_mut()
                .ok_or("missing facts")?
                .retain(|f| f["path"] != "widgets.DefaultTextStyle.style");
            require!(same_numbers(&item, &known["tree"]), "changed step fixture");
        } else {
            raw.push(known.clone())
        }
        let converted = convert("Flutter", &raw)?;
        let mut docs = Docs::new();
        for (name, t) in self.names().zip(&converted) {
            element(t)?;
            let mut doc = model(
                t,
                if self.steps() {
                    "metric_lengths"
                } else {
                    "metric_controls"
                },
            )?;
            if scrollbar {
                doc["environment"] = json!({"language":"en-US","languageSource":"state","scrollbar":{"type":"classic"}})
            }
            docs.insert(name.to_owned(), doc);
        }
        let ledger = read(ledger::proofs_path())?;
        for &(p, zero, other) in self.controls {
            let note = string(&ledger["cells"][format!("flutter-styles style.{p}=length:dp")])?;
            let given = tree(&docs[self.given]);
            let mut off = docs[self.given].clone();
            *tree_mut(&mut off) = without(given, p, "length:dp");
            require!(
                without(tree(&docs[other]), p, "length:dp") == *tree(&off),
                "alternate changed peers"
            );
            if self.steps() {
                require!(
                    note.starts_with(&format!("shown in {} ", self.picture)) && off == docs[zero],
                    "wrong step omission"
                )
            } else {
                let n = amount(converted.last().ok_or("missing fixture")?, p, None)?;
                require!(
                    note == format!("shown in {} (dark)", self.picture)
                        && amount(given, p, Some(self.id))? == n
                        && amount(tree(&docs[zero]), p, Some(self.id))? == 0.
                        && amount(tree(&docs[other]), p, Some(self.id))? != n,
                    "wrong SDK amount"
                );
                require!(
                    without(tree(&docs[zero]), p, "length:dp") == *tree(&off),
                    "zero changed peers"
                );
                docs.insert(format!("omit-{p}"), off);
            }
        }
        Ok(docs)
    }
}
fn batch(run: &Run, v: View, dir: &Path, label: &str, docs: &Docs) -> Result {
    let mut jobs = vec![];
    for (n, d) in docs {
        let path = file(dir, n, "json");
        serde_json::to_writer(fs::File::create_new(&path)?, d)?;
        jobs.push(job(&path, &file(dir, n, "png"), v, 1))
    }
    run.draw(file(dir, label, "tsv"), jobs)
}
fn replay(run: &Run, v: View, g: Group) -> Result<Vec<V>> {
    let native = run
        .source
        .join(v.size())
        .join(if g.steps() { "native" } else { "controls" });
    let dir = run.out.join(format!("{}-{}", v.size(), v.z)).join(g.given);
    fs::create_dir_all(&dir)?;
    let mut docs = g.inputs(&native)?;
    for (k, face, _) in NEGATIVES {
        docs.insert(k.into(), wrong_face(&docs[g.given], g.id, face)?);
    }
    batch(run, v, &dir, "controls", &docs)?;
    let image = |n: &str| v.image(file(&dir, n, "png"));
    let given = report(&dir, g.given)?;
    let base = image(g.given)?;
    for name in g.names() {
        let r = report(&dir, name)?;
        ready(&r)?;
        let ids = if g.steps() {
            require!(arr(&r["boxes"])?.len() == 3, "unexpected boxes");
            vec!["case", "case.0", "case.0.0"]
        } else {
            vec!["case", g.id]
        };
        let boxes = ids
            .into_iter()
            .map(|id| rect(&r, id))
            .collect::<Result<Vec<_>>>()?;
        require!(
            same_numbers(&json!(boxes), &read(file(&native, name, "boxes.json"))?)
                && given["fontUnits"] == r["fontUnits"],
            format!("changed boxes or font context {name}")
        );
        image(name)?.same(&v.image(native.join(format!("{name}-{}.png", v.z)))?)?;
    }
    let mut scores = vec![];
    for &(p, zero, other) in g.controls {
        let off = &docs[if g.steps() {
            zero.to_owned()
        } else {
            format!("omit-{p}")
        }
        .as_str()];
        for (k, face, reason) in NEGATIVES {
            verify_negative(
                &docs[k],
                &wrong_face(off, g.id, face)?,
                p,
                g.id,
                &report(&dir, k)?,
                v,
                reason,
            )?
        }
        let absent = report(&dir, zero)?;
        let direct = report(&dir, other)?;
        if g.steps() {
            require!(
                given["boxes"] != direct["boxes"] && given["boxes"] != absent["boxes"],
                "unchanged step geometry"
            )
        } else {
            let name = format!("omit-{p}");
            restored(&absent, &report(&dir, &name)?)?;
            image(zero)?.same(&image(&name)?)?
        }
        let adjusted = image(other)?;
        let omission = base.diff(&image(zero)?)?.1;
        let difference = base.diff(&adjusted)?.1;
        require!(omission > 8 && difference > 8, "no visible effect");
        let same = variants(&docs[g.given], off, p, g.id, &given, v)?;
        let changed = variants(&docs[other], off, p, g.id, &direct, v)?;
        let mut batch_docs = Docs::new();
        for (label, list) in [(p, &same), (other, &changed)] {
            for (u, item) in UNITS.iter().zip(list) {
                batch_docs.insert(format!("{label}-{u}"), item.doc.clone());
            }
        }
        batch(run, v, &dir, p, &batch_docs)?;
        let n = amount(tree(&docs[g.given]), p, Some(g.id))?;
        for ((a, b), u) in same.iter().zip(changed).zip(UNITS) {
            require!(
                a.form == b.form && a.amount != b.amount,
                "unchanged metric amount"
            );
            for (label, r, pixels) in [(p, &given, &base), (other, &direct, &adjusted)] {
                let key = format!("{label}-{u}");
                restored(r, &report(&dir, &key)?)?;
                pixels.same(&image(&key)?)?
            }
            scores.push(
                json!({"width":v.w,"height":v.h,"scale":v.z,"cell":format!("style.{p}=length:{u}"),
"basis":a.basis,"value":a.amount,"changed":b.amount,"omission":omission,"difference":difference,
"finding":format!("same picture as the proven {} (dark) with {n} dp",g.picture)}),
            )
        }
    }
    Ok(scores)
}
fn summarize(rows: &[V], groups: &[Group]) -> Result<ledger::Cells> {
    let mut needed = BTreeMap::new();
    let mut cells = ledger::Cells::new();
    for v in views() {
        for g in groups {
            for (p, ..) in g.controls {
                for u in UNITS {
                    needed.insert(
                        format!("{}/{}/{}/style.{p}=length:{u}", v.w, v.h, v.z),
                        g.picture,
                    );
                }
            }
        }
    }
    for r in rows {
        let c = string(&r["cell"])?;
        let note = string(&r["finding"])?;
        let picture = needed
            .remove(&format!(
                "{}/{}/{}/{c}",
                r["width"], r["height"], r["scale"]
            ))
            .ok_or("unexpected or duplicate case")?;
        let a = number(&r["value"])?;
        let b = number(&r["changed"])?;
        require!(
            number(&r["basis"])? > 0.
                && a != 0.
                && b != 0.
                && a != b
                && number(&r["omission"])? > 8.
                && number(&r["difference"])? > 8.,
            "invalid effect"
        );
        require!(
            note.starts_with(&format!(
                "same picture as the proven {picture} (dark) with "
            )) && cells
                .insert(c.into(), note.into())
                .is_none_or(|old| old == note),
            "invalid finding"
        )
    }
    require!(needed.is_empty(), "incomplete proof");
    Ok(cells)
}
fn publish(path: &Path, cells: ledger::Cells) -> Result {
    ledger::eligible(&cells)?;
    require!(
        cells.len() == 90
            && GROUPS.iter().all(
                |g| g.controls.iter().all(|(p, ..)| UNITS.iter().all(|u| cells
                    .get(&format!("style.{p}=length:{u}"))
                    .is_some_and(|n| n.starts_with("same picture as the proven "))))
            ),
        "incomplete or foreign metric set"
    );
    ledger::publish(
        path,
        "flutter-styles@metrics",
        &read(ledger::proofs_path())?["hosts"]["flutter-styles"]["source"],
        cells,
    )
}
pub fn run(run: &Run) -> Result {
    let selected: Vec<_> = GROUPS
        .into_iter()
        .filter(|g| run.filter.as_ref().is_none_or(|f| f == g.picture))
        .collect();
    require!(!selected.is_empty(), "unknown metric picture");
    let mut rows = vec![];
    for v in views() {
        for g in &selected {
            rows.extend(replay(run, v, *g)?)
        }
    }
    let cells = summarize(&rows, &selected)?;
    output::rows(run.out.join("scores.json"), &json!(rows))?;
    save(run.out.join("equivalences.json"), &json!(cells))?;
    if let Some(path) = &run.proofs {
        publish(path, cells)?
    }
    Ok(())
}
