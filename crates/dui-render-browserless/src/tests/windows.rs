//! Exercise the actual built worker, including frame realms and virtual tasks.
use super::{BrowserlessExecutionJob, BrowserlessRenderer};
use dui_ports::Renderer as _;
use serde_json::{Value, json};
use std::fs;

#[track_caller]
fn run(page: &str, files: &[(&str, &str)], state: Value, boxes: Option<Value>) -> Value {
    let root = tempfile::tempdir().expect("artifact root");
    let html = root.path().join("index.html");
    fs::write(&html, page).expect("document");
    for (file, body) in files {
        let path = root.path().join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, body).expect("resource");
    }
    let measurement_feedback = boxes.map(|boxes| {
        let file = root.path().join("measurements.json");
        fs::write(&file, json!({"round":1,"boxes":boxes}).to_string()).expect("measurements");
        file
    });
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().into(),
            html,
            base_url: "https://generated.example/".into(),
            state,
            document_scripts: true,
            measurement_feedback,
            probe_global: Some("__probe".into()),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute")
        .output;
    assert_eq!(output["errors"], json!([]));
    assert_eq!(output["completedWithoutFatalError"], true);
    output
}

fn result(output: &Value) -> &str {
    output["tree"]["children"]
        .as_array()
        .expect("root")
        .iter()
        .find(|n| n["tag"] == "body")
        .expect("body")["attributes"]["data-result"]
        .as_str()
        .expect("result")
}
fn read(output: &Value) -> Value {
    serde_json::from_str(result(output)).expect("recorded facts")
}
const FRAMES: &str = r##"
  document.body.insertAdjacentHTML('beforeend', '<iframe></iframe>');
  const parsed = document.querySelector('iframe').contentWindow;
  const created = document.body.appendChild(document.createElement('iframe')).contentWindow;
  const nested = created.document.body.appendChild(created.document.createElement('iframe')).contentWindow;
  const all = [parsed, created, nested];"##;
fn evaluate(script: &str, files: &[(&str, &str)]) -> Value {
    let page = format!(
        "<!doctype html><body><script>(async()=>{{{FRAMES}{script}}})().then(value=>window.__probe=value)</script></body>"
    );
    run(&page, files, json!({}), None)["probe"].clone()
}

#[test]
fn interfaces_and_no_application_globals() {
    let value = evaluate(
        r##"
    const application = window.applicationGlobal = class {};
    const names = ['IntersectionObserver', 'ResizeObserver', 'MessageChannel', 'ReadableStream', 'CompressionStream',
      'Request', 'Response', 'fetch', 'structuredClone', 'requestIdleCallback', 'DOMMatrix', 'Path2D',
      'FontFace', 'indexedDB', 'EventSource', 'Worker'];
    return {
      missing: all.map((frame) => names.filter((name) => !(name in frame))),
      leaked: all.some((frame) => 'applicationGlobal' in frame),
      own: all.every((frame) => frame.HTMLElement !== HTMLElement && frame.document !== document),
      requests: all.every((frame) => frame.XMLHttpRequest.prototype instanceof XMLHttpRequest && frame.WebSocket === WebSocket),
      streams: await Promise.all(all.map((frame) => new Response(new frame.Blob(['a']).stream()).text())),
      enumerable: Object.keys(created).filter((name) => names.includes(name)),
      message: await new Promise((resolve) => {
        const { port1, port2 } = new created.MessageChannel();
        port1.onmessage = ({ data }) => resolve(data);
        port2.postMessage('received');
      }),
    };"##,
        &[],
    );
    assert_eq!(
        value,
        json!({"missing":[[],[],[]],"leaked":false,"own":true,"requests":true,"streams":["a","a","a"],"enumerable":[],"message":"received"})
    );
}

