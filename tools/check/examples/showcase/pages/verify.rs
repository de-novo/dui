//! Explicit Pages verification only. No default product path invokes the browser.
use super::{archive, browser, demo, server};
use crate::{Result, command, files};
use serde_json::{Value, json};
use std::{env, path::PathBuf, process::Command, time::Duration};

fn tool(example: bool, args: &[&str]) -> Result<String> {
    let mut cargo = Command::new("cargo");
    cargo.args(["run", "--quiet", "--locked", "-p", "dui-check"]);
    if example {
        cargo.args(["--example", "viewer-check"]);
    }
    command::output(
        cargo.arg("--").args(args),
        Duration::from_secs(1200),
        64 * 1024 * 1024,
    )
}
pub(crate) fn run(args: &[String]) -> Result {
    let mode = match args {
        [] => "",
        [s] if matches!(
            s.as_str(),
            "--layout-only" | "--pages-only" | "--locale-fixture-only"
        ) =>
        {
            s
        }
        _ => return Err(crate::USAGE.into()),
    };
    let layout = mode == "--layout-only";
    let site = env::var_os("DUI_SITE_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(if layout { "site/dist" } else { "target/pages" }))
        .canonicalize()?;
    let dir = site.join("demo/archive");
    if mode == "--locale-fixture-only" {
        println!("{}", json!(archive::verify(&dir, true)?.summary));
        return Ok(());
    }
    let port = server::start(&site)?;
    let base = format!("http://127.0.0.1:{port}");
    if !layout {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .into();
        let mut res = agent.get(format!("{base}/install")).call()?;
        ensure!(
            res.status() == 200
                && res.body_mut().read_to_vec()?
                    == files::read(std::path::Path::new("scripts/install"))?,
            "The published /install must serve scripts/install byte for byte"
        );
    }
    if !mode.is_empty() {
        println!("{}", json!(browser::pages(&base, &site, layout)?));
        return Ok(());
    }
    let archive = archive::verify(&dir, false)?;
    let path = site.to_str().ok_or("Invalid site path")?;
    let cards = tool(false, &["demo-routes", path])?.trim().parse()?;
    let mut rendered = vec![];
    for size in crate::VIEWPORTS.into_iter().rev() {
        rendered.push(demo::verify(&base, size, cards, &archive)?);
    }
    browser::pages(&base, &site, false)?;
    let dogfood: Value = serde_json::from_str(&tool(true, &["--pages", path, &port.to_string()])?)?;
    println!(
        "{:#}",
        json!({"status":"ok","archives":archive.summary,"rendered":rendered,"dogfood":dogfood})
    );
    Ok(())
}
