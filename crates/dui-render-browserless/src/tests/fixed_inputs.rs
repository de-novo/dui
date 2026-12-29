//! Fixed inputs as observed from the bundled document and its frames.
use super::{run_timer_fixture, tree_node_with_id};
use serde_json::{Value, json};
const NOW: u64 = 1_735_689_600_000;

fn evaluate(script: &str) -> Value {
    let report = run_timer_fixture(&format!(
        r#"
      const result = document.createElement('main');
      result.id = 'fixed-input';
      document.body.appendChild(result);
      (async () => {{ {script} }})().then(value => result.setAttribute('data-value', JSON.stringify(value)));
    "#
    ));
    let node = tree_node_with_id(&report["tree"], "fixed-input").expect("result");
    let value = node["attributes"]["data-value"]
        .as_str()
        .unwrap_or_else(|| panic!("{report}"));
    serde_json::from_str(value).expect("serialized value")
}

#[test]
fn time_origin() {
    assert_eq!(
        evaluate("return [performance.timeOrigin, Date.now()];"),
        json!([NOW, NOW])
    );
}

#[test]
fn realm_clock() {
    let script = r#"
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const date = new Intl.DateTimeFormat('en-US', { dateStyle: 'short', timeStyle: 'medium', timeZone: 'UTC' });
    return {
      prototype: (Object.getPrototypeOf(Date).now ?? Date.now)(),
      clone: structuredClone(new Date(0)).constructor.now(),
      frame: [frame.Date.now(), new frame.Date().getTime(), frame.performance.timeOrigin, frame.performance.now()],
      event: [new Event('x').timeStamp, document.createEvent('Event').timeStamp],
      file: new File([], 'x').lastModified,
      lastModified: document.lastModified,
      performance: performance.toJSON().timeOrigin,
      format: [date.format(), date.formatToParts().map((part) => part.value).join(''), date.format(0)]
        .map((text) => text.replace(/\s/g, ' ')),
      frameFormat: new frame.Intl.DateTimeFormat('en-US', { timeZone: 'UTC' }).format(),
    };"#;
    let observed = evaluate(script);

    assert_eq!(
        observed,
        json!({"prototype":NOW,"clone":NOW,"frame":[NOW,NOW,NOW,0],"event":[0,0],"file":NOW,"lastModified":"01/01/2025 00:00:00","performance":NOW,"format":["1/1/25, 12:00:00 AM","1/1/25, 12:00:00 AM","1/1/70, 12:00:00 AM"],"frameFormat":"1/1/2025"})
    );
}

#[test]
fn frame_timeline() {
    let script = r#"
    const element = document.body.appendChild(document.createElement('iframe'));
    const frame = element.contentWindow;
    const order = [];
    const after = (view, name, ms) => new Promise((resolve) => {
      view.setTimeout((given) => resolve(order.push(given + '@' + performance.now())), ms, name);
    });
    frame.clearTimeout(frame.setTimeout(() => order.push('cancelled'), 1));
    const interval = frame.setInterval(() => { order.push('interval'); frame.clearInterval(interval); }, 5);
    await Promise.all([after(window, 'late', 3_600_000), after(frame, 'early', 60_000), new Promise((resolve) => {
      frame.requestAnimationFrame((time) => resolve(order.push('frame@' + time)));
    })]);
    const later = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const gone = [];
    later.setTimeout(() => gone.push('timer of a removed frame'), 1);
    const start = later.performance.now();
    later.frameElement.remove();
    await after(window, 'end', 10);
    const names = (view) => [view.Event.name, view.AbortSignal.name, view.setTimeout.name, view.EventTarget.prototype.addEventListener.name,
      new view.URL('https://dui.local/').constructor.name];
    return { order, gone, start, frame: names(frame), same: String(names(frame)) === String(names(window)) };"#;
    let observed = evaluate(script);

    assert_eq!(
        observed,
        json!({"order":["interval","frame@16","early@60000","late@3600000","end@3600010"],"gone":[],"start":0,"frame":["Event","AbortSignal","setTimeout","addEventListener","URL"],"same":true})
    );
}

