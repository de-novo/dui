//! Languages, controls, random values and other platform interfaces.

use crate::expanded::{
    element_with_id, expanded_root, expanded_text_by_id, literal_prop, report_json, style_entries,
    style_length_px,
};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use crate::remote_fixture::generated_sfnt;
use crate::runtime_fixture::runtime_style_script;
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn svg_and_canvas_text_measurements_are_deterministic_and_do_not_throw() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const probe = document.createElementNS('http://www.w3.org/2000/svg', 'g');
probe.setAttribute('data-probe', 'transient');
const text = document.createElementNS('http://www.w3.org/2000/svg', 'text');
text.setAttribute('font-size', '10');
text.textContent = 'Apr 1';
probe.appendChild(text);
svg.appendChild(probe);
root.appendChild(svg);
document.body.appendChild(root);
const box = probe.getBBox();
const length = text.getComputedTextLength();
probe.remove();
const permanent = document.createElementNS('http://www.w3.org/2000/svg', 'g');
const canvas = document.createElement('canvas');
const context = canvas.getContext('2d');
context.font = '12px sans-serif';
permanent.setAttribute('data-box', box.width.toFixed(2));
permanent.setAttribute('data-length', length.toFixed(2));
permanent.setAttribute('data-canvas', context.measureText('Apr 1').width.toFixed(2));
svg.appendChild(permanent);
"#,
    );
    let out = directory.path().join("svg-measurement.json");
    let report = directory.path().join("svg-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-box"), "{expanded}");
    assert!(expanded.contains("23.60"), "{expanded}");
    assert!(expanded.contains("28.32"), "{expanded}");
    assert!(!expanded.contains("transient"), "{expanded}");
    let report = report_json(&report);
    assert!(
        report["layoutBridge"].to_string().contains("deterministic"),
        "{}",
        report["layoutBridge"]
    );
}

#[test]
fn cli_language_reaches_navigator_and_intl_inside_execution() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const text = [
  navigator.language,
  navigator.languages.join(','),
  new Intl.DateTimeFormat().resolvedOptions().locale,
  new Intl.NumberFormat().resolvedOptions().locale,
].join('|');
root.setAttribute('data-language-evidence', text);
root.textContent = text;
document.body.appendChild(root);
"#,
    );
    let out = directory.path().join("language-execution.json");
    let report = directory.path().join("language-execution-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
            "--language",
            "ko-KR",
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("ko-KR|ko-KR|ko-KR|ko-KR"), "{expanded}");
}

#[test]
fn the_page_is_told_one_operating_system_and_the_result_records_it() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const system = navigator.userAgent.match(/\(([^)]*)\)/)[1];
root.textContent = [navigator.platform, navigator.userAgentData.platform, system].join('|');
document.body.appendChild(root);
"#,
    );
    let told = |options: &[&str]| {
        let out = directory.path().join("system.json");
        run_expand(directory.path(), &out, &[&["--execute"], options].concat());
        let text = fs::read_to_string(&out).expect("the result");
        let model: serde_json::Value = serde_json::from_str(&text).expect("a model");
        (text, model["environment"]["operatingSystem"].clone())
    };
    for (name, facts) in [
        ("windows", "Win32|Windows|Windows NT 10.0; Win64; x64"),
        ("linux", "Linux x86_64|Linux|X11; Linux x86_64"),
        ("macos", "MacIntel|macOS|Macintosh; Intel Mac OS X 10_15_7"),
    ] {
        let (text, recorded) = told(&["--operating-system", name]);
        assert!(text.contains(facts), "{name}");
        assert_eq!(recorded, name);
    }
    // Without the option it is the system of this computer, as with the language.
    assert_eq!(told(&[]).1, std::env::consts::OS);
}

#[test]
fn executed_form_control_state_is_observed_with_provenance() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const target = document.createElement('form');
target.innerHTML = `
  <input id="email" type="email" placeholder="you@example.com"><b id="email-mark">e</b>
  <input id="empty" type="text" placeholder="search"><i id="empty-mark">p</i>
  <input id="initial" type="text" value="from markup">
  <input id="agree" type="checkbox"><b id="agree-mark">c</b>
  <input id="mixed" type="checkbox">
  <input id="plain" type="radio" name="r" checked>
  <textarea id="notes">markup text</textarea>
  <select id="pick"><option>a</option><option selected>b</option><option>c</option></select>`;
