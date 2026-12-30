//! Opt-in comparison of motion fixtures with Chrome.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod browser;
mod expand;
#[path = "../gpui-pictures"]
pub mod pictures {
    pub mod image;
}
use pictures::image;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const ROOT: &str = "adapters/render-gpui";

#[derive(Default, Deserialize)]
#[serde(default)]
struct Page {
    name: String,
    html: String,
    css: String,
    script: String,
    times: Vec<u64>,
    becomes: Option<String>,
    progress: Option<f64>,
}
impl Page {
    fn source(&self) -> String {
        let script = if self.script.is_empty() {
            String::new()
        } else {
            format!("<script>{}</script>", self.script)
        };
        format!(
            r#"<!doctype html>
<html lang="en"><head><title>{}</title><style>
html {{ font-family: Arial; color: #111; background: #fff }}
body {{ margin: 0 }}
.a {{ position: absolute; left: 40px; top: 40px; width: 60px; height: 60px; background: #38f }}
{}
</style></head><body>{}{script}</body></html>
"#,
            self.name, self.css, self.html
        )
    }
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
    page: String,
    time: u64,
    notes: Vec<String>,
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
    let file = path("--cases", &format!("{ROOT}/fixtures/motion-cases.json"))?;
    let mut pages: Vec<Page> = serde_json::from_slice(&fs::read(file)?)?;
    if let Some(filter) = option("--filter") {
        pages.retain(|p| {
            filter
                .split(',')
                .any(|s| !s.is_empty() && p.name.contains(s))
        })
    }
    let run = Run {
        out: path("--out", &format!("{ROOT}/target/chrome-motion"))?,
        dui: path("--dui", "target/debug/dui")?,
        width: 240,
        height: 160,
    };
    let out = &run.out;
    let tool = path("--tool", &format!("{ROOT}/target/debug/draw-models"))?;
    let color = option("--color").unwrap_or_else(|| "8".into()).parse()?;
    let pixels = option("--pixels").unwrap_or_else(|| "8".into()).parse()?;
    fs::create_dir_all(out)?;
    // Keep unrelated files in --out. Each comparison gets a clean project and archive.
    let work = tempfile::tempdir_in(out)?;
    for dir in ["models", "dui", "chrome", "home", "pages"] {
        fs::create_dir_all(work.path().join(dir))?;
    }
    for page in &pages {
        if page.name.is_empty() || Path::new(&page.name).file_name() != Some(page.name.as_ref()) {
            return Err("invalid page name".into());
        }
        let file = work
            .path()
            .join("pages")
            .join(&page.name)
            .join("page/index.html");
        fs::create_dir_all(file.parent().ok_or("missing parent")?)?;
        fs::write(file, page.source())?;
    }
    let frames = run.expand(work.path(), &pages)?;
    let jobs = frames
        .iter()
        .filter(|f| f.model.exists())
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
    for dir in ["models", "chrome", "dui", "pages"] {
        copy_tree(&work.path().join(dir), &out.join(dir))?;
    }
    if let Some(file) = option("--json") {
        fs::write(file, format!("{}\n", json!(rows)))?;
    }
    let equal = rows.iter().filter(|r| r["equal"] == true).count();
    let count = pages
        .iter()
        .filter(|p| {
            rows.iter()
                .all(|r| r["page"] != p.name || r["equal"] == true)
        })
        .count();
    println!(
        "{equal} of {} moments and {count} of {} pages are equal to Chrome's",
        rows.len(),
        pages.len()
    );
    Ok(())
}
impl Frame {
    fn compare(&self, dir: &Path, color: u8, most: i64) -> Value {
        let name = &self.name;
        let mut notes = self.notes.clone();
        let result = (|| -> Result<_> {
            let file = dir.join(format!("dui/{name}.png.json"));
            if file.exists() {
                let report: Value = serde_json::from_slice(&fs::read(file)?)?;
                for issue in report["unrenderable"].as_array().into_iter().flatten() {
                    let note = format!(
                        "{}: {}",
                        issue["property"].as_str().unwrap_or_default(),
                        issue["reason"].as_str().unwrap_or_default()
                    );
                    notes.push(note);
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
        let time = self.time;
        if !equal || !notes.is_empty() {
            println!(
                "{name}\t{}\t{}",
                if equal { "equal" } else { &text },
                notes.join("\t")
            );
        }
        json!({"page":self.page,"time":time,"pixels":pixels,"text":text,"open":notes,"equal":equal})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_cases_have_unique_frame_names() -> Result {
        let pages: Vec<Page> = serde_json::from_str(include_str!(
            "../../../../adapters/render-gpui/fixtures/motion-cases.json"
        ))?;
        let mut names = std::collections::HashSet::new();
        for page in &pages {
            assert!(!page.times.is_empty());
            for time in &page.times {
                assert!(names.insert(format!("{}@{time}", page.name)));
            }
        }
        assert_eq!((pages.len(), names.len()), (184, 848));
        Ok(())
    }
}
