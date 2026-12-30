//! Popover behavior observed through the bundled worker.
use super::{BrowserlessExecutionJob, BrowserlessRenderer, tree_node_with_id};
use dui_ports::Renderer as _;
use serde_json::{Value, json};

#[track_caller]
fn run(page: &str) -> Value {
    run_at(page, 390, 844)
}

#[track_caller]
fn run_at(page: &str, width: u32, height: u32) -> Value {
    let root = tempfile::tempdir().expect("artifact root");
    let html = root.path().join("index.html");
    std::fs::write(&html, page).expect("build");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().into(),
            html,
            base_url: "https://generated.example/".into(),
            document_scripts: true,
            state: json!({}),
            width,
            height,
            probe_global: Some("__probe".into()),
            ..BrowserlessExecutionJob::default()
        })
        .expect("run application")
        .output;
    assert_eq!(
        output["completedWithoutFatalError"], true,
        "{}",
        output["errors"]
    );
    output
}

#[test]
fn visibility_selectors_styles_and_tree() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"><style>
    #p::before { color: rgb(1, 2, 3); }
    #p:popover-open::before { color: rgb(4, 5, 6); }
  </style></head><body>
    <button id="trigger" popovertarget="p">toggle</button>
    <main id="box"><div id="p" popover>popover</div></main>
    <div id="closed" popover>closed</div>
    <div id="plain">plain</div>
  <script type="module">
    const p = document.getElementById('p');
    const trigger = document.getElementById('trigger');
    const events = [];
    const read = () => ({
      open: p.matches(':popover-open'),
      notOpen: p.matches(':not(:popover-open)'),
      isOpen: p.matches(':is(div:popover-open)'),
      child: p.matches('main > div:popover-open'),
      descendant: p.matches('body main div:popover-open'),
      nth: p.matches(':nth-child(1 of :popover-open)'),
      query: document.querySelectorAll('body main div:popover-open').length,
      has: document.getElementById('box').matches('main:has(> div:popover-open)'),
      display: getComputedStyle(p).display,
      pseudoColor: getComputedStyle(p, '::before').color,
    });
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([
        type, event.oldState, event.newState, event.source?.id ?? null, p.matches(':popover-open'),
      ]));
    }
    window.__probe = { initial: read() };
    setTimeout(() => {
      p.showPopover();
      window.__probe.shown = read();
      setTimeout(() => {
        window.__probe.eventsAfterShow = events.slice();
        p.hidePopover();
        window.__probe.hidden = read();
        setTimeout(() => {
          window.__probe.eventsAfterHide = events.slice();
          trigger.click();
          window.__probe.clicked = read();
          setTimeout(() => {
            window.__probe.eventsFinal = events.slice();
          }, 0);
        }, 0);
      }, 0);
    }, 0);
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe["initial"],
        json!({
          "open": false,
          "notOpen": true,
          "isOpen": false,
          "child": false,
          "descendant": false,
          "nth": false,
          "query": 0,
          "has": false,
          "display": "none",
          "pseudoColor": "rgb(1, 2, 3)",
        })
    );
    assert_eq!(
        probe["shown"],
        json!({
          "open": true,
          "notOpen": false,
          "isOpen": true,
          "child": true,
          "descendant": true,
          "nth": true,
          "query": 1,
          "has": true,
          "display": "block",
          "pseudoColor": "rgb(4, 5, 6)",
        })
    );
    assert_eq!(
        probe["hidden"],
        json!({
          "open": false,
          "notOpen": true,
          "isOpen": false,
          "child": false,
          "descendant": false,
          "nth": false,
          "query": 0,
          "has": false,
          "display": "none",
          "pseudoColor": "rgb(1, 2, 3)",
        })
    );
    assert_eq!(probe["clicked"]["open"], json!(true));
    assert_eq!(probe["clicked"]["display"], json!("block"));
    assert_eq!(
        probe["eventsFinal"],
        json!([
            ["beforetoggle", "closed", "open", null, false],
            ["toggle", "closed", "open", null, true],
            ["beforetoggle", "open", "closed", null, true],
            ["toggle", "open", "closed", null, false],
            ["beforetoggle", "closed", "open", "trigger", false],
            ["toggle", "closed", "open", "trigger", true],
        ])
    );
    let node = |id| tree_node_with_id(&output["tree"], id).expect("element");
    assert_eq!(node("p")["popover"], json!({"open":true}));
    assert_eq!(node("closed")["popover"], json!({"open":false}));
    assert!(node("plain").get("popover").is_none());
}

