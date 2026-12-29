//! Generate static links so the gallery works before any JavaScript has loaded.
use crate::{Result, args::Args, catalog, catalog::Project, files, repository};
use serde::Serialize;
use std::{fmt::Write, fs, path::Path};

const GRID: &str = "        <div class=\"oss-grid\">";
const NOTE: &str = "        <p class=\"license-note\">";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    key: String,
    name: String,
    project: String,
    repo: String,
    commit: String,
    license: String,
    license_sha256: String,
    copyright: String,
    route: String,
    stack: String,
    canvas: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    canvas_only: bool,
    notice: String,
}

fn entry(spec: Project, root: &Path) -> Result<Entry> {
    let license = files::read(
        &root
            .join("fixtures/showcase")
            .join(&spec.key)
            .join("LICENSE"),
    )?;
    let license = String::from_utf8(license)?;
    let copyright: Vec<_> = license
        .lines()
        .filter(|line| {
            line.trim()
                .get(..9)
                .is_some_and(|start| start.eq_ignore_ascii_case("copyright"))
        })
        .collect();
    Ok(Entry {
        repo: format!("https://github.com/{}", spec.project),
        notice: format!("./demo/archive/{}/LICENSE", spec.key),
        copyright: copyright.join(" "),
        canvas: spec.archive.is_some() || spec.canvas_sha256.is_some(),
        canvas_only: spec.canvas_sha256.is_some(),
        key: spec.key,
        name: spec.name,
        project: spec.project,
        commit: spec.commit,
        license: spec.license,
        license_sha256: spec.license_sha256,
        route: spec.route,
        stack: spec.stack,
    })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn card(out: &mut String, entry: &Entry) -> Result {
    let Entry {
        key,
        repo,
        commit,
        notice,
        ..
    } = entry;
    let [name, stack, route] = [&entry.name, &entry.stack, &entry.route].map(|s| escape(s));
    let short = &commit[..8];
    write!(
        out,
        r#"          <article class="card oss-card">
            <div class="oss-top">
              <h3>{name}</h3>
              <a class="oss-repo" href="{notice}">MIT</a>
            </div>
            <p class="oss-stack">{stack}</p>
            <p><a class="oss-repo" href="{repo}/tree/{commit}">{short}</a> · <code>{route}</code></p>
            <div class="oss-actions">
              "#
    )?;
    if entry.canvas_only {
        write!(
            out,
            r#"<a class="btn btn-primary" href="./demo/?run={key}" data-phone-width="390" data-i18n="ossCanvas">Open canvas</a>"#
        )?;
    } else {
        write!(
            out,
            r#"<a class="btn btn-primary" href="./demo/?run={key}&amp;view=compare" data-i18n="ossCompare">Compare screens</a>"#
        )?;
        if entry.canvas {
            write!(
                out,
                "\n              <a class=\"oss-repo\" href=\"./demo/?run={key}\" data-i18n=\"ossCanvas\">Open canvas</a>"
            )?;
        }
    }
    out.push_str("\n            </div>\n          </article>\n");
    Ok(())
}

/// The gallery page with its cards replaced, and the public license list.
fn generate(specs: Vec<Project>, root: &Path, page: &str) -> Result<(String, String)> {
    let entries = specs
        .into_iter()
        .map(|spec| entry(spec, root))
        .collect::<Result<Vec<_>>>()?;
    let start = page.find(GRID).ok_or("Missing showcase gallery")?;
    let end = page
        .get(start..)
        .and_then(|rest| rest.find(NOTE))
        .ok_or("Missing showcase license note")?;
    let (before, rest) = page.split_at(start);
    let mut html = format!("{before}{GRID}\n");
    for entry in &entries {
        card(&mut html, entry)?;
    }
    html.push_str("        </div>\n");
    html.push_str(rest.split_at(end).1);
    Ok((html, files::pretty(&entries)?))
}

fn sync(path: &Path, value: &str, check: bool) -> Result {
    if !check {
        return Ok(fs::write(path, value)?);
    }
    ensure!(
        files::read(path)? == value.as_bytes(),
        "Run cargo run -p dui-check --example showcase -- site to update {}",
        path.display()
    );
    Ok(())
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(args, &[], &["check"])?;
    ensure!(args.rest.is_empty(), "{}", crate::USAGE);
    let root = repository();
    let public = root.join("site/public");
    let page = public.join("showcase.html");
    let current = String::from_utf8(files::read(&page)?)?;
    let (html, licenses) = generate(catalog::projects()?, &root, &current)?;
    sync(&page, &html, args.flag("check"))?;
    sync(
        &public.join("showcase-licenses.json"),
        &licenses,
        args.flag("check"),
    )
}
