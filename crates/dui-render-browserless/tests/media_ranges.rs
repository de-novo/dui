//! Execute the built client through the bundled worker, including frame Windows.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn observe(app: &str, width: u32, height: u32) -> (Value, Value) {
    let root = tempfile::tempdir().expect("built example");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><iframe></iframe><pre id="answer"></pre><script src="app.js"></script>"#,
    )
    .expect("document");
    fs::write(
        root.path().join("app.js"),
        format!(
            "(async () => {{ {app} }})().then(value => {{
               document.getElementById('answer').textContent = JSON.stringify(value);
             }});"
        ),
    )
    .expect("built script");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            width,
            height,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute test application")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]), "{result}");
    let network = &result["network"];
    assert_eq!(network["pending"], json!([]), "{network}");
    assert_eq!(network["failed"], json!([]), "{network}");
    let requests = network["answered"].as_array().expect("requests");
    assert_eq!(requests.len(), 1, "{network}");
    assert_eq!(requests[0]["type"], "script");
    let (text, _) = result["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre id=\"answer\">"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("observed result");
    (
        serde_json::from_str(text).expect("observations are JSON"),
        result["missingBrowserApis"].clone(),
    )
}

fn verified(app: &str) -> Value {
    let (observed, missing) = observe(app, 390, 844);
    assert_eq!(missing, json!([]));
    observed
}

#[test]
fn each_window_exposes_the_web_idl_descriptors_and_illegal_constructor() {
    let observed = verified(
        r#"
const own = Object.getOwnPropertyDescriptor;
if (TimeRanges === frames[0].TimeRanges) return 'shared constructor';
return [window, frames[0]].map(page => {
  const T = page.TimeRanges, proto = T.prototype, media = page.HTMLMediaElement.prototype;
  const global = own(page, 'TimeRanges'), tag = own(proto, Symbol.toStringTag);
  if (global.enumerable || !global.configurable || !global.writable ||
      T.name !== 'TimeRanges' || T.length !== 0 || own(T, 'prototype').writable ||
      proto.constructor !== T || Object.getPrototypeOf(proto) !== page.Object.prototype ||
      Object.getPrototypeOf(T) !== page.Function.prototype) return 'interface';
  if (tag.value !== 'TimeRanges' || tag.enumerable || tag.writable || !tag.configurable) return 'tag';
  for (const create of [() => T(), () => new T(), () => new (class extends T {})()]) {
    try { create(); return 'constructed'; }
    catch (e) { if (e.constructor !== page.TypeError) return 'wrong error'; }
  }
  for (const name of ['length', 'buffered', 'played', 'seekable']) {
    const desc = own(name === 'length' ? proto : media, name);
    if (!desc.configurable || !desc.enumerable || desc.set !== undefined ||
        desc.get.length !== 0 || desc.get.name !== 'get ' + name ||
        !(desc.get instanceof page.Function) || 'prototype' in desc.get) return name;
  }
  for (const name of ['start', 'end']) {
    const desc = own(proto, name), method = desc.value;
    if (!desc.enumerable || !desc.configurable || !desc.writable || method.length !== 1 ||
        method.name !== name || !(method instanceof page.Function) || 'prototype' in method) return name;
  }
  return Object.keys(proto);
});"#,
    );
    assert_eq!(
        observed,
        json!([["length", "start", "end"], ["length", "start", "end"]])
    );
}

/// What a page reads from the class `MediaError` of the window `page`.
fn media_error(page: &str) -> Value {
    verified(&format!(
        r#"
const page = {page}, E = page.MediaError;
try {{ new E(); return 'constructed'; }}
catch (e) {{ if (e.constructor !== page.TypeError) return 'wrong error'; }}
return [E, E.prototype].map(owner => Object.keys(owner).map(name => {{
  const {{ value, writable, configurable }} = Object.getOwnPropertyDescriptor(owner, name);
  return [name, value, writable, configurable];
}})).concat([page.document.createElement('video').error === null, page === window || E !== MediaError]);"#
    ))
}

fn media_error_codes() -> Value {
    let codes = json!([
        ["MEDIA_ERR_ABORTED", 1, false, false],
        ["MEDIA_ERR_NETWORK", 2, false, false],
        ["MEDIA_ERR_DECODE", 3, false, false],
        ["MEDIA_ERR_SRC_NOT_SUPPORTED", 4, false, false]
    ]);
    json!([codes, codes, true, true])
}