#[test]
fn timer_receivers() {
    let script = r#"
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const receiver = (schedule) => new Promise((resolve) => schedule(function () { resolve(this); }));
    return [
      await receiver((callback) => setTimeout(callback)) === window,
      await receiver((callback) => requestAnimationFrame(callback)) === window,
      await receiver((callback) => frame.setTimeout(callback)) === frame,
    ];"#;
    let observed = evaluate(script);

    assert_eq!(observed, json!([true, true, true]));
}

#[test]
fn disabled_focus() {
    let script = r#"
    const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const focused = [];
    for (const view of [window, document.body.appendChild(document.createElement('iframe')).contentWindow]) {
      const input = view.document.body.appendChild(view.document.createElement('input'));
      input.focus();
      input.disabled = true;
      await wait(1);
      focused.push(view.document.activeElement.localName);
      await wait(20);
      focused.push(view.document.activeElement.localName);
    }
    return focused;"#;
    let observed = evaluate(script);

    assert_eq!(observed, json!(["input", "body", "input", "body"]));
}

#[test]
fn event_origins() {
    let script = r#"
    const early = document.body.appendChild(document.createElement('iframe')).contentWindow;
    await new Promise((resolve) => setTimeout(resolve, 250));
    const late = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const fired = await new Promise((resolve) => {
      document.addEventListener('click', resolve, { once: true });
      setTimeout(() => document.body.click(), 50);
    });
    return [fired.timeStamp, performance.now(), new early.Event('x').timeStamp,
      new late.Event('x').timeStamp, late.performance.now(), fired.timeStamp];"#;
    let observed = evaluate(script);

    assert_eq!(observed, json!([300, 300, 300, 50, 50, 300]));
}

#[test]
fn temporal_now() {
    let script = r#"
    if (typeof Temporal === 'undefined') return null;
    const { Now } = Temporal;
    return [Now.instant(), Now.zonedDateTimeISO('Asia/Seoul'), Now.plainDateTimeISO(), Now.plainDateISO(), Now.plainTimeISO()].map(String);"#;
    let observed = evaluate(script);
    if observed.is_null() {
        return;
    }
    assert_eq!(
        observed,
        json!([
            "2025-01-01T00:00:00Z",
            "2025-01-01T09:00:00+09:00[Asia/Seoul]",
            "2025-01-01T00:00:00",
            "2025-01-01",
            "00:00:00"
        ])
    );
}

#[test]
fn date_constructor() {
    let script = r#"
    class Later extends Date { hour() { return this.getUTCHours(); } }
    const later = new Later(3600000);
    return [new Date() instanceof Date, new Date(0).constructor === Date, Date.name, Date.length, later.hour(),
      later instanceof Later, new Later().getTime() === Date.now(), Date(0) === new Date().toString(),
      Object.prototype.toString.call(new Date()), Date.UTC(1970, 0, 1), Date.parse('1970-01-01T00:00:00Z')];"#;
    let observed = evaluate(script);

    assert_eq!(
        observed,
        json!([
            true,
            true,
            "Date",
            7,
            1,
            true,
            true,
            true,
            "[object Date]",
            0,
            0
        ])
    );
}

#[test]
fn hardware() {
    let script = r#"
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    return [navigator.hardwareConcurrency, frame.navigator.hardwareConcurrency, Object.keys(navigator)];"#;
    let observed = evaluate(script);

    assert_eq!(observed, json!([8, 8, []]));
}

#[test]
fn frame_sequence() {
    let script = r#"
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    return {
      math: [Math.random() * 2 ** 32, Object.getPrototypeOf(Math).random?.(), frame.Math.random() * 2 ** 32],
      frame: [frame.crypto.randomUUID(), [...frame.crypto.getRandomValues(new frame.Uint8Array(4))]],
    };"#;
    let observed = evaluate(script);
    assert_eq!(observed, evaluate(script));
    assert_eq!(
        observed,
        json!({"math":[2260243235_u32,null,99350177],"frame":["790049eb-d1e9-415d-992b-695c92760cfb",[108,38,234,195]]})
    );
}

