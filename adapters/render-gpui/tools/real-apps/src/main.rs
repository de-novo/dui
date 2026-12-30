//! How dui shows real web apps, beside the pictures Chrome takes of the same screens.
//!
//! `real-apps capture SCRIPT LIST`: each line of `LIST` is
//! `URL<TAB>OUT<TAB>WIDTH<TAB>HEIGHT[<TAB>STORAGE[<TAB>MOMENT]]`; writes `OUT.png` and `OUT.json`.
//! `SCRIPT` gives a page the clock and the randomness of dui's execution, `MOMENT` is the
//! milliseconds after which dui shows it. `DUI_CHROME` is the browser.
//!
//! `real-apps compare LIST`: each line is `MODEL<TAB>DUI.png<TAB>CHROME<TAB>OUT.json`, where
//! `DUI.png.json` is the report of `draw-models` with `DUI_DRAW_BOXES`.

mod capture;
mod colors;
mod compare;
mod drawings;
mod ink;
mod model;
mod picture;
mod same_place;
mod words;

use serde_json::{Value, json};
use std::{env, fs, process, time::Duration};

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn target(line: &str) -> Result<capture::Target, String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [url, out, width, height, ref more @ ..] = fields[..] else {
        return Err(format!("bad line {line}"));
    };
    let size = |text: &str| text.parse().map_err(|error| format!("{text}: {error}"));
    let moment = more.get(1).map_or(Ok(0), |text| {
        text.parse()
            .map_err(|error| format!("moment {text}: {error}"))
    })?;
    let storage = more
        .first()
        .map_or(Ok(json!({})), |text| serde_json::from_str(text));
    Ok(capture::Target {
        url: url.to_owned(),
        out: out.to_owned(),
        width: size(width)?,
        height: size(height)?,
        storage: storage.map_err(|error| error.to_string())?,
        moment: Duration::from_millis(moment),
    })
}

fn capture_all(script: &str, list: &str) -> Result<bool, String> {
    let program = env::var("DUI_CHROME").map_err(|_| "DUI_CHROME is not set")?;
    let (script, list) = (read(script)?, read(list)?);
    let mut chrome = dui_chromium::Chrome::start(&program, &["--hide-scrollbars"])?;
    let version = chrome.call(None, "Browser.getVersion", json!({}))?;
    println!("{}", version["product"].as_str().unwrap_or_default());
    let mut good = true;
    for line in list.lines() {
        let target = target(line)?;
        match capture::capture(&mut chrome, &target, &script) {
            Ok(facts) => println!(
                "{} {} {} {}",
                target.out, facts["status"], facts["url"], facts["settle"]
            ),
            Err(error) => {
                good = false;
                println!("{} FAILED {error}", target.out);
            }
        }
    }
    Ok(good)
}

fn compare_all(list: &str) -> Result<bool, String> {
    let mut good = true;
    for line in read(list)?.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [model, dui, chrome, out] = fields[..] else {
            return Err(format!("bad line {line}"));
        };
        let row: Value = compare::compare(model, dui, chrome).unwrap_or_else(|error| {
            good = false;
            json!({ "error": error })
        });
        println!("{out} {} {}", row["share"], row["error"]);
        fs::write(out, row.to_string()).map_err(|error| format!("{out}: {error}"))?;
    }
    Ok(good)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["capture", script, list] => capture_all(script, list),
        ["compare", list] => compare_all(list),
        _ => Err("usage: real-apps capture SCRIPT LIST | real-apps compare LIST".to_owned()),
    };
    match done {
        Ok(good) => process::exit(i32::from(!good)),
        Err(error) => {
            eprintln!("real-apps: {error}");
            process::exit(2);
        }
    }
}