/// frigate's players read the codes while their module loads, so its page needs the class.
#[test]
fn a_page_has_the_codes_of_a_media_error() {
    assert_eq!(media_error("window"), media_error_codes());
}

#[test]
fn a_frame_has_its_own_class_with_the_codes_of_a_media_error() {
    assert_eq!(media_error("frames[0]"), media_error_codes());
}

#[test]
fn borrowed_members_check_the_receiver_before_converting_an_argument() {
    let observed = verified(
        r#"
const player = document.createElement('video');
const ranges = player.buffered;
const proto = frames[0].TimeRanges.prototype;
const getter = (target, name) => Object.getOwnPropertyDescriptor(target, name).get;
const length = getter(proto, 'length');
let calls = 0;
const arg = {valueOf() { calls++; throw 'should not run'; }};
const invalid = f => {
  try { f(); return false; } catch (e) { return e.constructor === frames[0].TypeError; }
};
for (const key of ['buffered', 'played', 'seekable']) {
  const get = getter(frames[0].HTMLMediaElement.prototype, key);
  for (const fake of [null, document.body, Object.create(player), new Proxy(player, {})]) {
    if (!invalid(() => get.call(fake))) return 'media ' + key;
  }
  if (length.call(get.call(player)) !== 0) return 'real media';
}
for (const fake of [undefined, {}, player, proto, Object.create(ranges), new Proxy(ranges, {})]) {
  if (!invalid(() => length.call(fake)) ||
      !invalid(() => proto.start.call(fake, arg)) ||
      !invalid(() => proto.end.call(fake, arg))) return 'range receiver';
}
Object.setPrototypeOf(ranges, null);
Object.defineProperty(ranges, 'length', {get() {throw 'shadow length';}});
for (const method of [proto.start, proto.end]) {
  if (!invalid(() => method.call(ranges))) return 'omitted argument';
  try { method.call(ranges, undefined); return 'explicit undefined'; }
  catch (e) {
    if (e.constructor !== frames[0].DOMException || e.name !== 'IndexSizeError') return 'wrong realm';
  }
}
return [length.call(ranges), calls];"#,
    );
    assert_eq!(observed, json!([0, 0]));
}

#[test]
fn conversion_is_reentrant_and_propagates_the_original_thrown_value() {
    let observed = verified(
        r#"
const ranges = document.createElement('video').played;
const proto = frames[0].TimeRanges.prototype;
const log = [];
const error = action => {
  try { action(); return 'no exception'; } catch (e) { return e; }
};
const value = {
  get [Symbol.toPrimitive]() {
    log.push('read');
    return function(hint) {
      log.push(hint, this === value);
      log.push(error(() => ranges.end(0)).constructor === DOMException);
      return '0';
    };
  }
};
const ignored = {valueOf() { throw 'extra argument'; }};
const fallback = {
  valueOf() { log.push('valueOf'); return {}; },
  toString() { log.push('toString'); return '42'; }
};
log.push(error(() => proto.start.call(ranges, value, ignored)).name);
log.push(error(() => proto.end.call(ranges, fallback)).name);
const revoked = Proxy.revocable({}, {});
revoked.revoke();
for (const invalid of [1n, Symbol(), Object(1n), revoked.proxy, Object.create(null),
                       {[Symbol.toPrimitive]: 1}, {valueOf() {return Symbol();}}]) {
  if (error(() => proto.start.call(ranges, invalid)).constructor !== frames[0].TypeError)
    return 'ToNumber realm';
}
for (const cause of [new TypeError(), new frames[0].TypeError(), null, undefined, 0, Symbol()]) {
  const bad = {valueOf() { throw cause; }};
  const getter = {get [Symbol.toPrimitive]() { throw cause; }};
  if (!Object.is(error(() => proto.start.call(ranges, bad)), cause) ||
      !Object.is(error(() => proto.end.call(ranges, getter)), cause)) return 'lost exception';
}
return log;"#,
    );
    assert_eq!(
        observed,
        json!([
            "read",
            "number",
            true,
            true,
            "IndexSizeError",
            "valueOf",
            "toString",
            "IndexSizeError"
        ])
    );
}