#[test]
fn validity_force_cancel_and_reflection() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"></head><body><div id="p" popover>popover</div><script type="module">
    const p = document.getElementById('p');
    const result = {};
    const errorName = (callback) => {
      try {
        callback();
        return null;
      } catch (error) {
        return error.name;
      }
    };
    result.noPopover = errorName(() => document.createElement('div').showPopover());
    result.detached = errorName(() => {
      const element = document.createElement('div');
      element.popover = '';
      element.showPopover();
    });
    result.nullOptions = errorName(() => p.showPopover(null));
    p.hidePopover();
    result.textOptions = errorName(() => p.showPopover('text'));
    result.badSource = errorName(() => p.showPopover({ source: document.createElementNS('http://www.w3.org/2000/svg', 'svg') }));
    result.undefinedSource = errorName(() => p.showPopover({ source: undefined }));
    result.openAfterUndefinedSource = p.matches(':popover-open');
    p.hidePopover();
    result.undefinedForce = p.togglePopover({ force: undefined });
    result.openAfterUndefinedForce = p.matches(':popover-open');
    p.hidePopover();
    p.showPopover();
    result.repeatShow = errorName(() => p.showPopover());
    result.openAfterRepeat = p.matches(':popover-open');
    result.forceFalse = p.togglePopover(false);
    result.closedAfterForceFalse = p.matches(':popover-open');
    result.forceFalseAgain = p.togglePopover(false);
    result.forceTrue = p.togglePopover(true);
    result.forceTrueAgain = p.togglePopover(true);
    result.defaultToggle = p.togglePopover();
    const canceler = (event) => event.preventDefault();
    p.addEventListener('beforetoggle', canceler, { once: true });
    p.showPopover();
    result.canceledOpen = p.matches(':popover-open');
    const invalid = document.createElement('div');
    invalid.setAttribute('popover', 'noise');
    result.invalidReflection = invalid.popover;
    invalid.popover = null;
    result.clearedReflection = [invalid.popover, invalid.hasAttribute('popover')];
    result.reflections = [p.popover, document.createElement('div').popover];
    window.__probe = result;
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe,
        &json!({
          "noPopover": "NotSupportedError",
          "detached": "InvalidStateError",
          "nullOptions": null,
          "textOptions": "TypeError",
          "badSource": "TypeError",
          "undefinedSource": null,
          "openAfterUndefinedSource": true,
          "undefinedForce": true,
          "openAfterUndefinedForce": true,
          "repeatShow": null,
          "openAfterRepeat": true,
          "forceFalse": false,
          "closedAfterForceFalse": false,
          "forceFalseAgain": false,
          "forceTrue": true,
          "forceTrueAgain": true,
          "defaultToggle": false,
          "canceledOpen": false,
          "invalidReflection": "manual",
          "clearedReflection": [null, false],
          "reflections": ["auto", null],
        })
    );
}

#[test]
fn button_and_input_activation() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"></head><body>
    <button id="toggle" popovertarget="p">toggle</button>
    <button id="show" popovertarget="p" popovertargetaction="show">show</button>
    <button id="hide" popovertarget="p" popovertargetaction="hide">hide</button>
    <input id="input-button" type="button" popovertarget="p" value="input">
    <form>
      <button id="submit" popovertarget="p">submit</button>
      <button id="form-button" type="button" popovertarget="p">form button</button>
    </form>
    <button id="disabled" disabled popovertarget="p">disabled</button>
    <div id="p" popover>popover</div>
  <script type="module">
    const $ = (id) => document.getElementById(id);
    const p = $('p');
    const result = {
      reflection: {
        toggle: $('toggle').popoverTargetElement?.id ?? null,
        submit: $('submit').popoverTargetElement?.id ?? null,
        disabled: $('disabled').popoverTargetElement?.id ?? null,
        actions: [$('toggle').popoverTargetAction, $('show').popoverTargetAction, $('hide').popoverTargetAction],
      },
    };
    const open = () => p.matches(':popover-open');
    $('toggle').click();
    result.toggleOpen = open();
    $('toggle').click();
    result.toggleClosed = open();
    $('show').click();
    $('show').click();
    result.repeatShow = open();
    $('hide').click();
    result.hidden = open();
    $('input-button').click();
    result.inputOpen = open();
    $('hide').click();
    $('submit').click();
    result.submitDidNotOpen = !open();
    $('form-button').click();
    result.formButtonOpen = open();
    $('hide').click();
    $('disabled').click();
    result.disabledDidNotOpen = !open();
    const explicit = document.createElement('section');
    explicit.id = 'explicit-target';
    document.body.append(explicit);
    $('toggle').popoverTargetElement = explicit;
    result.explicit = [$('toggle').getAttribute('popovertarget'), $('toggle').popoverTargetElement?.id ?? null];
    $('toggle').popoverTargetElement = null;
    result.explicitCleared = [$('toggle').getAttribute('popovertarget'), $('toggle').popoverTargetElement];
    window.__probe = result;
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe,
        &json!({
          "reflection": {
            "toggle": "p",
            "submit": "p",
            "disabled": "p",
            "actions": ["toggle", "show", "hide"],
          },
          "toggleOpen": true,
          "toggleClosed": false,
          "repeatShow": true,
          "hidden": false,
          "inputOpen": true,
          "submitDidNotOpen": true,
          "formButtonOpen": true,
          "disabledDidNotOpen": true,
          "explicit": ["", "explicit-target"],
          "explicitCleared": [null, null],
        })
    );
}

