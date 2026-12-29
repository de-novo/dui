//! Server entries run through the bundled worker with the normal resource limits.
use super::server_fixture;
use crate::BrowserlessRenderer;
use dui_ports::Renderer as _;
use serde_json::{Value, json};

fn render(source: &str) -> Value {
    let (_directory, job) = server_fixture(source);
    BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("server render")
        .output
}

fn body(report: &Value) -> Value {
    assert!(report.get("error").is_none(), "{report}");
    serde_json::from_str(report["html"].as_str().expect("html")).expect("JSON response")
}

#[test]
fn the_clock_and_seed_are_fixed_before_the_entry_loads() {
    let source = r#"
    const crypto = require('node:crypto');
    const loadedAt = performance.now();
    exports.handler = (_, res) => res.end(JSON.stringify({
      times: [Date.now(), performance.timeOrigin, performance.now() - loadedAt, process.uptime(),
        new Intl.DateTimeFormat('en-US', { timeZone: 'UTC' }).format(), new Event('x').timeStamp],
      hardware: navigator.hardwareConcurrency,
      elapsed: [process.hrtime(process.hrtime()), String(process.hrtime.bigint())],
      random: [Math.random(), crypto.randomUUID(), globalThis.crypto.randomUUID(), crypto.randomBytes(8).toString('hex')],
    }));"#;
    let first = render(source);
    assert!(first["metrics"]["wallMs"].as_f64().expect("wall time") > 0.);
    let values = body(&first);
    assert_eq!(
        values["times"],
        json!([1735689600000_u64, 1735689600000_u64, 0, 0, "1/1/2025", 0])
    );
    assert_eq!(values["hardware"], 8);
    assert_eq!(values["elapsed"], json!([[0, 0], "0"]));
    assert_eq!(body(&render(source)), values);
}

#[test]
fn host_io_precedes_timers_and_callbacks_keep_their_context() {
    let report = render(
        r#"
    const { setTimeout: wait } = require('node:timers/promises');
    const { promisify } = require('node:util');
    const { AsyncLocalStorage } = require('node:async_hooks');
    const crypto = require('node:crypto');
    const fs = require('node:fs');
    const requests = new AsyncLocalStorage();
    setInterval(() => {}, 60_000).unref();
    setInterval(() => {}, 3_600_000);
    exports.handler = (_, res) => requests.run('request', async () => {
      const order = [];
      const note = (name) => order.push(name + '@' + performance.now());
      const timer = (name, ms) => new Promise((resolve) => setTimeout(() => resolve(note(name + ':' + requests.getStore())), ms));
      clearTimeout(Number(setTimeout(() => note('cancelled'), 1)));
      let left = 2;
      await Promise.all([
        timer('hour', 3_000_000), timer('second', 1_000), timer('none'),
        wait(20, 'value').then(note), promisify(setTimeout)(10).then(() => note('promisified')),
        fs.promises.readFile(__filename).then(() => note('file')),
        promisify(crypto.pbkdf2)('a', 'b', 300_000, 64, 'sha512').then(() => note('key')),
        new Promise((resolve) => {
          const interval = setInterval(() => { note('interval'); if (--left === 0) resolve(clearInterval(interval)); }, 5);
        }),
      ]);
      const failed = await wait(5, null, { signal: AbortSignal.timeout(2) }).catch((error) => [error.name, error.cause.name]);
      res.end(JSON.stringify({ order: order.filter((name) => !/^(file|key)/.test(name)), host: order.filter((name) => /^(file|key)/.test(name)).sort(), failed,
        clocks: [Date.now(), process.hrtime([3_000, 5]), process.uptime()] }));
    });"#,
    );
    assert_eq!(
        body(&report),
        json!({
            "order":["none:request@1","interval@5","promisified@10","interval@10","value@20","second:request@1000","hour:request@3000000"],
            "host":["file@0","key@0"],"failed":["AbortError","TimeoutError"],
            "clocks":[1735692600002_u64,[0,1999995],3000.002]
        })
    );
}

