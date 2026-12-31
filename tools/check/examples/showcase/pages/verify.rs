//! Verify the built pages, the staged pages or the whole staged demo in Chrome. Only an explicit
//! command starts it.
use super::{archive, browser, demo, server};
use crate::{Result, VIEWPORTS, command, files, repository};
use serde_json::{Value, json};
use std::{path::Path, process::Command, thread, time::Duration};

fn tool(args: &[&str]) -> Result<String> {
    command::output(
        Command::new("cargo")
            .args(["run", "--quiet", "--locked", "-p", "dui-check"])
            .args(args)
            .current_dir(repository()),
        Duration::from_secs(1200),
        64 * 1024 * 1024,
    )
}

fn installer(base: &str) -> Result {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let mut reply = agent.get(format!("{base}/install")).call()?;
    ensure!(
        reply.status() == 200
            && reply.body_mut().read_to_vec()?
                == files::read(&repository().join("scripts/install"))?,
        "The published /install must serve scripts/install byte for byte"
    );
    Ok(())
}

pub(crate) fn run(args: &[String]) -> Result {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (site, layout, full) = match args[..] {
        [site] => (site, false, true),
        ["--layout-only", site] => (site, true, false),
        ["--pages-only", site] => (site, false, false),
        _ => return Err(crate::USAGE.into()),
    };
    let root = Path::new(site).canonicalize()?;
    let port = server::start(&root)?;
    let base = format!("http://127.0.0.1:{port}");
    let site = browser::Site {
        base: &base,
        root: &root,
        demo: !layout,
    };
    if !layout {
        // The files show this at once. The browser would only find it at the first link.
        server::local(&root, "/demo/").map_err(|error| format!("Missing demo: {error}"))?;
        installer(&base)?;
    }
    if !full {
        println!("{}", json!(browser::check(site)?));
        return Ok(());
    }
    // The models take 2 GB. The allocator returns that when their thread ends, before Chrome starts.
    let archive = thread::scope(|scope| {
        let work =
            || archive::verify(&root.join("demo/archive")).map_err(|error| error.to_string());
        let work = scope.spawn(work).join();
        work.map_err(|_| "The archive check panicked".to_owned())?
    })?;
    let path = root.to_str().ok_or("Invalid site path")?;
    let cards = tool(&["--", "demo-routes", path])?.trim().parse()?;
    let mut rendered = vec![];
    for size in VIEWPORTS.into_iter().rev() {
        rendered.push(demo::verify(&base, size, cards, &archive)?);
    }
    browser::check(site)?;
    let audit = tool(&[
        "--example",
        "viewer-check",
        "--",
        "--pages",
        path,
        &port.to_string(),
    ])?;
    let audit: Value = serde_json::from_str(&audit)?;
    println!(
        "{:#}",
        json!({"status":"ok","archives":archive.summary,"rendered":rendered,"dogfood":audit})
    );
    Ok(())
}
