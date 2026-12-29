//! Validate an offline review against the sizes of its frozen source sets.
//! Keep the individual contracts in the private inventory. Only counts leave
//! this command. A consistent survey does not establish product support.
#[cfg(test)]
mod tests;

use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs::File,
    io::{self, BufRead, BufReader},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    format: u32,
    baseline: String,
    scopes: Vec<Scope>,
    decisions: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    platform: String,
    edition: String,
    source: String,
    limits: String,
    expected: Counts,
}

#[derive(Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Counts {
    declarations: usize,
    paths: usize,
    properties: usize,
    cases: usize,
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    Style,
    Behavior,
    Indirect,
    Context,
    Infrastructure,
    Outside,
    Unknown,
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Domain {
    Closed,
    Partial,
    Open,
    MissingInventory,
    NoValue,
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
enum Dimension {
    None,
    Property,
    Value,
    Both,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Row {
    Declaration {
        platform: String,
        id: String,
        role: Role,
        evidence: String,
        reason: String,
        paths: Vec<String>,
        property: Option<Property>,
    },
    Decision {
        id: String,
        source: String,
        dimension: Dimension,
        targets: Vec<String>,
        shared: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Property {
    state: Domain,
    evidence: String,
    cases: Vec<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Platform {
    counts: Counts,
    roles: Map<Role, usize>,
    domains: Map<Domain, usize>,
    cases_in_closed_domains: usize,
    pending_domains: usize,
    pending_without_cases: usize,
    decisions: Map<Dimension, usize>,
    // These denominators require independent scope and evidence review.
    support_denominator: Option<usize>,
    value_denominator: Option<usize>,
    #[serde(skip)]
    declarations: Set<String>,
    #[serde(skip)]
    paths: Set<String>,
    #[serde(skip)]
    cases: Set<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    platforms: Map<String, Platform>,
    decisions: Map<Dimension, usize>,
    unattributed_groups: Map<String, usize>,
    migration_denominator: Option<usize>,
    #[serde(skip)]
    units: Set<String>,
}

fn check_text(value: &str, what: &str) -> Result {
    if value.trim().is_empty() {
        return Err(format!("missing {what}").into());
    }
    Ok(())
}

fn unique(seen: &mut Set<String>, id: String, what: &str) -> Result {
    if id.is_empty() || id.trim() != id || !seen.insert(id) {
        return Err(format!("invalid or duplicate {what} id").into());
    }
    Ok(())
}

impl Platform {
    fn property(&mut self, property: Property) -> Result {
        let Property {
            state,
            cases,
            evidence,
        } = property;
        check_text(&evidence, "property evidence")?;
        match state {
            Domain::Closed => {
                if cases.is_empty() {
                    return Err("closed domain without a value case".into());
                }
                self.cases_in_closed_domains += cases.len();
            }
            Domain::NoValue | Domain::MissingInventory | Domain::Open if !cases.is_empty() => {
                return Err("listed cases require a partial or closed domain".into());
            }
            Domain::NoValue => {}
            Domain::Partial | Domain::Open | Domain::MissingInventory => {
                self.pending_domains += 1;
                self.pending_without_cases += usize::from(cases.is_empty());
            }
        }
        *self.domains.entry(state).or_default() += 1;
        self.counts.properties += 1;
        self.counts.cases += cases.len();
        for id in cases {
            unique(&mut self.cases, id, "case")?;
        }
        Ok(())
    }
}

impl Report {
    fn platform(&mut self, name: &str) -> Result<&mut Platform> {
        self.platforms
            .get_mut(name)
            .ok_or_else(|| "platform absent from the review header".into())
    }

    fn record(&mut self, row: Row) -> Result {
        match row {
            Row::Declaration {
                platform,
                id,
                role,
                reason,
                evidence,
                paths,
                property,
            } => {
                let p = self.platform(&platform)?;
                unique(&mut p.declarations, id, "declaration")?;
                check_text(&reason, "classification reason")?;
                check_text(&evidence, "classification evidence")?;
                if paths.is_empty() {
                    return Err("declaration without an access path".into());
                }
                p.counts.declarations += 1;
                p.counts.paths += paths.len();
                *p.roles.entry(role).or_default() += 1;
                for id in paths {
                    unique(&mut p.paths, id, "path")?;
                }
                if let Some(property) = property {
                    if role != Role::Style {
                        return Err(
                            "only appearance and layout inputs can own a style domain".into()
                        );
                    }
                    p.property(property)?;
                }
            }
            Row::Decision {
                id,
                source,
                dimension,
                targets,
                shared,
            } => {
                unique(&mut self.units, id, "decision")?;
                check_text(&source, "original decision location")?;
                if shared.is_some() != targets.is_empty() {
                    return Err("use either named consumers or an unattributed shared group".into());
                }
                if let Some(group) = shared {
                    check_text(&group, "shared group")?;
                    *self.unattributed_groups.entry(group).or_default() += 1;
                }
                let mut seen = Set::new();
                for target in targets {
                    let p = self.platform(&target)?;
                    unique(&mut seen, target, "consumer")?;
                    *p.decisions.entry(dimension).or_default() += 1;
                }
                *self.decisions.entry(dimension).or_default() += 1;
            }
        }
        Ok(())
    }
}

fn review(reader: impl BufRead) -> Result<Report> {
    let mut lines = reader.lines();
    let header: Header = serde_json::from_str(&lines.next().ok_or("missing review header")??)
        .map_err(|e| format!("review header: {e}"))?;
    if header.format != 1 || header.scopes.is_empty() {
        return Err("expected review format 1 and at least one scope".into());
    }
    check_text(&header.baseline, "baseline")?;
    let mut report = Report::default();
    for scope in &header.scopes {
        check_text(&scope.platform, "platform")?;
        check_text(&scope.edition, "edition")?;
        check_text(&scope.source, "scope source")?;
        check_text(&scope.limits, "scope limitations")?;
        if scope.expected.declarations == 0
            || report
                .platforms
                .insert(scope.platform.clone(), Platform::default())
                .is_some()
        {
            return Err("empty or duplicate platform scope".into());
        }
    }
    for (index, line) in lines.enumerate() {
        let line = line?;
        let result = serde_json::from_str(&line)
            .map_err(Into::into)
            .and_then(|row| report.record(row));
        result.map_err(|e| format!("review line {}: {e}", index + 2))?;
    }
    for scope in header.scopes {
        let actual = &report.platform(&scope.platform)?.counts;
        if &scope.expected != actual {
            return Err(format!(
                "{}: expected {:?}, got {actual:?}",
                scope.platform, scope.expected
            )
            .into());
        }
    }
    if report.units.len() != header.decisions {
        return Err(format!(
            "expected {} decisions, got {}",
            header.decisions,
            report.units.len()
        )
        .into());
    }
    Ok(report)
}

pub(crate) fn run(file: &str) -> Result {
    let report = if file == "-" {
        review(io::stdin().lock())?
    } else {
        review(BufReader::new(File::open(file)?))?
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
