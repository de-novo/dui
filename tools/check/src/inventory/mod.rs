//! Offline SDK inventory. Run from the repository root after collecting inputs.
//! Data from different releases is correlated by declaration identity rather
//! than adding two overlapping counts or silently discarding unmatched records.
mod android;
mod classification;
mod evidence;
mod facts;
mod grammar;
mod join;
mod registered;
mod relationships;
#[cfg(test)]
mod tests;

use crate::Result;
use classification::{Decision, Role};
use evidence::{Evidence, Link, Stages};
use facts::Declaration;
use join::Index;
use serde::Serialize;
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Platform {
    // This is intentionally absent until the *whole* SDK surface is adjudicated.
    // Even complete enumeration of one file cannot close the denominator.
    complete_style_count: Option<usize>,
    catalog_rows: usize,
    catalog_unchecked: usize,
    catalog_matched: usize,
    catalog_unmatched: usize,
    release_rows: usize,
    release_linked: usize,
    release_unclassified: usize,
    // Only declarations classified as potential style inputs enter these
    // counts. This is a queue for adjudication, not a support denominator.
    candidate_stages: Map<&'static str, Progress>,
    review_by_kind: Map<String, usize>,
    release_roles: Map<&'static str, usize>,
    release_reasons: Map<&'static str, usize>,
    surfaces: Map<&'static str, Surface>,
}

#[derive(Default, Serialize)]
struct Progress {
    confirmed: usize,
    partial: usize,
    unknown: usize,
}

