//! Exercise the bundled Window binding through the Renderer port.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn observe(app: &str) -> Value {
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
            "document.getElementById('answer').textContent = JSON.stringify((() => {{ {app} }})());"
        ),
    )
    .expect("built script");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            width: 390,
            height: 844,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute test application")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]), "{result}");
    let text = result["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre id=\"answer\">"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("observed result")
        .0;
    serde_json::from_str(text).expect("observations are JSON")
}

#[test]
fn construction_errors_belong_to_the_interface_window() {
    let observations = observe(
        r#"
const nested = document.createElement('iframe');
document.body.append(nested);
return [window, frames[0], nested.contentWindow].map(page => {
  const P = page.URLSearchParams, E = page.TypeError;
  const check = make => {
    try { make(); return false; }
    catch (e) { return e.constructor === E && e instanceof E && Object.getPrototypeOf(e) === E.prototype; }
  };
  class Named extends P {}
  const valid = new Named([['k', 'two words']]);
  const checks = [[], ['k'], ['k', 'v', 'extra']].map(row => check(() => new P([row])));
  checks.push(check(() => P()), check(() => new P([{ [Symbol.iterator]: 1 }])));
  page.TypeError = function Replacement() {};
  try { checks.push(check(() => new P([[]]))); } finally { page.TypeError = E; }
  return [checks, valid instanceof Named, valid instanceof P, P.prototype.constructor === P,
          new page.URL('https://dui.invalid/?a=b').searchParams instanceof P, String(valid)];
});"#,
    );
    let expected = json!([
        [true, true, true, true, true, true],
        true,
        true,
        true,
        true,
        "k=two+words"
    ]);
    assert_eq!(observations, json!([expected, expected, expected]));
}

#[test]
fn read_each_iterator_once_and_preserve_coercion_order() {
    let observations = observe(
        r#"
const trace = [];
const entry = {get [Symbol.iterator]() {
  trace.push('entry');
  return function* () {
    trace.push(this === entry);
    yield { toString(){ trace.push('key'); return 'k'; } };
    yield { toString(){ trace.push('value'); return '+'; } };
  };
}};
const source = {get [Symbol.iterator]() {
  trace.push('source');
  return function* () {
    trace.push(this === source);
    yield entry;
    trace.push('end');
  };
}};
const valid = new URLSearchParams(source);
const record = {get a(){ trace.push('read a');return 'record'; }};
Object.defineProperty(record,Symbol.iterator,{get(){ trace.push('record method');return undefined; }});
const fromRecord = new URLSearchParams(record);
return [trace, String(valid), fromRecord.get('a')];"#,
    );
    assert_eq!(
        observations,
        json!([
            [
                "source",
                true,
                "entry",
                true,
                "key",
                "value",
                "end",
                "record method",
                "read a"
            ],
            "k=%2B",
            "record"
        ])
    );
}

#[test]
fn user_exceptions_survive_even_after_an_invalid_pair() {
    let observations = observe(
        r#"
let previous;
try { new URLSearchParams([[]]); } catch(e) { previous = e; }
return [previous, new frames[0].TypeError(), {name:'TypeError'}, null, 0].map(cause => {
  const nested = {toString() {
    new URLSearchParams([['nested','value']]);
    throw cause;
  }};
  try { new URLSearchParams([['short'], [nested,'second']]); }
  catch(e) { return Object.is(e, cause); }
  return false;
});"#,
    );
    assert_eq!(observations, json!([true, true, true, true, true]));
}

#[test]
fn malformed_iterator_results_and_methods_raise_the_page_type_error() {
    let observations = observe(
        r#"
const invalid = [
  { [Symbol.iterator]: 1 },
  { [Symbol.iterator]() { return null; } },
  { [Symbol.iterator]() { return { next: false }; } },
  { [Symbol.iterator]() { return { next() { return 1; } }; } },
  ['ab'],
  [[Symbol('value'), 'text']]
];
return invalid.map(value => {
  try { new URLSearchParams(value); } catch(e) { return e.constructor === TypeError; }
  return false;
});"#,
    );
    assert_eq!(observations, json!([true, true, true, true, true, true]));
}