window.__duiTarget = target;
target.querySelector('#email').value = 'admin@example.com';
target.querySelector('#agree').checked = true;
target.querySelector('#mixed').indeterminate = true;
target.querySelector('#notes').value = 'typed text';
target.querySelector('#pick').selectedIndex = 2;
const style = document.createElement('style');
style.textContent = 'input:checked + b { font-size: 21px; } input:placeholder-shown + b { font-size: 22px; } input:placeholder-shown + i { font-size: 23px; }';
document.head.appendChild(style);
"#,
        ),
    );
    let out = directory.path().join("form-state.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let control = |id: &str, field: &str| {
        let element = element_with_id(&root, id).unwrap_or_else(|| panic!("element #{id}"));
        let prop = format!("data-dui-control-{field}");
        (
            literal_prop(element, &prop).map(str::to_owned),
            literal_prop(element, &format!("{prop}-source")).map(str::to_owned),
        )
    };
    let observed = |value: &str, source: &str| (Some(value.to_owned()), Some(source.to_owned()));
    // Script-set IDL state that no content attribute carries is an observed property.
    assert_eq!(
        control("email", "value"),
        observed("admin@example.com", "property")
    );
    assert_eq!(control("agree", "checked"), observed("true", "property"));
    assert_eq!(
        control("mixed", "indeterminate"),
        observed("true", "property")
    );
    assert_eq!(
        control("notes", "value"),
        observed("typed text", "property")
    );
    assert_eq!(control("pick", "selected-index"), observed("2", "property"));
    // State that the element's own markup already yields is labelled as markup.
    assert_eq!(
        control("initial", "value"),
        observed("from markup", "markup")
    );
    assert_eq!(control("empty", "value"), observed("", "markup"));
    assert_eq!(control("plain", "checked"), observed("true", "markup"));
    assert_eq!(control("mixed", "checked"), observed("false", "markup"));
    let pick = element_with_id(&root, "pick").expect("select");
    let options = pick["children"]
        .as_array()
        .expect("options")
        .iter()
        .filter(|child| child["tag"] == "option")
        .map(|option| {
            (
                literal_prop(option, "data-dui-control-selected").unwrap_or_default(),
                literal_prop(option, "data-dui-control-selected-source").unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        options,
        vec![
            ("false", "markup"),
            ("false", "property"),
            ("true", "property")
        ]
    );
    // The settled state, not the markup, decides :checked and :placeholder-shown.
    let font = |id: &str| {
        let element = element_with_id(&root, id).unwrap_or_else(|| panic!("element #{id}"));
        style_entries(element, "fontSize")
            .into_iter()
            .find_map(style_length_px)
    };
    assert_eq!(
        font("agree-mark"),
        Some(21.0),
        "{}",
        serde_json::to_string_pretty(&element_with_id(&root, "agree-mark")).unwrap_or_default()
    );
    assert_ne!(font("email-mark"), Some(22.0));
    assert_eq!(font("empty-mark"), Some(23.0));

    let static_out = directory.path().join("form-state-static.json");
    let (static_response, _) = run_expand(directory.path(), &static_out, &[]);
    assert_eq!(static_response["execution"]["status"], "off");
    let static_text = fs::read_to_string(&static_out).expect("static output");
    assert!(!static_text.contains("data-dui-control-"));
}

#[test]
fn standard_performance_indexeddb_fonts_and_concurrent_dynamic_imports_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
(async () => {
  const [nav] = performance.getEntriesByType?.('navigation');
  performance.mark('boot-start');
  performance.measure('boot-span', 'boot-start');
  const markCount = performance.getEntriesByName('boot-start', 'mark').length;

  let fontListenerOk = false;
  const onDone = () => {};
  document.fonts.addEventListener('loadingdone', onDone);
  await document.fonts.ready;
  document.fonts.removeEventListener('loadingdone', onDone);
  const face = new FontFace('TestMono', 'url(/assets/test.woff2)');
  await face.load();
  fontListenerOk = document.fonts.status === 'loaded' && face.status === 'loaded';

  const openDb = () => new Promise((resolve, reject) => {
    const req = indexedDB.open('app-kv', 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('kv');
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  const db = await openDb();
  await new Promise((resolve, reject) => {
    const tx = db.transaction('kv', 'readwrite');
    tx.objectStore('kv').put({ theme: 'dark' }, 'prefs');
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  const stored = await new Promise((resolve, reject) => {
    const tx = db.transaction('kv', 'readonly');
    const req = tx.objectStore('kv').get('prefs');
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });

  const [chunkA, chunkB] = await Promise.all([
    import('./shared-chunk.js'),
    import('./shared-chunk.js'),
  ]);

  const root = document.getElementById('root');
  root.replaceChildren();
  const wrapper = document.createElement('div');
  const summary = document.createElement('p');
  summary.id = 'runtime-summary';
  summary.textContent = `nav=${nav?.type} marks=${markCount} fonts=${fontListenerOk} idb=${stored?.theme} chunk=${chunkA.value === chunkB.value ? chunkA.value : 'mismatch'}`;
  wrapper.appendChild(summary);
  root.appendChild(wrapper);
})();
"#,
    );
    fs::write(
        directory.path().join("project/dist/assets/shared-chunk.js"),
        "export const value = 'loaded-once';\n",
    )
    .expect("shared dynamic chunk");
    fs::write(
        directory.path().join("project/dist/assets/test.woff2"),
        generated_sfnt(420),
    )
    .expect("generated local font");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="splash">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");

    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let components = model["components"]
        .as_array_mut()
        .expect("components array");
    let login = components
        .iter_mut()
        .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        .expect("login component");
    login["root"]["tag"] = serde_json::json!("Switch");
    login["root"]["module"] = serde_json::json!("ui-runtime");
    model["screens"] = serde_json::json!([{
        "id": "route:/demo",
        "name": "Demo",
        "route": "/demo",
        "component": "src/routes/login.tsx#LoginCard",
        "origin": "syntax",
        "location": {"file": "src/routes/login.tsx", "line": 1, "column": 1, "start": 0, "end": 10}
    }]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("updated model json"),
    )
    .expect("write updated model");

    let out = directory.path().join("standard-apis.json");
    let report_path = directory.path().join("standard-apis-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded = fs::read_to_string(&out).expect("expanded output");
    let summary = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "runtime-summary",
    )
    .expect("runtime summary text");
    assert_eq!(
        summary, "nav=navigate marks=1 fonts=true idb=dark chunk=loaded-once",
        "unexpected summary: {summary}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true, "{report}");
    assert_eq!(
        report["mount"]["initialShellMarkupReplaced"], true,
        "{report}"
    );
}

#[test]
fn crypto_random_values_and_random_uuid_are_seeded_and_deterministic() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const p = document.createElement('p');
p.id = 'crypto-summary';
const u1 = crypto.randomUUID();
const u2 = crypto.randomUUID();
const bytes = crypto.getRandomValues(new Uint8Array(8));
const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
let floatErr = 'none';
try {
  crypto.getRandomValues(new Float32Array(2));
} catch (error) {
  floatErr = error?.name ?? 'unknown';
}
let quotaErr = 'none';
try {
  crypto.getRandomValues(new Uint8Array(65537));
} catch (error) {
  quotaErr = error?.name ?? 'unknown';
}
p.textContent = `u1=${u1} u2=${u2} hex=${hex} float=${floatErr} quota=${quotaErr}`;
main.appendChild(p);
document.getElementById('root').appendChild(main);
"#,
    );

    let mut summaries = Vec::new();
    for run in 0..2 {
        let out = directory.path().join(format!("crypto-{run}.json"));
        let home = directory.path().join(format!("home-{run}"));
        fs::create_dir_all(&home).expect("isolated home");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", &home)
            .arg("expand")
            .arg(directory.path().join("model/source-model.json"))
            .arg("--component")
            .arg("src/routes/login.tsx#LoginCard")
            .arg("--inputs")
            .arg(directory.path().join("inputs.json"))
            .arg("--width")
            .arg("390")
            .arg("--height")
            .arg("844")
            .arg("--out")
            .arg(&out)
            .arg("--execute")
            .output()
            .expect("dui expand runs");
        let response: Value =
            serde_json::from_slice(&output.stdout).expect("json response from dui expand");
        assert_eq!(response["status"], "ok", "{response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded output");
        let summary = expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "crypto-summary",
        )
        .expect("crypto summary");
        summaries.push(summary);
    }

    assert_eq!(
        summaries[0], summaries[1],
        "seeded crypto must be deterministic across uncached runs"
    );
    assert!(
        summaries[0].contains("float=TypeMismatchError")
            && summaries[0].contains("quota=QuotaExceededError"),
        "unexpected error validation: {}",
        summaries[0]
    );
    let parts: Vec<&str> = summaries[0].split(' ').collect();
    let u1 = parts[0].strip_prefix("u1=").expect("u1");
    let u2 = parts[1].strip_prefix("u2=").expect("u2");
    assert_eq!(u1.len(), 36, "{u1}");
    assert_eq!(u1.as_bytes()[14], b'4', "UUID v4 version nibble: {u1}");
    assert!(
        matches!(u1.as_bytes()[19], b'8' | b'9' | b'a' | b'b'),
        "UUID v4 variant nibble: {u1}"
    );
    assert_ne!(u1, u2, "sequential randomUUID calls must advance the PRNG");
}
