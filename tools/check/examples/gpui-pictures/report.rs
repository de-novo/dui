use crate::{Path, Result, image};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub pixels: i64,
    pub text: String,
    pub reported: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undrawn: Option<Vec<String>>,
    pub equal: bool,
}

#[derive(Deserialize)]
struct Issue {
    property: String,
    reason: String,
}

#[derive(Deserialize)]
struct DrawReport {
    unrenderable: Option<Vec<Issue>>,
    error: Option<String>,
}

fn read<T: serde::de::DeserializeOwned>(path: PathBuf) -> Result<T> {
    let contents = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&contents).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn difference(out: &Path, name: &str, limit: u8) -> Result<(usize, String)> {
    let file = format!("{name}.png");
    let a = image::read(&out.join("dui").join(&file))?;
    let b = image::read(&out.join("chrome").join(&file))?;
    image::difference(&a, &b, limit)
}

fn compare(out: &Path, name: &str, limit: u8, most: i64) -> Result<Row> {
    let file = format!("{name}.png.json");
    let report: DrawReport = read(out.join("dui").join(&file))?;
    let mut row = Row {
        name: name.to_owned(),
        pixels: -1,
        text: String::new(),
        reported: report
            .unrenderable
            .unwrap_or_default()
            .into_iter()
            .map(|issue| format!("{}: {}", issue.property, issue.reason))
            .collect(),
        undrawn: None,
        equal: false,
    };
    if let Some(reason) = report.error.filter(|e| !e.is_empty()) {
        row.text = format!("dui: {reason}");
        return Ok(row);
    }
    let missing: Vec<String> = read(out.join("chrome").join(&file))?;
    match difference(out, name, limit) {
        Ok((pixels, text)) => {
            row.pixels = i64::try_from(pixels)?;
            row.text = text;
            row.equal = row.pixels <= most;
            row.undrawn = (!missing.is_empty()).then_some(missing);
        }
        Err(error) => row.text = error.to_string(),
    }
    Ok(row)
}

// The reference report uses case-insensitive primary order for the ASCII
// fixture IDs. Punctuation precedes digits, and lowercase wins case ties.
// The verdict file has its own exact UTF-16 code-unit order.
fn order(a: &str, b: &str) -> std::cmp::Ordering {
    fn primary(s: &str) -> impl Iterator<Item = (u8, char)> + '_ {
        s.chars().flat_map(char::to_lowercase).map(|ch| {
            (
                if ch.is_whitespace() {
                    0
                } else if ch.is_ascii_punctuation() {
                    1
                } else {
                    2
                },
                ch,
            )
        })
    }
    primary(a)
        .cmp(primary(b))
        .then_with(|| {
            a.chars()
                .map(char::is_uppercase)
                .cmp(b.chars().map(char::is_uppercase))
        })
        .then_with(|| a.cmp(b))
}

pub fn rows(out: &Path, names: &[String], limit: u8, most: i64) -> Result<Vec<Row>> {
    let mut rows = names
        .iter()
        .map(|name| compare(out, name, limit, most))
        .collect::<Result<Vec<_>>>()?;
    rows.sort_by(|a, b| order(&a.name, &b.name));
    Ok(rows)
}

pub fn lines(rows: &[Row]) -> Vec<String> {
    let mut lines = Vec::new();
    for row in rows {
        let id = row.name.strip_suffix(".json").unwrap_or(&row.name);
        if let Some(missing) = &row.undrawn {
            lines.push(format!(
                "{id}\tnot drawn by the web renderer: {}",
                missing.join("; ")
            ));
        }
        if !row.equal {
            let mut line = format!("{id}\t{}", row.text);
            if !row.reported.is_empty() {
                line.push_str(&format!("\t(reported: {})", row.reported.join("; ")));
            }
            lines.push(line);
        }
    }
    lines
}

pub fn totals(rows: &[Row]) -> [String; 2] {
    let drawn = rows.iter().filter(|row| row.undrawn.is_none());
    let count = drawn.clone().count();
    let equal = drawn.filter(|row| row.equal).count();
    [
        format!(
            "{} pictures hold a value that Chrome cannot draw",
            rows.len() - count
        ),
        format!("{equal} of {count} pictures are equal to Chrome's"),
    ]
}

#[cfg(test)]
mod tests;
