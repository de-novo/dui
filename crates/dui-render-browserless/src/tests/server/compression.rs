//! Exercise the same inputs through both bundled workers and their real host queues.
use super::{BrowserlessRenderer, run_timer_fixture, server_fixture};
use crate::tests::tree_node_with_id;
use dui_ports::Renderer as _;
use serde_json::{Value, json};

fn server(script: &str) -> Value {
    let (_directory, job) = server_fixture(&format!(
        "exports.handler = async (_, res) => {{ {script} res.end(JSON.stringify(values)); }};"
    ));
    let report = BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("render")
        .output;
    assert!(report.get("error").is_none(), "{report}");
    serde_json::from_str(report["html"].as_str().expect("response")).expect("server values")
}

fn document(script: &str) -> Value {
    let report = run_timer_fixture(&format!(
        r#"
        const result = document.createElement('main');
        result.id = 'result';
        document.body.appendChild(result);
        (async () => {{
            {script}
            result.setAttribute('data-values', JSON.stringify(values));
        }})().catch(error => result.setAttribute('data-error', String(error)));
    "#
    ));
    let result = tree_node_with_id(&report["tree"], "result").expect("document result");
    let actual = &result["attributes"]["data-values"];
    assert!(actual.is_string(), "{report}");
    serde_json::from_str(actual.as_str().expect("attribute")).expect("document values")
}

// Waiting for a timer between reads must not hold the clock that runs that timer.
const TIMING: &str = r#"
  const order = [];
  const pass = async (Stream, bytes) => new Uint8Array(await new Response(
    new Response(bytes).body.pipeThrough(new Stream('gzip'))).arrayBuffer());
  const timers = new Promise((resolve) => {
    let left = 20;
    const step = () => (left-- ? setTimeout(step, 1) : resolve(order.push('timers')));
    step();
  });
  const packed = await pass(CompressionStream, new Uint8Array(20_000_000));
  order.push('packed');
  await timers;
  const reader = new Response(packed).body.pipeThrough(new DecompressionStream('gzip')).getReader();
  let size = 0;
  for (let part = await reader.read(); !part.done; part = await reader.read()) {
    size += part.value.byteLength;
    if (size < 100_000) await new Promise((resolve) => setTimeout(resolve, 5));
  }
  const failures = await Promise.all([
    pass(DecompressionStream, packed.subarray(0, 100)), pass(DecompressionStream, new Uint8Array(30)),
    new Response(new ReadableStream({ start: (controller) => { controller.enqueue(5); controller.close(); } })
      .pipeThrough(new CompressionStream('gzip'))).arrayBuffer(),
  ].map((result) => result.then(() => null, (error) => error.name)));
  const format = (() => { try { return new CompressionStream('none'); } catch (error) { return error.name; } })();
  const values = { order, size, failures, format, name: CompressionStream.name, tag: String(new CompressionStream('deflate')) };
"#;

fn expected() -> Value {
    json!({
        "order": ["packed", "timers"], "size": 20_000_000,
        "failures": ["TypeError", "TypeError", "TypeError"], "format": "TypeError",
        "name": "CompressionStream", "tag": "[object CompressionStream]"
    })
}

#[test]
fn the_document_waits_for_compression_and_resumes_between_reads() {
    assert_eq!(document(TIMING), expected());
}

#[test]
fn the_server_waits_for_compression_and_resumes_between_reads() {
    assert_eq!(server(TIMING), expected());
}

#[test]
fn both_workers_keep_view_offsets_and_the_four_codec_pairs() {
    let script = r#"
      const values = {};
      for (const format of ['deflate', 'deflate-raw', 'gzip', 'brotli']) {
        const data = new Uint8Array([0, 11, 22, 33, 44]);
        const input = new ReadableStream({start(c) {
          c.enqueue(new DataView(data.buffer, 1, 2));
          c.enqueue(data.buffer.slice(3, 4));
          c.close();
        }});
        const output = input.pipeThrough(new CompressionStream(format))
          .pipeThrough(new DecompressionStream(format));
        values[format] = [...new Uint8Array(await new Response(output).arrayBuffer())];
      }
    "#;
    let expected = json!({"deflate":[11,22,33],"deflate-raw":[11,22,33],"gzip":[11,22,33],"brotli":[11,22,33]});
    assert_eq!(server(script), expected);
    assert_eq!(document(script), expected);
}

// A round trip alone would miss exchanging two encoder/decoder pairs.
#[test]
fn each_stream_matches_the_named_native_wire_format() {
    let values = server(
        r#"
      const zlib = require('node:zlib');
      const values = [];
      for (const [format, decode] of [
        ['deflate', zlib.inflateSync], ['deflate-raw', zlib.inflateRawSync],
        ['gzip', zlib.gunzipSync], ['brotli', zlib.brotliDecompressSync],
      ]) {
        const packed = new Response('record').body.pipeThrough(new CompressionStream(format));
        values.push(decode(await new Response(packed).arrayBuffer()).toString());
      }
    "#,
    );
    assert_eq!(values, json!(["record", "record", "record", "record"]));
}
