//! Constructor and registration effects through the bundled browserless worker.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn run(script: &str, boxes: Value, width: u32, height: u32) -> (Value, Value) {
    let root = tempfile::tempdir().expect("built example");
    let html = root.path().join("index.html");
    let measurements = root.path().join("boxes.json");
    fs::write(
        &measurements,
        json!({"round":1,"boxes":boxes,"lookups":[]}).to_string(),
    )
    .expect("measurements");
    fs::write(
        &html,
        r#"<!doctype html><body><section><div></div></section><iframe></iframe><pre></pre><script src="app.js"></script></body>"#,
    )
    .expect("document");
    fs::write(
        root.path().join("app.js"),
        format!(
            r#"const target = document.querySelector('div'), root = target.parentElement;
const write = value => document.querySelector('pre').textContent = JSON.stringify(value);
const make = options => new IntersectionObserver(() => {{}}, options);
const attempt = fn => {{
  try {{ fn(); return 'ok'; }} catch (e) {{ return e.name; }}
}};
{script}"#,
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
            measurement_feedback: Some(measurements),
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]), "{result}");
    let text = result["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre>"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("observed result")
        .0;
    (
        serde_json::from_str(text).expect("observations are JSON"),
        result,
    )
}

fn observed(script: &str) -> Value {
    run(script, json!({}), 390, 844).0
}

#[test]
fn invalid_construction_cannot_enroll_even_an_empty_sweep() {
    for (width, height) in [(390, 844), (1440, 920)] {
        let (values, result) = run(
            r#"
const invalid = [
  () => new IntersectionObserver(), () => new IntersectionObserver({handleEvent(){}}),
  () => make(''), () => make(0), () => make(false), () => make(Symbol()),
  () => make({root: document.createTextNode('')}), () => make({root: document.createDocumentFragment()}),
  () => make({root: {nodeType:1}}), () => make({root: Object.create(Element.prototype)}),
  () => make({root: new Proxy(target, {})}), () => make({root: window}),
  () => make({rootMargin: '1em'}), () => make({scrollMargin: 'calc(1px)'}),
  () => make({rootMargin: null}), () => make({threshold: Number.NaN}),
  () => make({threshold: 1 + Number.EPSILON}), () => make({threshold: -Number.MIN_VALUE})
];
write(invalid.map(construct => attempt(() => construct().observe(target))));"#,
            json!({"/html[1]/body[1]/section[1]/div[1]":{"x":0,"y":1600,"width":20,"height":20}}),
            width,
            height,
        );
        let mut expected = vec!["TypeError"; 12];
        expected.extend(["SyntaxError"; 3]);
        expected.extend(["TypeError", "RangeError", "RangeError"]);
        assert_eq!(values, json!(expected));
        assert!(result["measurementReads"].get("intersections").is_none());
        assert_eq!(result["viewportScrollThrough"]["scrolled"], false);
    }
}

#[test]
fn web_idl_conversion_precedes_initialization_in_member_order() {
    let observed = observed(
        r#"
const trace = [];
const source = {
  get delay(){trace.push('delay'); return {valueOf(){trace.push('long'); return 25.5;}}},
  get root(){trace.push('root'); return document;},
  get rootMargin(){trace.push('rootMargin'); return {toString(){trace.push('string');return 'invalid';}}},
  get scrollMargin(){trace.push('scrollMargin'); return '1em';},
  get threshold(){trace.push('threshold'); return [2, {valueOf(){trace.push('double');return .5;}}];},
  get trackVisibility(){trace.push('trackVisibility'); return true;}
};
const errors = [
  attempt(() => new IntersectionObserver(null, source)),
  attempt(() => make(Object.create(source))),
  attempt(() => make({rootMargin:'1em',threshold:NaN})),
  attempt(() => make({scrollMargin:'1em',threshold:2})),
  attempt(() => make({root:42,get rootMargin(){throw Error('late');}})),
  attempt(() => make({threshold:[2,Infinity], get trackVisibility(){throw Error('late');}})),
  attempt(() => make({rootMargin: Symbol()})),
  attempt(() => make({delay:1n}))
];
const sentinel = {};
let preserved;
try { make({rootMargin:'1em',threshold:[2],get trackVisibility(){throw sentinel;}}); }
catch(e){ preserved = e === sentinel; }
write([trace, errors, preserved]);"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                "delay",
                "long",
                "root",
                "rootMargin",
                "string",
                "scrollMargin",
                "threshold",
                "double",
                "trackVisibility"
            ],
            [
                "TypeError",
                "SyntaxError",
                "TypeError",
                "SyntaxError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError"
            ],
            true
        ])
    );
}

