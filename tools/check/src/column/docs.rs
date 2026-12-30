use super::{COLUMN, verdicts};
use crate::Result;
use serde_json::Value;
use std::{collections::BTreeMap, fs};

#[derive(Default)]
struct Counts {
    proven: usize,
    host_proven: usize,
    differs: usize,
    failed: usize,
    equality_only: usize,
    chrome: usize,
    web_not_drawn: usize,
    web_unproven: usize,
    placeholder: usize,
    properties: BTreeMap<String, usize>,
}

fn counts(cells: &[Value]) -> Result<Counts> {
    let mut c = Counts::default();
    for cell in cells {
        let fixture = cell["fixture"].as_str().unwrap_or_default();
        let detail = cell["detail"].as_str().unwrap_or_default();
        match (cell["status"].as_str(), cell["reason"].as_str()) {
            (Some("supported"), _) if fixture.starts_with("adapters/render-web/") => c.proven += 1,
            (Some("supported"), _)
                if fixture.starts_with("rules/controls/")
                    || matches!(
                        fixture,
                        super::APPLE_METRICS
                            | super::arrows::FIXTURE
                            | super::apple_controls::FIXTURE
                            | super::apple_controls::BLENDS
                            | super::shape_controls::SHAPES
                            | super::shape_controls::FORMS
                            | super::shape_controls::SCORES
                            | super::apple_safe::DIRECT
                            | super::apple_safe::EDGES
                            | super::apple_safe::METRICS
                            | super::CATALYST_METRICS
                            | super::COMPOSE_METRICS
                    ) =>
            {
                c.host_proven += 1
            }
            (_, Some("picture-check-failed")) => c.failed += 1,
            (_, Some(super::EQUALITY_ONLY)) => c.equality_only += 1,
            (_, Some("assertion-failed")) => {
                c.differs += 1;
                let id = cell["cell"].as_str().ok_or("missing cell")?;
                *c.properties
                    .entry(id.split('=').next().unwrap_or(id).into())
                    .or_default() += 1;
            }
            (_, Some(super::NO_PROOF)) if detail.starts_with("Chrome cannot draw") => c.chrome += 1,
            (_, Some(super::NO_PROOF)) if detail.starts_with("the web renderer does not draw") => {
                c.web_not_drawn += 1
            }
            (_, Some(super::NO_PROOF)) if detail.starts_with("the web renderer's picture") => {
                c.web_unproven += 1
            }
            (_, Some("placeholder-only")) => c.placeholder += 1,
            _ => return Err("a GPUI column row has a result the docs do not name".into()),
        }
    }
    Ok(c)
}

fn replace(text: &mut String, name: &str, part: &str, file: &str) -> Result {
    let start = format!("<!-- gpui-column:{name}:start -->");
    let end = format!("<!-- gpui-column:{name}:end -->");
    if let Some((i, j)) = text.find(&start).zip(text.find(&end))
        && i < j
        && text.matches(&start).count() == 1
        && text.matches(&end).count() == 1
    {
        text.replace_range(i + start.len()..j, &format!("\n{part}\n"));
        return Ok(());
    }
    Err(format!("{file} needs one {start} … {end} part").into())
}

pub fn update(check: bool) -> Result {
    let column: Value = serde_json::from_slice(&fs::read(COLUMN)?)?;
    let cells = column["cells"].as_array().ok_or("missing cells")?;
    let total = cells.len();
    let Counts {
        proven,
        host_proven,
        differs,
        failed,
        equality_only,
        chrome,
        web_not_drawn,
        web_unproven,
        placeholder,
        properties,
    } = counts(cells)?;
    let all_proven = proven + host_proven;
    let not_proven = chrome + web_not_drawn + web_unproven;
    let verdicts = verdicts()?;
    let browser = verdicts.chrome;
    let options = verdicts.options.join(" ");
    let mut props = properties.into_iter().collect::<Vec<_>>();
    props.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let rows = props
        .iter()
        .take(20)
        .map(|(key, n)| format!("| `{key}` | {n} |"))
        .collect::<Vec<_>>()
        .join("\n");
    let commands = format!(include_str!("commands.md"), options = options);
    macro_rules! page {
        ($lang:literal,$empty:literal) => {{
            let differences = if rows.is_empty() {
                $empty.to_owned()
            } else {
                format!(include_str!(concat!($lang, "-differences.md")), rows = rows)
            };
            (
                $lang,
                format!(
                    include_str!(concat!($lang, ".md")),
                    total = total,
                    proven = proven,
                    host_proven = host_proven,
                    all_proven = all_proven,
                    differs = differs,
                    failed = failed,
                    equality_only = equality_only,
                    not_proven = not_proven,
                    placeholder = placeholder,
                    chrome = chrome,
                    web_not_drawn = web_not_drawn,
                    web_unproven = web_unproven,
                    browser = browser,
                    options = options,
                    differences = differences.trim_end()
                ),
            )
        }};
    }
    let mut stale = vec![];
    for (language, parts) in [
        page!("en", "No cell's picture differs from Chrome's."),
        page!("ko", "Chrome 그림과 다른 셀은 없습니다."),
        page!("zh-CN", "没有单元的图片与 Chrome 的不同。"),
    ] {
        let file = format!("docs/{language}/render-gpui.md");
        let original = fs::read_to_string(&file)?;
        let mut text = original.clone();
        let (status, results) = parts
            .trim_end()
            .split_once("\n\n")
            .ok_or("missing results")?;
        for (name, body) in [
            ("status", status),
            ("results", results),
            ("commands", commands.trim_end()),
        ] {
            replace(&mut text, name, body, &file)?;
        }
        if text != original {
            if check {
                stale.push(file)
            } else {
                fs::write(file, text)?
            }
        }
    }
    if !stale.is_empty() {
        return Err(format!(
            "GPUI docs drift: {}. Run npm run docs:column",
            stale.join(", ")
        )
        .into());
    }
    println!(
        "{} GPUI docs: {all_proven}/{total} proven, {host_proven} by platform hosts",
        if check { "checked" } else { "updated" }
    );
    Ok(())
}

#[test]
fn markers_are_unique_and_replacement_is_idempotent() -> Result {
    let mut text =
        "outside<!-- gpui-column:x:start -->old<!-- gpui-column:x:end -->outside".to_owned();
    replace(&mut text, "x", "new", "demo")?;
    let expected = "outside<!-- gpui-column:x:start -->\nnew\n<!-- gpui-column:x:end -->outside";
    assert_eq!(text, expected);
    replace(&mut text, "x", "new", "demo")?;
    assert_eq!(text, expected);
    assert!(replace(&mut text, "missing", "new", "demo").is_err());
    text.push_str("<!-- gpui-column:x:start -->");
    assert!(replace(&mut text, "x", "new", "demo").is_err());
    Ok(())
}

#[test]
fn compose_host_facts_count_but_replay_records_do_not() -> Result {
    let row = |fixture: &str| serde_json::json!({"status": "supported", "fixture": fixture});
    let measured = counts(&[row(super::COMPOSE_METRICS)])?;
    assert_eq!(measured.host_proven, 1);
    assert_eq!(measured.proven, 0);
    assert!(
        counts(&[row(
            ".github/pr-evidence/compose-style-controls/results/replay.json"
        )])
        .is_err()
    );
    Ok(())
}