impl Progress {
    fn record(&mut self, status: evidence::Status) {
        match status {
            evidence::Status::Confirmed => self.confirmed += 1,
            evidence::Status::Partial => self.partial += 1,
            evidence::Status::Unknown => self.unknown += 1,
        }
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Surface {
    names: usize,
    names_with_destination: usize,
    #[serde(skip)]
    distinct: Map<String, bool>,
}

impl Platform {
    fn record(&mut self, d: &Declaration, decision: Decision, link: &Link) {
        self.release_rows += 1;
        self.release_linked += usize::from(!link.properties.is_empty());
        self.release_unclassified += usize::from(decision.role == Role::Unclassified);
        if decision.role == Role::Unclassified {
            *self.review_by_kind.entry(d.kind.clone()).or_default() += 1;
        }
        if decision.role == Role::Style {
            let s = link.stages(true);
            for (stage, status) in [
                ("official", s.official),
                ("model", s.model),
                ("sourceConversion", s.source_conversion),
                ("gpui", s.gpui),
                ("original", s.original),
                ("regression", s.regression),
            ] {
                self.candidate_stages
                    .entry(stage)
                    .or_default()
                    .record(status);
            }
        }
        let role = match decision.role {
            Role::Style => "style",
            Role::Value => "value",
            Role::Condition => "condition",
            Role::Container => "container",
            Role::Alias => "alias",
            Role::Excluded => "excluded",
            Role::Unclassified => "unclassified",
        };
        *self.release_roles.entry(role).or_default() += 1;
        *self.release_reasons.entry(decision.reason).or_default() += 1;
        if let Some(key) = decision.surface {
            let target = self.surfaces.entry(key).or_default();
            // Multiple declaration sites for the same public spelling are
            // retained. A spelling is linked only if all declarations link.
            let has_link = !link.properties.is_empty();
            target
                .distinct
                .entry(d.path.clone())
                .and_modify(|yes| *yes &= has_link)
                .or_insert(has_link);
        }
    }

    fn finish(&mut self) -> Result {
        if self.release_rows == 0
            || self.catalog_rows == 0
            || self.catalog_matched + self.catalog_unmatched != self.catalog_rows
            || self.release_roles.values().sum::<usize>() != self.release_rows
            || self.review_by_kind.values().sum::<usize>() != self.release_unclassified
            || self.candidate_stages.values().any(|s| {
                Some(&(s.confirmed + s.partial + s.unknown)) != self.release_roles.get("style")
            })
        {
            return Err("Incomplete platform inventory".into());
        }
        for surface in self.surfaces.values_mut() {
            surface.names = surface.distinct.len();
            surface.names_with_destination = surface.distinct.values().filter(|yes| **yes).count();
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record<'a> {
    declaration: &'a Declaration,
    #[serde(skip_serializing_if = "Option::is_none")]
    edition: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reader: Option<&'a str>,
    catalog_ids: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    related_declarations: Option<&'a Set<String>>,
    classification: Decision,
    stages: Stages,
    links: Link,
}

fn line(writer: &mut impl Write, record: &impl Serialize) -> Result {
    serde_json::to_writer(&mut *writer, record)?;
    writer.write_all(b"\n")?;
    Ok(())
}

fn emit(root: &Path, out: &Path) -> Result {
    let mut index = Index::default();
    let mut relations = relationships::Relationships::default();
    let mut grammar = grammar::Grammar::default();
    let mut resources = android::Resources::default();
    let mut base = Map::new();
    let mut stats: Map<String, Platform> = Map::new();
    let editions = facts::editions()?;
    let mut used = Set::new();
    let mut matched = Set::new();
    let mut reverse: Map<String, Vec<String>> = Map::new();
    let evidence = Evidence::load(root)?;
    registered::write(&evidence, out)?;
    facts::read(root, false, |row| {
        let counts = stats.entry(row.platform.clone()).or_default();
        counts.catalog_rows += 1;
        counts.catalog_unchecked += usize::from(row.mapping.as_deref() == Some("unchecked"));
        index.insert(&row);
        base.insert(row.id.clone(), row);
        Ok(())
    })?;
    facts::read(root, true, |row| {
        index.observe(&row);
        relations.observe(&row);
        grammar.insert(&row);
        resources.insert(&row)?;
        Ok(())
    })?;
    grammar.write(out)?;
    resources.link(root, out)?;
    let mut writer = BufWriter::new(File::create_new(out.join("declarations.jsonl"))?);
    facts::read(root, true, |row| {
        let Some(edition) = editions
            .get(&row.source)
            .filter(|s| s.platform == row.platform)
        else {
            return Err(format!("Unexpected SDK source {}", row.source).into());
        };
        used.insert(row.source.clone());
        let mut targets = relations.related(&row);
        if let Some(xml) = resources.related(&row.id) {
            targets.extend(xml.iter().cloned());
        }
        let ids = index.candidates(&row);
        let links = evidence.links(ids.iter().map(|id| &base[id]))?;
        let decision = resources
            .roles(&row)
            .unwrap_or_else(|| classification::classify(&row));
        let counts = stats.entry(row.platform.clone()).or_default();
        counts.record(&row, decision, &links);
        matched.extend(ids.iter().cloned());
        for name in &links.properties {
            reverse
                .entry(name.clone())
                .or_default()
                .push(row.id.clone());
        }
        line(
            &mut writer,
            &Record {
                declaration: &row,
                edition: Some(&edition.version),
                reader: Some(&edition.reader),
                catalog_ids: ids,
                related_declarations: (!targets.is_empty()).then_some(&targets),
                classification: decision,
                stages: links.stages(true),
                links,
            },
        )
    })?;
    if used.len() != editions.len() {
        return Err("Missing SDK source".into());
    }
    for (id, row) in &base {
        let counts = stats
            .get_mut(&row.platform)
            .ok_or("Missing catalog platform")?;
        if matched.contains(id) {
            counts.catalog_matched += 1;
            continue;
        }
        counts.catalog_unmatched += 1;
        let links = evidence.links([row])?;
        for name in &links.properties {
            reverse
                .entry(name.clone())
                .or_default()
                .push(row.id.clone());
        }
        line(
            &mut writer,
            &Record {
                declaration: row,
                edition: None,
                reader: None,
                catalog_ids: &[],
                related_declarations: None,
                classification: classification::unmatched(row),
                stages: links.stages(false),
                links,
            },
        )?;
    }
    writer.flush()?;
    for (name, platform) in &mut stats {
        platform.finish()?;
        println!(
            "{name}: {} SDK entries, {} unclassified, {} catalog entries outside the exact join",
            platform.release_rows, platform.release_unclassified, platform.catalog_unmatched
        );
    }
    for name in evidence.model.keys() {
        reverse.entry(name.clone()).or_default().sort();
    }
    fs::write(out.join("by-property.json"), serde_json::to_vec(&reverse)?)?;
    fs::write(out.join("model.json"), serde_json::to_vec(&evidence.model)?)?;
    fs::write(out.join("summary.json"), serde_json::to_vec_pretty(&stats)?)?;
    Ok(())
}

pub fn run(input: &str, output: &str) -> Result {
    let root = Path::new(input);
    let out = Path::new(output);
    facts::verify(root)?;
    let initial = facts::file_hash(&root.join("hashes.json"))?;
    let provenance = facts::provenance()?;
    let mut pending = out.as_os_str().to_os_string();
    pending.push(".incomplete");
    let dir = Path::new(&pending);
    if out.try_exists()? {
        return Err("Select a new inventory destination".into());
    }
    fs::create_dir(dir)?;
    emit(root, dir)?;
    // Verifying again avoids sealing results against changed inputs.
    for name in [
        "hashes.json",
        "sources.json",
        "pins.json",
        "binding-details.json",
        "candidates.jsonl",
    ] {
        fs::copy(root.join(name), dir.join(name))?;
    }
    fs::copy(facts::SAMPLES, dir.join("samples.json"))?;
    fs::copy(facts::PAIRS, dir.join("compiled-pairs.jsonl"))?;
    fs::write(
        dir.join("repository.json"),
        serde_json::to_vec_pretty(&provenance)?,
    )?;
    facts::verify(root)?;
    let mut hashes = Map::new();
    for file in fs::read_dir(dir)? {
        let path = file?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid output name")?;
        hashes.insert(name.to_owned(), facts::file_hash(&path)?);
    }
    let supplied: Map<String, String> =
        serde_json::from_slice(&fs::read(root.join("hashes.json"))?)?;
    if hashes.get("hashes.json") != Some(&initial)
        || hashes.get("samples.json") != provenance.get(facts::SAMPLES)
        || hashes.get("compiled-pairs.jsonl") != provenance.get(facts::PAIRS)
        || [
            "sources.json",
            "pins.json",
            "binding-details.json",
            "candidates.jsonl",
        ]
        .iter()
        .any(|&name| hashes.get(name) != supplied.get(name))
        || provenance != facts::provenance()?
        || out.try_exists()?
    {
        return Err("Destination appeared or inventory changed during the audit".into());
    }
    fs::write(
        dir.join("output-hashes.json"),
        serde_json::to_vec_pretty(&hashes)?,
    )?;
    fs::rename(dir, out)?;
    Ok(())
}