#[test]
fn frozen_attributes_and_errors_belong_to_the_constructor_window() {
    let observed = observed(
        r#"
const created = document.body.appendChild(document.createElement('iframe')).contentWindow;
write([window, frames[0], created].map(page => {
  const P = page.IntersectionObserver;
  const {TypeError:T, RangeError:R, DOMException:D, Array:A} = page;
  const check = (fn, E, name) => {
    try { fn(); return false; } catch(e) {
      return e.name === name && e instanceof E && e.constructor === E && Object.getPrototypeOf(e) === E.prototype;
    }
  };
  class Child extends P {}
  const option = {root:document,threshold:[.9,.125,.125]};
  const child = new Child(() => {}, option);
  const foreign = new P(() => {},{root:frames[0].document.body});
  option.threshold.length = 0;
  const attrs = ['root','rootMargin','scrollMargin','thresholds','delay','trackVisibility'];
  const descriptors = attrs.every(key => {
    const d = Object.getOwnPropertyDescriptor(P.prototype,key);
    return d && d.enumerable && d.configurable && d.get && !d.set &&
      !Object.hasOwn(child,key) && !Reflect.set(child,key,1) &&
      check(() => d.get.call({}), T, 'TypeError');
  });
  const saved = [page.String,page.Array,page.TypeError,page.RangeError,page.DOMException];
  const revoked = Proxy.revocable([], {}); revoked.revoke();
  try {
    page.String = page.Array = page.TypeError = page.RangeError = page.DOMException = function Replaced(){};
    return [
      descriptors, child instanceof Child && child instanceof P && P.prototype.constructor===P,
      child.root === document && foreign.root === frames[0].document.body,
      child.thresholds instanceof A && Object.isFrozen(child.thresholds) &&
        child.thresholds !== child.thresholds, child.thresholds,
      child.rootMargin, child.scrollMargin, child.delay, child.trackVisibility,
      new P(()=>{},{rootMargin:{toString(){return '1in';}}}).rootMargin,
      check(()=>P(()=>{}),T,'TypeError'), check(()=>new P(0),T,'TypeError'),
      check(()=>new P(()=>{},{rootMargin:'no'}),D,'SyntaxError'),
      check(()=>new P(()=>{},{threshold:2}),R,'RangeError'),
      check(()=>new P(()=>{},{threshold:revoked.proxy}),T,'TypeError'),
      check(()=>new P(()=>{},{threshold:1n}),T,'TypeError'),
      check(()=>new P(()=>{},{scrollMargin:Symbol()}),T,'TypeError'),
      check(()=>child.observe(document),T,'TypeError'),
      check(()=>child.unobserve(null),T,'TypeError'), child.takeRecords() instanceof A
    ];
  } finally { [page.String,page.Array,page.TypeError,page.RangeError,page.DOMException] = saved; }
}));"#,
    );
    let expected = json!([
        true,
        true,
        true,
        true,
        [0.125, 0.125, 0.9],
        "0px 0px 0px 0px",
        "0px 0px 0px 0px",
        0,
        false,
        "96px 96px 96px 96px",
        true,
        true,
        true,
        true,
        true,
        true,
        true,
        true,
        true,
        true
    ]);
    assert_eq!(observed, json!([expected, expected, expected]));
}

#[test]
fn iterator_methods_and_conversions_run_once_and_preserve_user_exceptions() {
    let values = observed(
        r#"
const trace = [];
const source = {
  get [Symbol.iterator]() {
    trace.push('method');
    return function() {
      trace.push(this === source);
      let index = 0;
      const iterator = {get next(){
        trace.push('next getter');
        return function() {
          trace.push(this === iterator);
          const n = index++;
          return {
            get done(){trace.push('done');return n >= 2;},
            get value(){
              trace.push('value');
              if (n >= 2) throw Error('terminal value');
              return {valueOf(){
                trace.push('convert');
                make({rootMargin:'2in', threshold:[0.5,0]}).disconnect();
                return n === 0 ? 0.75 : 0.125;
              }};
            }
          };
        };
      }};
      return iterator;
    };
  }
};
const observer = make({rootMargin:'1pc', threshold:source});
let closed = false, later = false;
const marker = new RangeError('from page');
const bad = {
  [Symbol.iterator]() {return {
    next(){return {value: {valueOf(){throw marker;}}};},
    return(){closed=true;return {};}
  };}
};
let same;
try { make({threshold:bad, get trackVisibility(){later=true;}}); }
catch(e){same = e === marker;}
const invalid = [
  {[Symbol.iterator]:false}, {[Symbol.iterator](){return 1;}},
  {[Symbol.iterator](){return {next:0};}}, {[Symbol.iterator](){return {next(){return null;}};}},
  [1n], [Symbol()], [,0], [2,NaN], [Infinity]
];
write([trace, observer.thresholds, observer.rootMargin, closed, later, same,
       invalid.map(threshold=>attempt(()=>make({threshold})))]);"#,
    );
    assert_eq!(
        values,
        json!([
            [
                "method",
                true,
                "next getter",
                true,
                "done",
                "value",
                "convert",
                true,
                "done",
                "value",
                "convert",
                true,
                "done"
            ],
            [0.125, 0.75],
            "16px 16px 16px 16px",
            false,
            false,
            true,
            vec!["TypeError"; 9]
        ])
    );
}