#[test]
fn subclass_prototype_and_record_getters_are_observed_once() {
    let observations = observe(
        r#"
const P = frames[0].URLSearchParams;
const trace = [];
const prototype = Object.create(P.prototype);
const target = new Proxy(function(){}, {
  get(owner, key, receiver) {
    if (key === 'prototype') { trace.push('prototype'); return prototype; }
    return Reflect.get(owner, key, receiver);
  }
});
const rec = { get key() {
  trace.push(this === rec);
  return { toString() {trace.push('string');return 'value';} };
}};
Object.defineProperty(rec, Symbol.iterator, {get() { trace.push('method'); return undefined; }});
Object.defineProperty(rec, 'skip', {get() { throw 'non-enumerable'; }});
const params = Reflect.construct(P, [rec], target);
return [trace, Object.getPrototypeOf(params) === prototype, params.get('key')];"#,
    );
    assert_eq!(
        observations,
        json!([["prototype", "method", true, "string"], true, "value"])
    );
}

#[test]
fn symbol_coercion_uses_the_intrinsic_and_never_reads_a_rejected_key() {
    let observations = observe(
        r#"
const page = frames[0];
const E = page.TypeError;
const P = page.URLSearchParams;
const marker = new E('application');
const symbol = Symbol('key');
const invalid = [symbol, [[symbol, 1]], {key: symbol}, {get [symbol]() {throw marker;}}];
page.TypeError = function Replacement() {};
try {
  return invalid.map(input => {
    try { new P(input); } catch(e) { return e.constructor === E && e !== marker; }
    return false;
  });
} finally { page.TypeError = E; }"#,
    );
    assert_eq!(observations, json!([true, true, true, true]));
}

#[test]
fn coercion_cannot_be_repeated_through_a_replaced_window_string() {
    let observations = observe(
        r#"
return [window, frames[0]].map(page => {
  const P = page.URLSearchParams;
  class Child extends P {}
  const saved = page.String;
  const value = { toString() { page.String = () => 'late'; return 'v'; } };
  try {
    const pair = new Child([['k', value]]);
    const record = new P({k: value});
    page.String = () => { throw Error('reentered'); };
    const scalar = new P('k=v');
    return [pair instanceof Child, pair.toString(), record.toString(), scalar.toString()];
  } finally { page.String = saved; }
});"#,
    );
    let expected = json!([true, "k=v", "k=v", "k=v"]);
    assert_eq!(observations, json!([expected, expected]));
}

#[test]
fn revoked_inputs_throw_in_the_interface_window() {
    let observations = observe(
        r#"
const page = frames[0];
const item = Proxy.revocable([], {});
const method = Proxy.revocable(function(){}, {});
item.revoke();
method.revoke();
const record = Proxy.revocable({x: 1}, {
  get() {record.revoke(); return undefined;}
});
return [item.proxy, [item.proxy], {[Symbol.iterator]: method.proxy}, record.proxy]
  .map(input => {
    try { new page.URLSearchParams(input); } catch(e) {return e.constructor === page.TypeError;}
    return false;
  });"#,
    );
    assert_eq!(observations, json!([true, true, true, true]));
}

#[test]
fn record_order_and_unicode_survive_conversion() {
    let observations = observe(
        r#"
const row = {2: 'two', first:'one', '\ud800': 'old', '\udfff': 'new'};
const order = new Proxy(row, {ownKeys() {return ['first','2','\ud800','\udfff'];}});
const keys = new URLSearchParams(order);
const values = new URLSearchParams([['x','one\udfff'],['x','\ud800\udfff']]);
return [[...keys], values.getAll('x'), new URLSearchParams(null).get('null'),
        new URLSearchParams(undefined).size];"#,
    );
    assert_eq!(
        observations,
        json!([
            [["first", "one"], ["2", "two"], ["�", "new"]],
            ["one�", "\u{103ff}"],
            "",
            0
        ])
    );
}

#[test]
fn completed_iterator_does_not_read_a_terminal_value() {
    let observations = observe(
        r#"
const log = [];
const init = {[Symbol.iterator]() {
  let count=0;
  return {next() {
    count++;
    return {
      get done() {log.push('done');return count>1;},
      get value() {log.push('value');if(count>1) throw Error('after done');return ['a',1];}
    };
  }};
}};
return [new URLSearchParams(init).get('a'), log];"#,
    );
    assert_eq!(observations, json!(["1", ["done", "value", "done"]]));
}

#[test]
fn omitted_arguments_do_not_read_inherited_array_indices() {
    let observations = observe(
        r#"
return [window, frames[0]].map(page => {
  let reads = 0;
  const P = page.URLSearchParams;
  try {
    Object.defineProperty(Array.prototype, 0, {
      get() { reads++; throw new Error('inherited argument'); }, configurable: true
    });
    return [new P().size, new P(undefined).size, new P('k=v').get('k'), reads];
  } finally {
    delete Array.prototype[0];
  }
});"#,
    );
    assert_eq!(observations, json!([[0, 0, "v", 0], [0, 0, "v", 0]]));
}
