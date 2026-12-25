use crate::{Result, rust_sources};
use regex::RegexSet;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

#[derive(Deserialize)]
struct Policy {
    roots: Vec<String>,
    patterns: Vec<Pattern>,
    allowlist: BTreeMap<String, Caps>,
}
#[derive(Deserialize)]
struct Pattern {
    id: String,
    regex: String,
    #[serde(default)]
    flags: String,
}
#[derive(Deserialize)]
struct Caps {
    #[serde(rename = "maxLines")]
    lines: BTreeMap<String, usize>,
}

impl Pattern {
    fn expression(&self) -> Result<String> {
        match self.flags.as_str() {
            "" => Ok(self.regex.clone()),
            "i" => Ok(format!("(?i){}", self.regex)),
            flags => Err(format!("unsupported flags '{flags}' for {}", self.id).into()),
        }
    }
}

// A cfg(test) item ends at its matching brace or a declaration's semicolon.
// Keep original line numbers even when skipping a nested block.
fn product(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut depth = 0i32;
    let mut test = None;
    source
        .split('\n')
        .enumerate()
        .filter_map(move |(index, text)| {
            if test.is_none() && text.trim_start().starts_with("#[cfg(test)]") {
                test = Some((depth, false));
            }
            let Some((start, opened)) = &mut test else {
                return Some((index + 1, text));
            };
            for byte in text.bytes() {
                match byte {
                    b'{' => {
                        *opened = true;
                        depth += 1;
                    }
                    b'}' => depth -= 1,
                    _ => {}
                }
            }
            let declaration = text
                .split("//")
                .next()
                .is_some_and(|s| s.trim_end().ends_with(';'));
            if (*opened && depth <= *start) || (!*opened && declaration) {
                test = None;
            }
            None
        })
}

#[derive(Default)]
struct Summary {
    errors: Vec<String>,
    hits: usize,
}

impl Summary {
    fn scan(&mut self, path: &str, source: &str, policy: &Policy, patterns: &RegexSet) {
        let mut matches = vec![Vec::new(); policy.patterns.len()];
        for (line, text) in product(source) {
            for index in patterns.matches(text) {
                matches[index].push((line, text.trim()));
            }
        }
        let allowed = policy.allowlist.get(path);
        let mut order: Vec<_> = matches
            .iter()
            .enumerate()
            .filter(|(_, hits)| !hits.is_empty())
            .collect();
        order.sort_by_key(|(_, hits)| hits[0].0);
        for (index, hits) in order {
            let id = &policy.patterns[index].id;
            let cap = allowed.and_then(|a| a.lines.get(id)).copied().unwrap_or(0);
            if hits.len() > cap {
                let sample = hits
                    .iter()
                    .take(5)
                    .map(|(line, text)| format!("  {path}:{line}: {text}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                self.errors.push(format!(
                    "{path}: pattern '{id}' matched {} product line(s) (allowed: {cap})\n{sample}",
                    hits.len()
                ));
            } else {
                self.hits += hits.len();
            }
        }
        if let Some(caps) = allowed {
            for (id, cap) in &caps.lines {
                let actual = policy
                    .patterns
                    .iter()
                    .position(|p| p.id == *id)
                    .map_or(0, |i| matches[i].len());
                if actual < *cap {
                    self.errors.push(format!("{path}: stale allowlist cap for '{id}' ({cap} configured, {actual} actual) — lower or remove it in .github/independence-policy.json"));
                }
            }
        }
    }
}

pub fn check() -> Result {
    let policy: Policy =
        serde_json::from_str(&fs::read_to_string(".github/independence-policy.json")?)?;
    let patterns = RegexSet::new(
        policy
            .patterns
            .iter()
            .map(Pattern::expression)
            .collect::<Result<Vec<_>>>()?,
    )?;
    let mut summary = Summary::default();
    let mut seen = BTreeSet::new();
    for dir in &policy.roots {
        for file in rust_sources(dir.as_ref())? {
            let path = file.to_string_lossy().replace('\\', "/");
            summary.scan(&path, &fs::read_to_string(&file)?, &policy, &patterns);
            seen.insert(path);
        }
    }
    for path in policy.allowlist.keys() {
        if !seen.contains(path) {
            summary.errors.push(format!(
                "{path}: allowlist entry refers to a file outside scanned roots"
            ));
        }
    }
    if !summary.errors.is_empty() {
        return Err(format!("independence check failed:\n{}", summary.errors.join("\n")).into());
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Report {
        status: &'static str,
        scanned_files: usize,
        patterns: usize,
        allowlisted_files: usize,
        allowlisted_hits: usize,
    }
    println!(
        "{}",
        serde_json::to_string(&Report {
            status: "ok",
            scanned_files: seen.len(),
            patterns: patterns.len(),
            allowlisted_files: policy.allowlist.len(),
            allowlisted_hits: summary.hits
        })?
    );
    Ok(())
}

#[test]
fn excludes_only_test_items() {
    let source = "fn prod() {}\n#[cfg(test)]\nmod tests {\n fn test() {}\n}\nfn after() {}\n#[cfg(test)]\nmod other; // tests\nfn ok() {}\n#[cfg(test)]\nuse example::{\n One,\n};\nfn last() {}";
    assert_eq!(
        product(source).map(|(n, _)| n).collect::<Vec<_>>(),
        [1, 6, 9, 14]
    );
}

#[test]
fn forbidden_import_and_stale_cap() -> Result {
    let mut policy: Policy = serde_json::from_str(
        r#"{"roots":[],"patterns":[{"id":"vendor","regex":"acme","flags":"i"}],"allowlist":{}}"#,
    )?;
    let patterns = RegexSet::new([policy.patterns[0].expression()?])?;
    let mut result = Summary::default();
    let source = "use Acme::item;";
    result.scan("src/lib.rs", source, &policy, &patterns);
    assert_eq!(
        result.errors,
        [
            "src/lib.rs: pattern 'vendor' matched 1 product line(s) (allowed: 0)\n  src/lib.rs:1: use Acme::item;"
        ]
    );
    policy.allowlist.insert(
        "src/lib.rs".into(),
        Caps {
            lines: BTreeMap::from([("vendor".into(), 1)]),
        },
    );
    let mut allowed = Summary::default();
    allowed.scan("src/lib.rs", source, &policy, &patterns);
    assert_eq!(allowed.hits, 1);
    assert!(allowed.errors.is_empty());
    allowed.scan("src/lib.rs", "", &policy, &patterns);
    assert!(allowed.errors[0].contains("stale allowlist cap"));
    Ok(())
}