#[test]
fn scalar_and_sequence_branches_keep_duplicates_and_double_boundaries() {
    let values = observed(
        r#"
const branch = { [Symbol.iterator]:null, valueOf(){return .375;} };
const choices = [undefined,null,true,'0.125',new Number(.5),branch,[],new Set(),
                 new Set([.875,.125]),new Float64Array([.5,.5,.25])];
const limits = [1,1 - Number.EPSILON,Number.MIN_VALUE,0,-0];
const exact = make({threshold:limits}).thresholds;
const repeated = Array.from({length:2050}, (_,i)=>(i%2 ? .75 : .25));
const large = make({rootMargin:'/*'+'a'.repeat(70000)+'*/.25in',threshold:repeated});
const invalid = attempt(()=>make({scrollMargin:'1px'+' '.repeat(70000)+'no'}));
write([choices.map(threshold=>make({threshold}).thresholds),
       exact[3] === 1 - Number.EPSILON, exact[2] === Number.MIN_VALUE,
       Object.is(make({threshold:-0}).thresholds[0],-0), large.thresholds.length,
       large.thresholds[1024],large.thresholds[1025],large.rootMargin,invalid,
       make(null).thresholds, make(function(){}).thresholds]);"#,
    );
    assert_eq!(
        values,
        json!([
            [
                [0],
                [0],
                [1],
                [0.125],
                [0.5],
                [0.375],
                [0],
                [0],
                [0.125, 0.875],
                [0.25, 0.5, 0.5]
            ],
            true,
            true,
            true,
            2050,
            0.25,
            0.75,
            "24px 24px 24px 24px",
            "SyntaxError",
            [0],
            [0]
        ])
    );
}

#[test]
fn both_margin_attributes_share_the_css_grammar_and_canonical_units() {
    let values = observed(
        r#"
const pairs = [
  ['1in -2.54cm 25.4mm 101.6Q', '3pt 1pc'],
  ['+2.5E1%/**/-.5PX 1px', '1%2p\\78'],
  ['/*comment*/', '1\\70 x 2px 3% 4px'],
  ['1.125px .5%', '-0%'],
  ['10cm 10mm 10q 10pt', '-.25px 1.75%'],
];
const invalid = ['0','1px-2px','1px 2px 3px 4px 5px','1em','calc(1px)','1%px','NaNpx','1.px','1 px','1p/**/x'];
write([pairs.map(([rootMargin,scrollMargin])=>{
  const io = make({rootMargin,scrollMargin});
  return [io.rootMargin,io.scrollMargin];
}), ['rootMargin','scrollMargin'].map(name=>invalid.every(value=>
  attempt(()=>make({[name]:value}))==='SyntaxError'))]);"#,
    );
    assert_eq!(
        values,
        json!([
            [
                ["96px -96px 96px 96px", "4px 16px 4px 16px"],
                ["25% -1px 1px -1px", "1% 2px 1% 2px"],
                ["0px 0px 0px 0px", "1px 2px 3% 4px"],
                ["1px 0.5% 1px 0.5%", "0% 0% 0% 0%"],
                ["377px 37px 9px 13px", "-1px 1.75% -1px 1.75%"]
            ],
            [true, true]
        ])
    );
}

