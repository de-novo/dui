//! The same application input runs in the worker and Chrome.
use super::*;
use std::{collections::BTreeMap, path::PathBuf, process::Command};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const HTML: &str = r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>Determinism parity</title></head>
<body>
  <main id="app"></main>
  <script>
    const out = document.getElementById('app');
    const now = Date.now();
    const iso = new Date().toISOString();
    const perf = performance.now();
    const randValues = [Math.random(), Math.random(), Math.random(), Math.random(), Math.random()];
    const bytes = Array.from(crypto.getRandomValues(new Uint8Array(8)))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
    const uuid = crypto.randomUUID();
    const dateFmt = new Intl.DateTimeFormat(undefined, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    }).format(new Date());
    const numFmt = new Intl.NumberFormat(undefined, {
      style: 'currency',
      currency: 'USD',
    }).format(1234.56);
    const refused = (action) => {
      try { action(); return 'accepted'; } catch (error) { return error.name + ': ' + error.message; }
    };
    const rowCount = 10 + Math.floor(Math.random() * 15);
    const fields = {
      now: String(now),
      iso,
      perf: String(perf),
      rands: randValues.map((v) => v.toFixed(12)).join(','),
      bytes,
      uuid,
      dateFmt,
      numFmt,
      navLang: navigator.language,
      languages: Array.from(navigator.languages).join(),
      processors: String(navigator.hardwareConcurrency),
      origin: String(performance.timeOrigin),
      date: Date(),
      explicit: new Date(1735689600001).toISOString(),
      refused: [
        refused(() => crypto.getRandomValues([1])),
        refused(() => crypto.getRandomValues(new Float32Array(2))),
        refused(() => crypto.getRandomValues(new Uint8Array(65537))),
      ].join(' | '),
      rowCount: String(rowCount),
    };
    for (const [key, value] of Object.entries(fields)) {
      const p = document.createElement('p');
      p.id = 'field-' + key;
      p.textContent = value;
      out.appendChild(p);
    }
    const ul = document.createElement('ul');
    ul.id = 'rows';
    for (let i = 0; i < rowCount; i += 1) {
      const li = document.createElement('li');
      li.textContent = 'row-' + i + '-' + Math.floor(Math.random() * 1000);
      ul.appendChild(li);
    }
    out.appendChild(ul);
  </script>
</body>
</html>"#;

fn collect(node: &Value, fields: &mut BTreeMap<String, String>) {
    let children = node["children"].as_array().into_iter().flatten();
    if node["kind"] == "element"
        && let Some(id) = node["attributes"]["id"].as_str()
    {
        let text = children
            .clone()
            .filter(|c| c["kind"] == "text")
            .filter_map(|c| c["value"].as_str().or_else(|| c["text"].as_str()))
            .collect::<String>();
        fields.insert(id.to_owned(), text.trim().to_owned());
    }
    for child in children {
        collect(child, fields);
    }
}

#[test]
#[ignore = "explicit Chrome comparison via npm run test:oracle-alignment"]
fn worker_and_chrome_read_identical_inputs() -> Result {
    if chrome::find().is_err() {
        eprintln!("SKIP Chrome parity: set DUI_CHROMIUM to a Chrome executable");
        return Ok(());
    }
    let stage = tempfile::tempdir()?;
    let root = stage.path();
    let html = root.join("index.html");
    fs::write(&html, HTML)?;
    for (locale, posix) in [("en-US", "en_US.UTF-8"), ("ko-KR", "ko_KR.UTF-8")] {
        let state = root.join(format!("state-{locale}.json"));
        let output = root.join(format!("worker-{locale}.json"));
        fs::write(
            &state,
            json!({"environment":{"language":locale}}).to_string(),
        )?;
        let result = Command::new("node")
            .current_dir(repository())
            .arg("adapters/browserless-execute/worker.mjs")
            .arg("--html")
            .arg(&html)
            .arg("--root")
            .arg(root)
            .arg("--state-json")
            .arg(state)
            .args(["--document-scripts", "--out"])
            .arg(&output)
            .env("TZ", "UTC")
            .env("LC_ALL", posix)
            .env("LANG", posix)
            .output()?;
        if !result.status.success() {
            return Err(format!("worker failed: {result:?}").into());
        }
        let worker: Value = serde_json::from_slice(&fs::read(output)?)?;
        let out = root.join(format!("chrome-{locale}.json"));
        let args = [
            "--capture",
            "--html",
            html.to_str().ok_or("invalid HTML path")?,
            "--root",
            root.to_str().ok_or("invalid root")?,
            "--width",
            "800",
            "--height",
            "600",
            "--locale",
            locale,
            "--timezone",
            "UTC",
            "--ui-language",
            locale,
            "--settle-ms",
            "120",
            "--out",
            out.to_str().ok_or("invalid output path")?,
        ];
        run(Options::parse(args.into_iter().map(str::to_owned))?)?;
        let dump: Value = serde_json::from_slice(&fs::read(out)?)?;
        for record in [&worker["determinism"], &dump["determinism"]] {
            assert_eq!(record["schemaVersion"], 1);
            assert_eq!(record["fixedNow"], inputs::dui_epoch() as i64);
            assert_eq!(record["seed"], inputs::dui_default_seed());
            assert_eq!(record["locale"], locale);
            assert_eq!(record["timezone"], "UTC");
        }
        assert!(
            worker["determinism"]["clockReads"]
                .as_u64()
                .is_some_and(|n| n >= 3)
        );
        assert!(
            worker["determinism"]["randomReads"]
                .as_u64()
                .is_some_and(|n| n >= 8)
        );
        assert_eq!(dump["determinism"]["uiLanguage"], locale);
        assert_eq!(
            dump["determinism"].get("fontMinimums"),
            options::minimums(env::consts::OS, locale)?.as_ref()
        );
        let mut expected = BTreeMap::new();
        collect(&worker["tree"], &mut expected);
        let elements = dump["elements"]
            .as_array()
            .ok_or("missing Chrome elements")?;
        for key in [
            "now",
            "iso",
            "perf",
            "rands",
            "bytes",
            "uuid",
            "dateFmt",
            "numFmt",
            "navLang",
            "rowCount",
            "languages",
            "processors",
            "origin",
            "date",
            "explicit",
            "refused",
        ] {
            let id = format!("field-{key}");
            let el = elements
                .iter()
                .find(|el| el["id"] == id)
                .ok_or_else(|| format!("missing Chrome {id}"))?;
            assert_eq!(
                el["text"]["own"].as_str(),
                Some(
                    expected
                        .get(&id)
                        .ok_or_else(|| format!("missing worker {id}"))?
                        .as_str()
                ),
                "{locale} {id}"
            );
        }
        assert_eq!(
            elements.iter().filter(|el| el["tag"] == "li").count(),
            expected["field-rowCount"].parse::<usize>()?
        );
    }
    Ok(())
}
