//! Opt-in comparison of built HTML fixtures with Chrome.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod browser;
mod expand;
#[path = "../gpui-pictures"]
pub mod pictures {
    pub mod image;
}
use pictures::image;

use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const ROOT: &str = "adapters/render-gpui";

struct Page {
    name: String,
    document: String,
    time: Option<u64>,
}

fn plain(body: &str) -> String {
    let mut chars = body.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.peek(), Some('n' | 't' | '\\')) {
            out.push(match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                _ => '\\',
            });
        } else {
            out.push(c)
        }
    }
    out
}

fn html_pages(tsv: &str) -> Result<Vec<Page>> {
    let mut pages = Vec::new();
    for line in tsv.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut cols = line.split('\t');
        let name = cols.next().ok_or("missing name")?;
        let body = plain(cols.next().ok_or("missing body")?);
        let attrs = cols.next().unwrap_or_default();
        let time = cols
            .next()
            .filter(|v| !v.is_empty())
            .map(str::parse)
            .transpose()?;
        let document = format!(
            "<!DOCTYPE html>\n<html {attrs}><head><title>{name}</title></head><body>{body}</body></html>\n"
        );
        pages.push(Page {
            name: name.into(),
            time,
            document,
        });
    }
    Ok(pages)
}

struct Run {
    out: PathBuf,
    dui: PathBuf,
    width: u32,
    height: u32,
}
struct Frame {
    name: String,
    model: PathBuf,
}

fn option(key: &str) -> Option<String> {
    env::args().skip_while(|s| s != key).nth(1)
}
fn path(key: &str, default: &str) -> Result<PathBuf> {
    Ok(std::path::absolute(
        option(key).as_deref().unwrap_or(default),
    )?)
}

fn copy_tree(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn main() -> Result {
    let mut pages = html_pages(&fs::read_to_string(path(
        "--pages",
        &format!("{ROOT}/fixtures/html-defaults/pages.tsv"),
    )?)?)?;
    if let Some(filter) = option("--filter") {
        pages.retain(|p| {
            filter
                .split(',')
                .any(|s| !s.is_empty() && p.name.contains(s))
        })
    }
    let run = Run {
        out: path("--out", &format!("{ROOT}/target/html-defaults"))?,
        dui: path("--dui", "target/debug/dui")?,
        width: option("--width").unwrap_or_else(|| "390".into()).parse()?,
        height: option("--height").unwrap_or_else(|| "260".into()).parse()?,
    };
    let out = &run.out;
    let tool = path("--tool", &format!("{ROOT}/target/debug/draw-models"))?;
    let color = option("--color").unwrap_or_else(|| "24".into()).parse()?;
    let pixels = option("--pixels").unwrap_or_else(|| "8".into()).parse()?;
    fs::create_dir_all(out)?;
    // Keep unrelated files in --out. Each comparison gets a clean project and archive.
    let work = tempfile::tempdir_in(out)?;
    for dir in ["models", "dui", "chrome", "home", "project/pages"] {
        fs::create_dir_all(work.path().join(dir))?;
    }
    if let Some(assets) = option("--assets") {
        let dir = Path::new(&assets);
        copy_tree(
            dir,
            &work
                .path()
                .join("project/pages")
                .join(dir.file_name().ok_or("invalid assets directory")?),
        )?;
    }
    for page in &pages {
        if page.name.is_empty() || Path::new(&page.name).file_name() != Some(page.name.as_ref()) {
            return Err("invalid page name".into());
        }
        let file = page.file(work.path());
        fs::create_dir_all(file.parent().ok_or("missing parent")?)?;
        fs::write(file, &page.document)?;
    }
    let frames = run.expand(work.path(), &pages)?;
    let jobs = frames
        .iter()
        .map(|f| {
            format!(
                "{}\t{}\t{}\t{}",
                f.model.display(),
                work.path().join(format!("dui/{}.png", f.name)).display(),
                run.width,
                run.height
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let list = work.path().join("dui.tsv");
    fs::write(&list, jobs)?;
    if !Command::new(tool).arg(list).status()?.success() {
        return Err("draw-models failed".into());
    }
    run.capture(work.path(), &pages)?;
    let rows = frames
        .iter()
        .map(|f| f.compare(work.path(), color, pixels))
        .collect::<Vec<_>>();
    for dir in ["models", "chrome", "dui", "project"] {
        copy_tree(&work.path().join(dir), &out.join(dir))?;
    }
    if let Some(file) = option("--json") {
        fs::write(file, format!("{}\n", json!(rows)))?;
    }
    let equal = rows.iter().filter(|r| r["equal"] == true).count();
    println!("{equal} of {} pages are equal to Chrome's", rows.len());
    Ok(())
}

impl Page {
    fn file(&self, dir: &Path) -> PathBuf {
        dir.join(format!("project/pages/{}.html", self.name))
    }
}
impl Frame {
    fn compare(&self, dir: &Path, color: u8, most: i64) -> Value {
        let name = &self.name;
        let mut notes = Vec::new();
        let result = (|| -> Result<_> {
            let file = dir.join(format!("dui/{name}.png.json"));
            {
                let report: Value = serde_json::from_slice(&fs::read(file)?)?;
                if let Some(err) = report["error"].as_str() {
                    return Err(err.into());
                }
                for issue in report["unrenderable"].as_array().into_iter().flatten() {
                    let note = format!(
                        "{}: {}",
                        issue["property"].as_str().unwrap_or_default(),
                        issue["reason"].as_str().unwrap_or_default()
                    );
                    if !notes.contains(&note) {
                        notes.push(note)
                    }
                }
            }
            let read = |side: &str| image::read(&dir.join(format!("{side}/{name}.png")));
            image::difference(&read("dui")?, &read("chrome")?, color)
        })();
        let (pixels, text) = match result {
            Ok((n, s)) => (n as i64, s),
            Err(e) => (-1, e.to_string()),
        };
        let equal = (0..=most).contains(&pixels);
        if !equal {
            println!(
                "{name}\t{text}\t({})",
                if notes.is_empty() {
                    "not reported".into()
                } else {
                    notes.join("; ")
                }
            );
        }
        json!({"name":name,"pixels":pixels,"text":text,"reported":notes,"equal":equal})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_keeps_escaped_characters_and_zero_time() -> Result {
        let pages = html_pages("# header\np\ta\\nb\\t\\\\n\tlang=en\t0\nq\tstatic")?;
        assert_eq!(pages[0].time, Some(0));
        assert!(
            pages[0]
                .document
                .contains("<html lang=en><head><title>p</title></head><body>a\nb\t\\n</body>")
        );
        assert!(pages[1].time.is_none());
        Ok(())
    }

    #[test]
    fn missing_body_is_rejected() {
        assert!(html_pages("no-body").is_err());
    }
}