#[test]
fn auto_manual_and_hint_ancestry() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"></head><body>
    <div id="a" popover>a</div>
    <div id="b" popover>b</div>
    <div id="manual" popover="manual">manual</div>
    <div id="parent" popover>parent<div id="child" popover>child</div></div>
    <div id="auto-hint-parent" popover>auto hint parent<button id="hint-source" popovertarget="hint-child">hint</button></div>
    <div id="hint-child" popover="hint">hint child</div>
    <div id="hint-other" popover="hint">hint other</div>
  <script type="module">
    const $ = (id) => document.getElementById(id);
    const open = (id) => $(id).matches(':popover-open');
    const states = (ids) => Object.fromEntries(ids.map((id) => [id, open(id)]));
    const result = {};
    $('a').showPopover();
    $('b').showPopover();
    result.siblingAuto = states(['a', 'b']);
    $('manual').showPopover();
    result.manualIndependent = states(['a', 'b', 'manual']);
    $('b').hidePopover();
    $('manual').hidePopover();
    $('parent').showPopover();
    $('child').showPopover();
    result.nestedAuto = states(['parent', 'child']);
    $('a').showPopover();
    result.unrelatedAutoClosesStack = states(['a', 'parent', 'child']);
    $('a').hidePopover();
    $('auto-hint-parent').showPopover();
    $('hint-child').showPopover({ source: $('hint-source') });
    result.parentWithHint = states(['auto-hint-parent', 'hint-child']);
    $('hint-other').showPopover();
    result.secondHintReplacesFirstButKeepsAuto = states(['auto-hint-parent', 'hint-child', 'hint-other']);
    $('auto-hint-parent').hidePopover();
    result.hidingUnrelatedAutoKeepsHint = states(['auto-hint-parent', 'hint-other']);
    window.__probe = result;
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe,
        &json!({
          "siblingAuto": { "a": false, "b": true },
          "manualIndependent": { "a": false, "b": true, "manual": true },
          "nestedAuto": { "parent": true, "child": true },
          "unrelatedAutoClosesStack": { "a": true, "parent": false, "child": false },
          "parentWithHint": { "auto-hint-parent": true, "hint-child": true },
          "secondHintReplacesFirstButKeepsAuto": {
            "auto-hint-parent": true,
            "hint-child": false,
            "hint-other": true,
          },
          "hidingUnrelatedAutoKeepsHint": { "auto-hint-parent": false, "hint-other": true },
        })
    );
}

#[test]
fn removal_without_toggle() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"></head><body><div id="p" popover="manual">popover</div><script type="module">
    const p = document.getElementById('p');
    const events = [];
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([type, event.oldState, event.newState]));
    }
    window.__probe = {};
    p.showPopover();
    setTimeout(() => {
      events.length = 0;
      p.remove();
      window.__probe.sync = {
        open: p.matches(':popover-open'),
        connected: p.isConnected,
        events: events.slice(),
      };
      setTimeout(() => {
        window.__probe.afterTask = events.slice();
      }, 0);
    }, 0);
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe,
        &json!({
          "sync": { "open": false, "connected": false, "events": [] },
          "afterTask": [],
        })
    );
}