#[test]
fn conversion_callbacks_cannot_redirect_native_operations_through_page_globals() {
    let observed = verified(
        r#"
const page = frames[0], player = page.document.createElement('audio');
const T = page.TimeRanges, E = page.TypeError, D = page.DOMException;
const saved = [page.Number, page.String, page.Math.max, page.Reflect.apply];
const fail = () => { throw 'replaced global'; };
for (const name of ['hasAttribute', 'querySelector', 'src', 'paused',
                    'currentSrc', 'readyState', 'networkState', 'duration']) {
  Object.defineProperty(player, name, {get: fail});
}
const log = [];
const value = {valueOf() {
  log.push('convert');
  page.DOMException = page.TypeError = page.TimeRanges = fail;
  page.Number = page.String = page.Math.max = page.Reflect.apply = fail;
  return -1;
}};
try {
  const ranges = player.buffered;
  try { [value].forEach(T.prototype.start, ranges); }
  catch (e) { log.push(e.constructor === D, e.name, e.code); }
  await Promise.resolve();
  const next = player.seekable;
  log.push(next instanceof T, next.length);
  try { next.end(0n); } catch (e) { log.push(e.constructor === E); }
  try { next.start(0); } catch (e) { log.push(e.constructor === D); }
  try { new T(); } catch (e) { log.push(e.constructor === E); }
} finally {
  page.TypeError = E;
  page.DOMException = D;
  page.TimeRanges = T;
  [page.Number, page.String, page.Math.max, page.Reflect.apply] = saved;
}
return log;"#,
    );
    assert_eq!(
        observed,
        json!([
            "convert",
            true,
            "IndexSizeError",
            1,
            true,
            0,
            true,
            true,
            true
        ])
    );
}

#[test]
fn source_evidence_cannot_change_a_previous_snapshot_or_imply_playback() {
    let (observed, missing) = observe(
        r#"
const player = document.createElement('video');
const first = player.buffered;
player.src = '/unobserved.mp4';
const state = () => [player.currentTime, player.duration, player.paused, player.readyState,
                     player.networkState, player.currentSrc];
const before = state();
const unknown = player.buffered;
const audio = frames[0].document.createElement('audio');
audio.innerHTML = '<source src="/unobserved.ogg">';
const child = audio.played;
const stream = frames[0].document.createElement('video');
stream.srcObject = {};
const provider = stream.seekable;
const failure = fn => {
  try { return fn(); } catch (e) { return e.name; }
};
const marker = {};
let kept = false;
try { unknown.start({valueOf() { throw marker; }}); } catch (e) { kept = e === marker; }
const names = [unknown, child, provider].map(ranges => [
  failure(() => ranges.length), failure(() => ranges.start(0)), failure(() => ranges.end(0))
]);
if (!state().every((value, index) => Object.is(value, before[index]))) return 'affected media';
return [first.length, failure(() => first.start(0)), kept, names];"#,
        1440,
        920,
    );
    // This error is a worker limitation, not an observation about media playback.
    let unavailable = json!([
        "NotSupportedError",
        "NotSupportedError",
        "NotSupportedError"
    ]);
    assert_eq!(
        observed,
        json!([
            0,
            "IndexSizeError",
            true,
            [unavailable, unavailable, unavailable]
        ])
    );
    assert_eq!(
        missing,
        json!([
            "HTMLMediaElement.buffered",
            "HTMLMediaElement.played",
            "HTMLMediaElement.seekable"
        ])
    );
}

#[test]
fn empty_audio_and_video_return_fresh_snapshots_and_reject_every_index() {
    for (width, height) in [(390, 844), (1440, 920)] {
        let (observed, missing) = observe(
            r#"
const added = document.body.appendChild(document.createElement('iframe')).contentWindow;
return [window, frames[0], added].map(page => {
  const seen = new Set();
  for (const tag of ['video', 'audio']) {
    const player = page.document.createElement(tag);
    for (const key of ['buffered', 'played', 'seekable']) {
      for (const ranges of [player[key], player[key]]) {
        seen.add(ranges);
        if (ranges.length !== 0) return 'length';
        for (const method of ['start', 'end']) {
          for (const index of [0, 1, -1, -0.3, 2 ** 32, NaN, Infinity, undefined, null, '2']) {
            try { return [key, method, ranges[method](index)]; }
            catch (error) {
              if (error.name !== 'IndexSizeError' || error.code !== 1 ||
                  Object.getPrototypeOf(error) !== page.DOMException.prototype) return 'error';
            }
          }
        }
        if (Object.getPrototypeOf(ranges) !== page.TimeRanges.prototype ||
            Object.prototype.toString.call(ranges) !== '[object TimeRanges]' ||
            !Object.isExtensible(ranges) || Reflect.ownKeys(ranges).length) return 'prototype';
      }
    }
  }
  return seen.size;
});"#,
            width,
            height,
        );
        assert_eq!(observed, json!([12, 12, 12]));
        assert_eq!(missing, json!([]));
    }
}