#[test]
fn relative_requests() {
    let page = r##"<!doctype html><body><iframe src="/folder/page.html"></iframe><script>
    addEventListener('load', async () => {
      const frame = document.querySelector('iframe').contentWindow;
      const answer = await frame.fetch('data.json');
      const request = new frame.XMLHttpRequest();
      request.open('GET', 'data.json');
      request.send();
      await new Promise((resolve) => { request.onload = resolve; });
      document.body.dataset.result = [frame.location.pathname, await answer.text(), request.responseText].join(' ');
    });
  </script></body>"##;
    let output = run(
        page,
        &[
            ("folder/page.html", "<!doctype html><body></body>"),
            ("folder/data.json", r#"{"from":"folder"}"#),
        ],
        json!({}),
        None,
    );
    assert_eq!(
        result(&output),
        r#"/folder/page.html {"from":"folder"} {"from":"folder"}"#
    );
    let requests: Vec<_> = output["network"]["answered"]
        .as_array()
        .expect("requests")
        .iter()
        .filter(|r| r["url"].as_str().is_some_and(|u| u.ends_with(".json")))
        .map(|r| (&r["type"], &r["url"]))
        .collect();
    assert_eq!(requests.len(), 2);
    for ((kind, url), expected) in requests.into_iter().zip(["fetch", "XMLHttpRequest"]) {
        assert_eq!(kind, expected);
        assert_eq!(url, "https://generated.example/folder/data.json");
    }
}

#[test]
fn recursive_frame_stops() {
    let page = r##"<!doctype html><body><iframe src="/index.html"></iframe><script>
    addEventListener('load', () => {
      if (parent !== window) return;
      const pages = [];
      for (let view = window; view; view = view.frames[0]) pages.push(view.document.querySelectorAll('iframe').length);
      document.body.dataset.result = pages.join(' ');
    });
  </script></body>"##;
    assert_eq!(result(&run(page, &[], json!({}), None)), "1 1 1 0");
}

#[test]
fn messages_keep_order_and_sender() {
    let value = evaluate(
        r##"
    const received = [];
    for (const frame of all) frame.addEventListener('message', (event) => received.push([
      event.data.text, event.origin === location.origin, event.source === window, event.ports.length, event.data === message, performance.now(),
    ]));
    const message = { text: 'hello' };
    const sent = performance.now();
    setTimeout(() => received.push('timer'), 0);
    for (const frame of all) frame.postMessage(message, '*');
    created.postMessage(message, 'https://another.example');
    created.postMessage(message, location.origin);
    await new Promise((resolve) => setTimeout(resolve, 5));
    return received.map((row) => Array.isArray(row) ? [...row.slice(0, 5), row[5] === sent] : row);
  "##,
        &[],
    );
    let mut expected = vec![json!("timer")];
    expected.extend(vec![json!(["hello", true, true, 0, false, true]); 4]);
    assert_eq!(value, Value::Array(expected));
}

#[test]
fn text_popovers_and_animations() {
    let value = evaluate(
        r##"
    return all.map((frame) => {
      const host = frame.document.createElement('p');
      host.innerText = 'one\ntwo';
      const menu = frame.document.body.appendChild(frame.document.createElement('div'));
      menu.popover = 'manual';
      menu.showPopover();
      const shown = menu.matches(':popover-open');
      menu.hidePopover();
      return [host.innerHTML, host.innerText, host.firstChild.ownerDocument === frame.document, shown, menu.matches(':popover-open'),
        typeof host.animate, host.getAnimations().length, typeof host.scrollIntoView];
    });
  "##,
        &[],
    );
    assert_eq!(
        value,
        Value::Array(vec![
            json!([
                "one<br>two",
                "onetwo",
                true,
                true,
                false,
                "function",
                0,
                "function"
            ]);
            3
        ])
    );
}

#[test]
fn unmeasured_frame_reads() {
    let page = r##"<!doctype html><body><iframe></iframe><script>
    const { document: inner } = document.querySelector('iframe').contentWindow;
    inner.body.innerHTML = '<p>text</p>';
    const [paragraph, detached] = [inner.querySelector('p'), inner.createElement('p')];
    document.body.dataset.result = JSON.stringify([
      paragraph.innerText, String(paragraph.offsetWidth), String(paragraph.getBoundingClientRect().height),
      detached.offsetWidth, detached.getBoundingClientRect().height, detached.getClientRects().length,
    ]);
  </script></body>"##;
    let output = run(page, &[], json!({}), None);
    assert_eq!(read(&output), json!(["", "NaN", "NaN", 0, 0, 0]));
    assert_eq!(
        output["measurementReads"]["nonFiniteAnswers"]["apis"],
        json!({"frame innerText":1,"frame offsetWidth":1,"frame getBoundingClientRect":1})
    );
    // The receiver can shadow both public properties. Use its actual document and connection.
    let lifecycle = r##"<!doctype html><body><iframe></iframe><script>
    const inner = frames[0].document, node = inner.createElement("div");
    const read = e => [String(e.offsetHeight), String(e.getBoundingClientRect().width), e.getClientRects().length];
    const before = [read(node), read(document.createElement("div"))];
    inner.body.append(node);
    const live = read(node);
    node.remove();
    const after = read(node);
    Object.defineProperty(node, "ownerDocument", {get() {throw Error("owner")}});
    Object.defineProperty(node, "isConnected", {get() {throw Error("connected")}});
    document.body.dataset.result = JSON.stringify([before, live, after, read(node)]);
    </script></body>"##;
    let empty = json!(["0", "0", 0]);
    assert_eq!(
        read(&run(lifecycle, &[], json!({}), None)),
        json!([[empty, empty], ["NaN", "NaN", 1], empty, empty])
    );
}

#[test]
fn measured_frame_viewport() {
    let page = r##"<!doctype html><body><iframe></iframe><script>
    const frame = document.querySelector('iframe').contentWindow;
    const matches = (query) => frame.matchMedia(query).matches;
    document.body.dataset.result = JSON.stringify([
      String(frame.innerWidth), String(frame.innerHeight), frame.screen.width === screen.width,
      matches('(min-width: 300px) and (max-height: 150px)'), matches('(min-width: 301px)'),
      matches('(min-device-width: 301px)'), matches('(hover)'), matches('(prefers-color-scheme: dark)'),
    ]);
  </script></body>"##;
    let boxes = json!({"/html[1]/body[1]/iframe[1]":{"x":0,"y":0,"width":304,"height":154,"clientWidth":300,"clientHeight":150}});
    for (geometry, expected, unknown) in [
        (
            None,
            json!(["NaN", "NaN", true, false, false, true, true, false]),
            true,
        ),
        (
            Some(boxes),
            json!(["300", "150", true, true, false, true, true, false]),
            false,
        ),
    ] {
        let out = run(page, &[], json!({}), geometry);
        assert_eq!(read(&out), expected);
        assert_eq!(
            out["measurementReads"]["nonFiniteAnswers"]["count"]
                .as_u64()
                .expect("count")
                > 0,
            unknown
        );
    }
}

#[test]
fn decoded_images_and_realm_errors() {
    let value = evaluate(
        r##"
    return Promise.all(all.map(async (frame) => {
      const image = new frame.Image();
      const loaded = new Promise((resolve) => { image.onload = (event) => resolve(event instanceof frame.Event); });
      image.src = '/one.svg';
      const before = image.complete;
      const decoded = await image.decode().then(() => 'decoded');
      const missing = await new frame.Image().decode().catch((error) => [error.name, error instanceof frame.DOMException]);
      return [before, decoded, await loaded, image.complete, image.naturalWidth, image.naturalHeight, new URL(image.currentSrc).pathname.endsWith('/one.svg'), missing];
    }));
  "##,
        &[(
            "one.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20"></svg>"#,
        )],
    );
    assert_eq!(
        value,
        Value::Array(vec![
            json!([
                false,
                "decoded",
                true,
                true,
                30,
                20,
                true,
                ["EncodingError", true]
            ]);
            3
        ])
    );
}

#[test]
fn image_requests_stay_in_the_frame() {
    let page = r##"<!doctype html><body><iframe src="/folder/page.html"></iframe><script>
    addEventListener('load', () => setTimeout(() => {
      const { images } = document.querySelector('iframe').contentDocument;
      document.body.dataset.result = JSON.stringify([...images].map((image) => [image.complete, image.naturalWidth, image.naturalHeight]));
    }, 10));
  </script></body>"##;
    let out = run(
        page,
        &[
            (
                "folder/page.html",
                r#"<!doctype html><body><img src="two.svg"><img src="two.svg" loading="lazy"><img srcset="two.svg 100w"></body>"#,
            ),
            (
                "folder/two.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="7" height="5"></svg>"#,
            ),
        ],
        json!({}),
        None,
    );
    assert_eq!(
        read(&out),
        json!([[true, 7, 5], [false, 0, 0], [false, 0, 0]])
    );
    let images: Vec<_> = out["network"]["answered"]
        .as_array()
        .expect("requests")
        .iter()
        .filter(|r| r["type"] == "img")
        .map(|r| r["url"].as_str().expect("url"))
        .collect();
    assert_eq!(images, ["https://generated.example/folder/two.svg"]);
    assert_eq!(out["images"], json!([]));
}
fn dialog(handler: &str, disabled: &str, digest: &str) -> Value {
    let page = format!(
        r##"<!doctype html><html><body>서울
    <button id="trigger" aria-controls="info" {disabled} onclick="{handler}">Details</button>
    <dialog id="info"><button id="inside" autofocus>OK</button></dialog>
    <button id="outside" onclick="window.__probe.outside++">Other</button>
    <script>
      window.__probe = {{ outside: 0 }};
      const modal = document.querySelector('dialog');
      modal.addEventListener('close', () => {{
        window.__probe.closed = !modal.open;
        window.__probe.restored = document.activeElement.id;
      }});
    </script></body></html>"##
    );
    let binding = json!({"id":"info","trigger":page.find("<button").expect("button"),"target":page.find("<dialog").expect("dialog"),"sha256":digest});
    run(&page, &[], json!({"_duiDialog":binding}), None)
}

#[test]
fn handler_opens_and_blocks_outside_clicks() {
    let out = dialog(
        r##"document.querySelector('dialog').showModal();window.__probe.focus=document.activeElement.id;document.querySelector('#outside').click()"##,
        "",
        "ba49a5d623d40ab87fe58f35e0188aa680a736154387b2711c2168988db6a6e1",
    );
    assert_eq!(out["dialogActivation"]["id"], "info");
    assert_eq!(out["probe"], json!({"focus":"inside","outside":0}));
}

#[test]
fn escape_restores_focus_and_retires_evidence() {
    let out = dialog(
        r##"document.querySelector('dialog').showModal();document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))"##,
        "",
        "d1d677eefb0ae97e61cc78851ac5e1e749f87357d34f48f85257f80343256a74",
    );
    assert!(out.get("dialogActivation").is_none());
    assert_eq!(out["probe"]["closed"], true);
    assert_eq!(out["probe"]["restored"], "trigger");
}

#[test]
fn activation_requires_matching_source_and_modal_handler() {
    let out = dialog(
        r##""##,
        "",
        "723672c74ea7f774d264cb25e42ba238832a3fb20f2860793f1783c0d1b8a836",
    );
    assert!(out.get("dialogActivation").is_none());
    let out = dialog(
        r##"document.querySelector('dialog').open=true"##,
        "",
        "0dabaaa460ad6711c6848ef313dee295a7b6532539b8d9a7b8d98681b5d3eeb9",
    );
    assert!(out.get("dialogActivation").is_none());
    let out = dialog(
        r##"document.querySelector('dialog').showModal()"##,
        "disabled",
        "e1397999789800d518d5f0d11d427e86e0b4fcb2e27666eca07006df8823b514",
    );
    assert!(out.get("dialogActivation").is_none());
    let out = dialog(
        r##"document.querySelector('dialog').showModal()"##,
        "",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    assert!(out.get("dialogActivation").is_none());
}

#[test]
fn canceled_beforetoggle_leaves_the_source_unactivated() {
    let out = dialog(
        "modal.addEventListener('beforetoggle',e=>e.preventDefault());modal.showModal();window.__probe.open=modal.open",
        "",
        "fad1a5d14f74d4d38a1e277e53d32938738b848d021ee4e99e67f6d8304a772d",
    );
    assert_eq!(out["probe"]["open"], false);
    assert!(out.get("dialogActivation").is_none());
}

#[test]
fn canceled_escape_keeps_the_open_evidence() {
    let out = dialog(
        "modal.addEventListener('cancel',e=>e.preventDefault());modal.showModal();document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));window.__probe.open=modal.open",
        "",
        "03bfd1c240c498e5145fd2b64b438e5db6c42cdc040b86055b49151fe7f16470",
    );
    assert_eq!(out["probe"]["open"], true);
    assert_eq!(out["dialogActivation"]["id"], "info");
}