#[test]
fn delay_and_visibility_conversion_do_not_claim_unmeasured_notifications() {
    let (values, result) = run(
        r#"
let calls = 0;
const samples = [{delay:'125.9'}, {delay:-1}, {delay:2**32+7}, {delay:NaN},
                 {trackVisibility:true}, {trackVisibility:1,delay:99}, {trackVisibility:{},delay:123.9}];
const options = samples.map(value=>{
  const io = make(value);
  io.disconnect();
  return [io.delay,io.trackVisibility];
});
for (const opt of [{delay:8},{trackVisibility:true}])
  new IntersectionObserver(()=>{calls++;}, opt).observe(target);
queueMicrotask(()=>write([options,calls]));"#,
        json!({"/html[1]/body[1]/section[1]/div[1]":{"x":0,"y":0,"width":40,"height":20}}),
        390,
        844,
    );
    assert_eq!(
        values,
        json!([
            [
                [125, false],
                [-1, false],
                [7, false],
                [0, false],
                [100, true],
                [100, true],
                [123, true]
            ],
            0
        ])
    );
    let evidence = &result["measurementReads"]["intersections"];
    assert_eq!(evidence["unknownByReason"]["delay"], 1);
    assert_eq!(evidence["unknownByReason"]["trackVisibility"], 1);
    assert_eq!(evidence["callbacks"], 0);
    for name in [
        "IntersectionObserver.delay",
        "IntersectionObserver.trackVisibility",
    ] {
        assert!(
            result["missingBrowserApis"]
                .as_array()
                .expect("missing")
                .contains(&json!(name))
        );
    }
}

fn boxes() -> Value {
    json!({
        "/html[1]/body[1]/section[1]":{"x":100,"y":100,"width":200,"height":80,
            "clientLeft":2,"clientTop":4,"clientWidth":180,"clientHeight":70},
        "/html[1]/body[1]/section[1]/div[1]":{"x":105,"y":70,"width":20,"height":40}
    })
}

#[test]
fn measured_geometry_keeps_parsed_sides_private_and_uses_width_on_both_axes() {
    for (width, height) in [(390, 844), (1440, 920)] {
        let (values, report) = run(
            r#"
const calls = [];
const options = {root,rootMargin:'10% 1in -5px 2%',scrollMargin:'2px',threshold:[.75,.25]};
const io = new IntersectionObserver(function(entries, self) {
  const [e] = entries;
  const rect = r=>[r.x,r.y,r.width,r.height];
  calls.push([this===io,self===io,entries instanceof Array,e.target===target,e.isIntersecting,
    e.intersectionRatio,rect(e.boundingClientRect),rect(e.rootBounds),rect(e.intersectionRect)]);
  self.disconnect();
}, options);
options.rootMargin = '1em';
Object.defineProperties(io,{root:{value:null},rootMargin:{value:'1em'},thresholds:{value:[]}});
io.observe(target);
io.observe(target);
const fractional = new IntersectionObserver(([entry], self) => {
  calls.push([self.rootMargin,entry.rootBounds.top,entry.rootBounds.left]);
  self.disconnect();
},{root, rootMargin:'10q 1.25%'});
fractional.observe(target);
queueMicrotask(()=>write(calls));"#,
            boxes(),
            width,
            height,
        );
        assert_eq!(
            values,
            json!([
                [
                    true,
                    true,
                    true,
                    true,
                    true,
                    0.75,
                    [105, 70, 20, 40],
                    [96, 80, 300, 95],
                    [105, 80, 20, 30]
                ],
                ["9px 1.25% 9px 1.25%", 91, 97.5]
            ])
        );
        assert_eq!(report["measurementReads"]["intersections"]["checks"], 2);
    }
}

#[test]
fn document_and_implicit_roots_use_the_selected_viewport() {
    for (width, height, expected) in [
        (390, 844, json!([10, -39, 385, 883, 0.78])),
        (1440, 920, json!([10, -144, 1435, 1064, 1])),
    ] {
        let (entries, report) = run(
            r#"
const entries = [];
for (const root of [null,document]) {
  const io = new IntersectionObserver(([e],self)=>{
    const b = e.rootBounds;
    entries.push([b.x,b.y,b.width,b.height,e.intersectionRatio]);
    self.disconnect();
  },{root,rootMargin:'5% 5px -5% -10px',scrollMargin:'5% 0px'});
  io.observe(target);
}
queueMicrotask(()=>write(entries));"#,
            json!({"/html[1]/body[1]/section[1]/div[1]":{"x":10,"y":-50,"width":20,"height":50}}),
            width,
            height,
        );
        // The bottom margins cancel. The top grows by 10% of viewport width.
        assert_eq!(entries, json!([expected, expected]));
        assert_eq!(report["measurementReads"]["intersections"]["checks"], 2);
    }
}