#[test]
fn events_keep_the_time_of_creation() {
    assert_eq!(
        body(&render(
            r#"
    const first = new Event('first');
    exports.handler = (_, res) => setTimeout(() => {
      const later = new Event('later');
      setTimeout(() => res.end(JSON.stringify([
        first.timeStamp, later.timeStamp, later.timeStamp, new Event('last').timeStamp, performance.now(),
        Date.now() - performance.timeOrigin, new Date().getTime() - performance.timeOrigin,
        later instanceof Event, Object.keys(Event.prototype).includes('timeStamp'),
      ])), 250);
    }, 100);"#
        )),
        json!([0, 100, 100, 350, 350, 350, 350, true, true])
    );
}

#[test]
fn compression_keeps_virtual_time_still() {
    assert_eq!(
        body(&render(
            r#"
    const zlib = require('node:zlib');
    const { promisify } = require('node:util');
    const { pipeline } = require('node:stream/promises');
    const { Readable, Writable } = require('node:stream');
    const bytes = Buffer.alloc(20_000_000, 'text');
    exports.handler = async (_, res) => {
      const at = {};
      const work = async (name, result) => { await result; at[name] = performance.now(); };
      const ticks = setInterval(() => {}, 1);
      const packed = zlib.gzipSync(bytes);
      await work('gzip', promisify(zlib.gzip)(bytes));
      await work('gunzip', promisify(zlib.gunzip)(packed));
      await work('brotli', promisify(zlib.brotliDecompress)(zlib.brotliCompressSync(bytes, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 1 } })));
      await work('stream', pipeline(Readable.from([bytes, bytes]), zlib.createDeflate(), new Writable({ write: (_chunk, _encoding, done) => done() })));
      await work('damaged', promisify(zlib.gunzip)(packed.subarray(0, 100)).catch(() => {}));
      const dropped = zlib.createGzip();
      dropped.write(bytes);
      dropped.destroy();
      await new Promise((resolve) => setTimeout(resolve, 5));
      clearInterval(ticks);
      at.end = performance.now();
      res.end(JSON.stringify(at));
    };"#
        )),
        json!({"gzip":0,"gunzip":0,"brotli":0,"stream":0,"damaged":0,"end":5})
    );
}

#[test]
fn endless_callbacks_stop_but_polling_can_wait_for_a_deadline() {
    for schedule in [
        "setInterval(() => {}, 1_000);",
        "const turn = () => setTimeout(turn, 1); turn();",
        "const turn = () => setTimeout(() => turn(), 1); turn();",
    ] {
        let report = render(&format!(
            "exports.handler = async () => {{ {schedule} await new Promise(() => {{}}); }};"
        ));
        assert_eq!(report["status"], 0, "{report}");
        assert_eq!(report["error"]["code"], "endless-timers", "{report}");
    }
    let report = render(
        r#"exports.handler = async (_, res) => {
        let ticks = 0;
        setInterval(() => { ticks += 1; }, 5);
        await new Promise((resolve) => setTimeout(resolve, 4_000));
        res.end(JSON.stringify(ticks));
    };"#,
    );
    assert_eq!(body(&report), 799);
}

#[test]
fn a_returned_handler_can_finish_the_response_later() {
    for (entry, expected) in [
        (
            r#"exports.handler = (request, response) => {
    response.write('<p>first</p>');
    setTimeout(() => response.write('<p>second</p>'), 900);
    setTimeout(() => response.end('<p>last</p>'), 45_000);
  };"#,
            "<p>first</p><p>second</p><p>last</p>".to_owned(),
        ),
        (
            r#"exports.handler = (request, response) => {
    let count = 0;
    const timer = setInterval(() => {
      response.write(String(count += 1));
      if (count === 30) { clearInterval(timer); response.end(); }
    }, 100);
  };"#,
            (1..=30).map(|n| n.to_string()).collect(),
        ),
    ] {
        let report = render(entry);
        assert_eq!(report["html"], expected, "{report}");
        assert!(report["diagnostics"].get("unfinishedResponse").is_none());
    }
}

#[test]
fn an_unfinished_response_is_explicit() {
    for rest in ["", "setInterval(() => {}, 50);"] {
        let report = render(&format!(
            "exports.handler = (_, res) => {{ res.write('<p>first</p>'); {rest} }};"
        ));
        assert_eq!(report["html"], "<p>first</p>");
        assert_eq!(report["status"], 200);
        assert!(report.get("error").is_none());
        assert_eq!(report["diagnostics"]["unfinishedResponse"], true);
    }
}