#[test]
fn host_completion_order() {
    let script = r#"
    const order = [];
    const { subtle } = crypto;
    const digest = (name, size) => subtle.digest('SHA-512', new Uint8Array(size)).then((hash) => {
      order.push(name + '@' + performance.now());
      return hash.byteLength;
    });
    const raw = async (algorithm, usage) => Array.from(new Uint8Array(
      await subtle.exportKey('raw', await subtle.generateKey(algorithm, true, [usage])))).length;
    const sizes = await Promise.all([digest('slow', 3e7), digest('fast', 1)]);
    const failure = await subtle.importKey('raw', new Uint8Array(3), 'AES-GCM', true, ['encrypt']).catch((error) => error.name);
    const keys = [await raw({ name: 'AES-GCM', length: 256 }, 'encrypt'), await raw({ name: 'HMAC', hash: 'SHA-256' }, 'sign')];
    return { order, sizes, failure, keys };"#;
    let observed = evaluate(script);

    assert_eq!(
        observed,
        json!({"order":["slow@0","fast@0"],"sizes":[64,64],"failure":"DataError","keys":[32,64]})
    );
}

#[test]
fn failed_operation_is_reported_once() {
    let report = run_timer_fixture(
        "crypto.subtle.importKey('raw', new Uint8Array(3), 'AES-GCM', true, ['encrypt']);",
    );
    let errors = report["uncaughtErrors"].as_array().expect("uncaught");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["type"], "unhandledRejection");
    assert_eq!(errors[0]["name"], "DataError");
}

// The binding changes process-wide globals. Give each draw a fresh Node process.
fn draw(seed: u32) -> Value {
    let script = r#"
    import crypto from 'node:crypto';
    import { promisify } from 'node:util';
    import { seedHostRandomness } from "./host-randomness.mts";
    Date.now = () => 1735689600000;
    seedHostRandomness(Number(process.argv[1]));
    const thrown = (run) => { try { run(); return null; } catch (error) { return error.code; } };
    const part = new Uint16Array(4);
    crypto.randomFillSync(part, 1, 2);
    console.log(JSON.stringify({
      math: Math.random(),
      bytes: crypto.randomBytes(6).toString('hex'),
      later: (await promisify(crypto.randomBytes)(3)).toString('hex'),
      filled: (await promisify(crypto.randomFill)(Buffer.alloc(3))).toString('hex'),
      part: [...part],
      integers: [crypto.randomInt(10), crypto.randomInt(5, 7), await promisify(crypto.randomInt)(5, 6)],
      uuids: [crypto.randomUUID(), crypto.randomUUIDv7?.()],
      web: [[...crypto.getRandomValues(new Uint8Array(3))], [...globalThis.crypto.getRandomValues(new Uint8Array(3))]],
      boundary: new Response(new FormData()).headers.get('content-type'),
      errors: [thrown(() => crypto.randomBytes(-1)), thrown(() => crypto.randomInt(3, 1)), thrown(() => crypto.randomFillSync('x'))],
    }));
"#;
    let result = std::process::Command::new("node")
        .current_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/browserless-execute"
        ))
        .args(["--input-type=module", "-e", script])
        .arg(seed.to_string())
        .output()
        .expect("node");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).expect("draw")
}

#[test]
fn host_sequence_repeats_per_seed() {
    let first = draw(7);
    assert_eq!(first, draw(7));
    assert_ne!(first["bytes"], draw(8)["bytes"]);
}

#[test]
fn host_sources_keep_the_same_values_views_and_native_errors() {
    let values = draw(7);
    assert_eq!(values["math"], 0.06195825757458806);
    assert_eq!(values["bytes"], "5e9e16fa968b");
    assert_eq!(values["later"], "e76f7d");
    assert_eq!(values["filled"], "f444d0");
    assert_eq!(
        values["part"],
        json!([0, u16::from_le(5420), u16::from_le(767), 0])
    );
    assert_eq!(values["integers"], json!([4, 5, 5]));
    assert_eq!(values["uuids"][0], "d89ed5ba-5b33-4042-a33b-ec2712659bc3");
    if let Some(v7) = values["uuids"][1].as_str() {
        assert_eq!(v7, "01941f29-7c00-7732-8d88-325eee41124b");
    }
    assert_eq!(values["web"], json!([[134, 176, 228], [149, 76, 220]]));
    assert!(
        values["boundary"]
            .as_str()
            .expect("form")
            .starts_with("multipart/form-data; boundary=")
    );
    assert_eq!(
        values["errors"],
        json!([
            "ERR_OUT_OF_RANGE",
            "ERR_OUT_OF_RANGE",
            "ERR_INVALID_ARG_TYPE"
        ])
    );
}
