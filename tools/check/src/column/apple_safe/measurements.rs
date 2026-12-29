//! Require complete Cartesian products, including controls that cannot
//! count. Cross-reference every derived draw to its direct SDK image.
use super::{INSETS, PLACES, Result, SIDES, apple, controls};
use std::{collections::BTreeMap, fs, path::Path};

type Rows<'a> = BTreeMap<String, Vec<&'a str>>;
fn rows(text: &str, keys: usize, fields: usize, count: usize) -> Result<Rows<'_>> {
    let mut table = Rows::new();
    for line in text.lines().skip(1) {
        let row: Vec<_> = line.split('\t').collect();
        if row.len() != keys + fields
            || table
                .insert(row[..keys].join("/"), row[keys..].to_vec())
                .is_some()
        {
            return Err(format!("malformed or repeated measurement {line}").into());
        }
    }
    if table.len() != count {
        return Err(format!("expected {count} measurements").into());
    }
    Ok(table)
}

fn read<'a, 't>(table: &'t Rows<'a>, key: String) -> Result<&'t [&'a str]> {
    table
        .get(&key)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("missing measurement {key}").into())
}

struct Trials<'a> {
    sources: Rows<'a>,
    effects: Rows<'a>,
    metrics: Rows<'a>,
    before: Rows<'a>,
    after: Rows<'a>,
}

impl<'a> Trials<'a> {
    fn source(&self, view: &str, name: &str) -> Result<&[&'a str]> {
        let row = read(&self.sources, format!("{view}/{name}"))?;
        let reversed = view.ends_with("-rtl") && matches!(name, "safe-start" | "safe-end");
        if row[1].len() != 64
            || !row[1].bytes().all(|b| b.is_ascii_hexdigit())
            || (!reversed && (row[0] != "0" || row[1] != row[2] || row[3] != row[4]))
        {
            return Err(format!("invalid reference {name}").into());
        }
        Ok(row)
    }

    fn effect(&self, v: &str, key: &str, cell: &str, other: &str) -> Result {
        let trial = read(&self.effects, format!("{v}/{key}/style.{cell}"))?;
        let (group, _) = key.split_once('-').ok_or("missing control group")?;
        let sdk = self.source(v, key)?[1];
        let omitted = self.source(v, &format!("{group}-omitted"))?[1];
        if trial[0].parse::<usize>()? <= 8
            || trial[1].parse::<usize>()? <= 8
            || trial[2] != sdk
            || trial[3] != omitted
            || sdk == omitted
            || sdk == self.source(v, other)?[1]
        {
            return Err(format!("ineffective or unmatched {v} {cell}").into());
        }
        Ok(())
    }

    fn logical(&self, v: &str, edge: &str, other: &str) -> Result {
        let rtl = v.ends_with("-rtl");
        let original = self.source(v, &format!("safe-{edge}"))?;
        let opposite = self.source(v, &format!("safe-{other}"))?;
        let empty = self.source(v, "safe-omitted")?[1];
        let height = if v.starts_with("390x") { 784 } else { 860 };
        let scale = if v.contains("-2-") { 2 } else { 1 };
        let gap = if rtl { 40 * height * scale * scale } else { 0 };
        let prior = if rtl { opposite } else { original };
        if original[0].parse::<usize>()? != gap
            || original[2] != prior[1]
            || original[4] != prior[3]
            || original[1] == opposite[1]
            || original[1] == empty
        {
            return Err("missing asymmetric before control".into());
        }
        for mode in ["explicit", "implicit", "inherit", "override"] {
            for (table, expected) in [(&self.before, prior), (&self.after, original)] {
                let values = read(table, format!("{v}/{edge}/{mode}"))?;
                if values[..4] != [expected[3], original[1], expected[1], empty]
                    || values[4].parse::<usize>()? <= 8
                    || values[5].parse::<usize>()? <= 8
                {
                    return Err(format!("wrong logical edge {v} {mode} {edge}").into());
                }
            }
        }
        Ok(())
    }

    fn margins(&self, v: &str, side: &str) -> Result {
        // ch, ex, cap, ic and lh for the SDK-checked 23 pt local and 18 pt root fonts.
        let bases = [
            12.66796875,
            12.30859375,
            16.44140625,
            23.,
            30.,
            9.9140625,
            9.6328125,
            12.8671875,
            18.,
            24.,
        ];
        for (setting, other, amount) in [("given", "other", 40.), ("other", "given", 60.)] {
            let key = format!("{side}-{setting}");
            self.effect(
                v,
                &key,
                &format!("placementMargin{side}=length:dp"),
                &format!("{side}-{other}"),
            )?;
            let direct = self.source(v, &key)?[1];
            let omitted = self.source(v, &format!("{side}-omitted"))?[1];
            for (unit, basis) in apple::UNITS.into_iter().zip(bases) {
                let trial = read(&self.metrics, format!("{v}/{key}/{unit}"))?;
                if trial[0].parse::<f64>()? != amount
                    || trial[1].parse::<f64>()? != basis
                    || trial[2].parse::<f64>()? != amount / basis
                    || trial[3] != direct
                    || trial[4] != omitted
                {
                    return Err(format!("invalid {side} {unit} basis, value or draw").into());
                }
            }
        }
        Ok(())
    }

    fn view(&self, v: &str) -> Result {
        self.logical(v, "start", "end")?;
        self.logical(v, "end", "start")?;
        for (case, control) in [
            ("safe-auto", "safe-omitted"),
            ("safe-keyboard", "safe-omitted"),
            ("place-auto", "place-omitted"),
        ] {
            if self.source(v, case)?[1] != self.source(v, control)?[1] {
                return Err("unexpected automatic or keyboard effect".into());
            }
        }
        for edge in INSETS {
            if v.ends_with("-rtl") && matches!(edge, "start" | "end") {
                continue;
            }
            let key = format!("safe-{}", edge.replace(' ', "-"));
            let other = if edge == "top" {
                "safe-bottom"
            } else {
                "safe-top"
            };
            self.effect(v, &key, &format!("safeAreaInsets={edge}"), other)?;
            if matches!(edge, "top" | "bottom") {
                for form in ["inherit", "token"] {
                    self.effect(v, &key, &format!("safeAreaInsets={form}"), other)?;
                }
            }
        }
        for place in PLACES {
            let other = if place == "start" {
                "place-end"
            } else {
                "place-start"
            };
            self.effect(
                v,
                &format!("place-{place}"),
                &format!("anchorPlacement={place}"),
                other,
            )?;
        }
        for side in SIDES {
            self.margins(v, side)?;
        }
        Ok(())
    }
}

pub(super) fn validate([sources, effects, metrics, before, after]: [&str; 5]) -> Result {
    let trials = Trials {
        sources: rows(sources, 2, 5, 224)?,
        effects: rows(effects, 3, 4, 176)?,
        metrics: rows(metrics, 3, 5, 640)?,
        before: rows(before, 3, 6, 64)?,
        after: rows(after, 3, 6, 64)?,
    };
    for view in controls::VIEWS {
        for direction in ["ltr", "rtl"] {
            trials.view(&format!("{view}-{direction}"))?;
        }
    }
    Ok(())
}

pub(super) fn verify(dir: &Path) -> Result {
    let [a, b, c, d, e] = ["sources", "effects", "metrics", "before", "after"]
        .map(|key| fs::read_to_string(dir.join(format!("{key}.tsv"))));
    validate([&a?, &b?, &c?, &d?, &e?])
}