#[test]
fn scroll_margin_and_root_margin_use_the_same_unexpanded_scrollport() {
    let script = r#"
root.style.overflow='auto';
const events = [];
const io = new IntersectionObserver(([e],self) => {
  const b = e.rootBounds;
  events.push([b.x,b.y,b.width,b.height,e.intersectionRatio]);
  self.disconnect();
},{root,rootMargin:'5% 0px',scrollMargin:'10% 0px'});
io.observe(target);
queueMicrotask(()=>write(events));"#;
    let (events, _) = run(script, boxes(), 390, 844);
    assert_eq!(events, json!([[102, 77, 180, 124, 0.825]]));
    let mut partial = boxes();
    partial["/html[1]/body[1]/section[1]"]["clientWidth"] = Value::Null;
    let (events, report) = run(script, partial, 390, 844);
    assert_eq!(events, json!([]));
    assert_eq!(
        report["measurementReads"]["intersections"]["unknownByReason"]["margin"],
        1
    );
}

#[test]
fn missing_boxes_clips_and_frame_coordinates_do_not_reuse_unrelated_evidence() {
    let mut feedback = boxes();
    feedback["/html[1]/body[1]/div[1]"] = json!({"x":0,"y":0,"width":100,"height":200});
    feedback["/html[1]/body[1]/pre[1]"] = json!({"x":100,"y":60,"width":40,"height":100});
    let (values, result) = run(
        r#"
root.style.overflow = 'auto';
const frame = frames[0], foreign = frame.document.createElement('div');
frame.document.body.appendChild(foreign);
const calls = [];
function observe(el, opts, Constructor=IntersectionObserver) {
  const io = new Constructor(()=>calls.push('unexpected'), opts);
  io.observe(el);
}
observe(target,{root:document.querySelector('iframe')});
observe(target,{root:document.querySelector('pre')});
observe(target,{root:target});
observe(target,{root:document.body});
observe(document.querySelector('iframe'),{});
observe(target,{root:frame.document});
observe(foreign,{},frame.IntersectionObserver);
observe(target,{scrollMargin:'30%'});
queueMicrotask(()=>write(calls));"#,
        feedback,
        390,
        844,
    );
    assert_eq!(values, json!([]));
    let evidence = &result["measurementReads"]["intersections"];
    assert_eq!(evidence["checks"], 8, "{evidence}");
    assert_eq!(evidence["unknownChecks"], 8);
    assert_eq!(
        evidence["unknownByReason"],
        json!({"target":2,"root":5,"margin":1})
    );
}

#[test]
fn failed_and_nested_constructors_cannot_replace_a_sweeping_observers_data() {
    let (values, result) = run(
        r#"
const trace = [];
const io = new IntersectionObserver(([e], self) => {
  trace.push([e.rootBounds.y,e.intersectionRatio,self.thresholds.length]);
  if (trace.length === 1) {
    const padding = ' '.repeat(70000);
    trace.push(attempt(()=>make({rootMargin:padding+'bad',threshold:Array(4097).fill(.5)})));
  } else {
    make({rootMargin:'80px',threshold:[.125]}).disconnect();
  }
}, {rootMargin:'10px 0px',threshold:Array(2049).fill(.75)});
io.observe(target);
queueMicrotask(()=>{
  for (const y of [35,36,40,0]) scrollTo(0,y);
  io.disconnect();
  write(trace);
});"#,
        json!({"/html[1]/body[1]/section[1]/div[1]":{"x":0,"y":0,"width":80,"height":100}}),
        390,
        844,
    );
    assert_eq!(
        values,
        json!([
            [-10, 1, 2049],
            "SyntaxError",
            [-10, 0.74, 2049],
            [-10, 1, 2049]
        ])
    );
    assert_eq!(result["measurementReads"]["intersections"]["checks"], 5);
}

#[test]
fn cancelled_tickets_and_repeated_thresholds_only_notify_on_a_real_crossing() {
    let (values, result) = run(
        r#"
const trace = [];
const io = new IntersectionObserver(([e]) => trace.push([e.isIntersecting,e.intersectionRatio]),
  {root:document,threshold:new Float64Array([.75,.25,.75,0])});
io.observe(target);
io.unobserve(target);
io.observe(target);
io.disconnect();
io.observe(target);
queueMicrotask(() => {
  for (const y of [10,25,26,50,75,76,100,101,0]) scrollTo(0,y);
  io.disconnect();
  write(trace);
});"#,
        json!({"/html[1]/body[1]/section[1]/div[1]":{"x":0,"y":0,"width":80,"height":100}}),
        390,
        844,
    );
    assert_eq!(
        values,
        json!([[true, 1], [true, 0.74], [true, 0.24], [false, 0], [true, 1]])
    );
    let evidence = &result["measurementReads"]["intersections"];
    assert_eq!(evidence["callbacks"], 5);
    assert_eq!(evidence["checks"], 10);
}