#[test]
fn coalesced_toggle_tasks() {
    let output = run(
        r###"<!doctype html><html><head><meta charset="utf-8"></head><body><div id="p" popover>popover</div><script type="module">
    const p = document.getElementById('p');
    const events = [];
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([type, event.oldState, event.newState]));
    }
    p.showPopover();
    p.hidePopover();
    window.__probe = { sync: events.slice() };
    setTimeout(() => {
      window.__probe.firstDrain = events.slice();
      p.showPopover();
      setTimeout(() => {
        events.length = 0;
        p.hidePopover();
        p.showPopover();
        window.__probe.reopenSync = events.slice();
        setTimeout(() => {
          window.__probe.reopenDrain = events.slice();
        }, 0);
      }, 0);
    }, 0);
  </script></body></html>"###,
    );
    let probe = &output["probe"];
    assert_eq!(
        probe,
        &json!({
          "sync": [
            ["beforetoggle", "closed", "open"],
            ["beforetoggle", "open", "closed"],
          ],
          "firstDrain": [
            ["beforetoggle", "closed", "open"],
            ["beforetoggle", "open", "closed"],
            ["toggle", "closed", "closed"],
          ],
          "reopenSync": [
            ["beforetoggle", "open", "closed"],
            ["beforetoggle", "closed", "open"],
          ],
          "reopenDrain": [
            ["beforetoggle", "open", "closed"],
            ["beforetoggle", "closed", "open"],
            ["toggle", "open", "open"],
          ],
        })
    );
}

#[test]
fn autofocus_restoration_and_reentrant_show_are_visible_at_both_sizes() {
    for (width, height) in [(390, 844), (1440, 920)] {
        let output = run_at(
            r#"<!doctype html><body>
<button id="source">Open</button><section id="menu" popover><input id="target" autofocus></section>
<div id="other" popover></div>
<script type="module">
const source = document.getElementById("source");
const menu = document.getElementById("menu");
const other = document.getElementById("other");
const events = window.__probe = [];
source.focus();
menu.addEventListener("beforetoggle", e => {
  try { other.showPopover(); } catch(error) { events.push([e.newState, error.name]); }
});
menu.showPopover({source});
events.push([document.activeElement.id,menu.matches(":popover-open")]);
menu.hidePopover();
events.push([document.activeElement.id,menu.matches(":popover-open")]);
other.showPopover();
events.push(other.matches(":popover-open"));
</script>"#,
            width,
            height,
        );
        assert_eq!(
            output["probe"],
            json!([
                ["open", "InvalidStateError"],
                ["target", true],
                ["closed", "InvalidStateError"],
                ["source", false],
                true
            ])
        );
    }
}

#[test]
fn relative_selectors_and_canceled_mutations_read_live_visibility() {
    let output = run(
        r#"<!doctype html><body><main><section id="p" popover><i></i></section><aside></aside><footer></footer></main>
<script type="module">
const p=document.getElementById("p");
const trace=window.__probe=[];
const selectors=["main:has(> :popover-open)",":popover-open + aside",":popover-open ~ footer",":popover-open i","main > :is(:popover-open,article)","main > :nth-last-child(1 of :popover-open)"];
const read=()=>trace.push(selectors.map(s=>document.querySelectorAll(s).length));
read();
p.showPopover();
read();
p.addEventListener("beforetoggle",()=>p.hidePopover(),{once:true});
p.hidePopover();
read();
p.addEventListener("beforetoggle",()=>p.removeAttribute("popover"),{once:true});
try{p.showPopover()}catch(error){trace.push(error.name)}
p.popover="manual";
p.showPopover();
read();
</script>"#,
    );
    assert_eq!(
        output["probe"],
        json!([
            [0, 0, 0, 0, 0, 0],
            [1, 1, 1, 1, 1, 1],
            [0, 0, 0, 0, 0, 0],
            "NotSupportedError",
            [1, 1, 1, 1, 1, 1]
        ])
    );
}

#[test]
fn changing_mode_during_stack_cleanup_aborts_only_the_pending_open() {
    let output = run(r#"<!doctype html><body>
<main><div><i></i></div><div><aside id="first" popover></aside></div></main>
<section id="next" popover></section>
<script type="module">
const first = document.getElementById("first");
const next = document.getElementById("next");
const trace = window.__probe = [];
first.showPopover();
trace.push(document.querySelectorAll("main:has(> div > :popover-open)").length);
first.addEventListener("beforetoggle", () => { next.popover = "manual"; }, { once: true });
try { next.showPopover(); } catch (error) { trace.push([error.name, error.message]); }
trace.push(first.matches(":popover-open"), next.matches(":popover-open"));
next.showPopover();
trace.push(next.matches(":popover-open"));
</script>"#);
    assert_eq!(
        output["probe"],
        json!([
            1,
            [
                "InvalidStateError",
                "The popover attribute changed while the popover was being shown."
            ],
            false,
            false,
            true
        ])
    );
}
