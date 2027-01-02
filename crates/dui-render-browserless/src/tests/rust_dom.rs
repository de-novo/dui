//! Pages on the DOM in Rust. Only a developer build has it: `DUI_RUST_DOM=1`.
use super::*;
use serde_json::json;

const PAGE: &str = r#"<!doctype html><html><head><script type="module" src="/a.js"></script></head><body><div id="root"></div></body></html>"#;

/// Runs `script` as the module of a page.
fn page(script: &str, state: Value) -> Result<Value, String> {
    document(PAGE, script, state)
}
fn document(text: &str, script: &str, state: Value) -> Result<Value, String> {
    let cap = BrowserlessExecutionJob::default().memory_cap_bytes;
    capped(text, script, state, cap)
}
fn capped(text: &str, script: &str, state: Value, cap: u64) -> Result<Value, String> {
    measured(text, script, state, cap, None)
}
fn measured(
    text: &str,
    script: &str,
    state: Value,
    cap: u64,
    boxes: Option<Value>,
) -> Result<Value, String> {
    let root = tempfile::tempdir().expect("built page");
    let html = root.path().join("index.html");
    fs::write(&html, text).expect("document");
    fs::write(root.path().join("a.js"), script).expect("script");
    fs::write(root.path().join("b.js"), "export default import.meta.url;").expect("script");
    let job = BrowserlessExecutionJob {
        artifact_root: root.path().to_owned(),
        html,
        width: 390,
        height: 844,
        base_url: "https://app.test/one".into(),
        state,
        memory_cap_bytes: cap,
        measurement_feedback: boxes.map(|boxes| {
            let path = root.path().join("measurements.json");
            fs::write(&path, json!({"round":1,"boxes":boxes}).to_string()).expect("feedback");
            path
        }),
        ..BrowserlessExecutionJob::default()
    };
    let ran = BrowserlessRenderer::new().execute_browserless(&job);
    ran.map(|ran| ran.output).map_err(|error| error.to_string())
}
fn fails(script: &str, name: &str) {
    let error = page(script, json!({})).expect_err(script);
    let found = error.contains(&format!("the Rust DOM has no {name}\n"));
    assert!(found, "{script}: {error}");
}

#[test]
fn file_reader_prefers_the_label_then_the_mime_charset_then_utf8() {
    let script = r#"
        const root = document.getElementById("root");
        const read = (type, label) => new Promise(resolve => {
            const reader = new FileReader();
            reader.onload = () => resolve(reader.result);
            reader.readAsText(new Blob([new Uint8Array([195, 169])], {type}), label);
        });
        const latin = 'text/plain; charset="windows-1252"';
        Promise.all([
            read(latin, "utf-8"),
            read(latin, "not-an-encoding"),
            read(latin, undefined),
            read("text/plain;charset=bad", "bad"),
            read("text/plain", undefined)
        ]).then(texts => { root.textContent = texts.join("|"); });
    "#;
    let result = page(script, json!({})).expect("read a file");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "é|Ã©|Ã©|é|é"
    );
}

#[test]
fn a_click_has_its_place_on_the_scrolled_page() {
    let text = PAGE.replace(
        r#"<div id="root"></div>"#,
        r#"<div id="root" style="height:3000px"></div>"#,
    );
    let script = r#"
        const root = document.getElementById("root");
        const seen = [];
        root.addEventListener("click", (event) => seen.push(event.pageX, event.pageY));
        const click = () => root.dispatchEvent(new MouseEvent("click", { clientX: 5, clientY: 20 }));
        click();
        scrollTo(0, 100);
        click();
        root.textContent = [...seen, scrollY].join();
    "#;
    let result = document(&text, script, json!({})).expect("a result");
    let root = &result["tree"]["children"][1]["children"][0];
    assert_eq!(root["children"][0]["value"], "5,20,5,120,100");
}

#[test]
fn a_built_page_runs() {
    let script = r#"
        import address from "./b.js";
        const root = document.getElementById("root");
        const button = document.createElement("button");
        root.appendChild(button);
        root.addEventListener("click", (event) => { button.textContent += ` ${event.type}`; });
        button.textContent = [
            address, sessionStorage.getItem("who"), Date.now(), innerProbe(),
            matchMedia("(max-width: 390px)").matches,
        ].join();
        function innerProbe() {
            button.own = 1;
            return [String(root), "animate" in root, "none" in root, root.none, button.own,
                HTMLElement instanceof Function];
        }
        setTimeout(async () => {
            const { default: other } = await import("/b.js");
            root.setAttribute("data-later", `${other === address} ${Date.now()}`);
        }, 40);
    "#;
    let state =
        json!({"virtualClock": true, "environment": {"sessionStorage": {"who": "세계 🌍"}}});
    let result = page(script, state).expect("a result");
    let html = result["html"].as_str().expect("markup");
    let start = 1_735_689_600_000_i64;
    let end = start + 40;
    let shown = format!(
        r#"<div id="root" data-later="true {end}"><button>https://app.test/b.js,세계 🌍,{start},[object HTMLDivElement],true,false,,1,true,true</button></div>"#
    );
    assert!(html.contains(&shown), "{html}");
    assert_eq!(result["metrics"]["elementCount"], 5);
    let made = &result["tree"]["children"][1]["children"][0]["children"][0];
    assert_eq!(made["provenance"]["label"], "generated-module", "{made}");
}

/// The toolbar of an Astro development server makes its icons with it.
#[test]
fn a_script_in_a_contextual_fragment_waits_until_it_is_inserted() {
    let result = page(
        r#"
        const root = document.getElementById("root"), seen = [];
        window.ran = () => { seen.push("ran"); root.title = seen.join(); };
        const markup = "<svg><path d='M0 0'/></svg><script>ran()<\/script>";
        const fragment = document.createRange().createContextualFragment(markup);
        seen.push(fragment.childNodes.length);
        setTimeout(() => { seen.push("inserted"); root.append(fragment); }, 40);
        "#,
        json!({}),
    )
    .expect("a page with an icon");
    let html = result["html"].as_str().expect("html");
    let shown = r#"<div id="root" title="2,inserted,ran"><svg><path d="M0 0"></path></svg><script>ran()</script></div>"#;
    assert!(html.contains(shown), "{html}");
}

#[test]
fn dropdown_positioning_can_probe_the_top_layer() {
    let result = page(
        r#"
        const menu = document.getElementById("root");
        const dialog = document.createElement("dialog");
        document.body.append(dialog);
        const top = element => element.matches(":popover-open") || element.matches(":modal");
        const closed = top(dialog);
        dialog.open = true;
        menu.textContent = [top(menu), closed, top(dialog)].join(",");
        "#,
        json!({}),
    )
    .expect("a menu and a dialog");
    assert!(
        result["html"]
            .as_str()
            .expect("html")
            .contains("false,false,false")
    );
}

#[test]
fn an_api_that_is_not_built_fails_with_its_name() {
    fails("document.createExpression();", "Document.createExpression");
    fails(
        "document.body.style.marginLeft='auto'; getComputedStyle(document.body).marginLeft;",
        "computed margin-left (it depends on the layout)",
    );
    fails(
        "document.body.innerText; document.body.scrollLeft; document.createExpression();",
        "Document.createExpression",
    );
    fails("document.dir = 'rtl';", "Document.dir to write");
    // The page goes on, but its result would be wrong.
    fails(
        "try { document.createExpression(); } catch {}",
        "Document.createExpression",
    );
}

#[test]
fn a_page_finds_the_names_that_are_not_built() {
    let script = r#"
        const names = [Object.keys(Document.prototype), Reflect.ownKeys(Document.prototype)];
        const own = Object.getOwnPropertyDescriptor(Document.prototype, "createExpression");
        document.body.textContent = [
            ...names.map((all) => all.includes("createExpression")),
            typeof own.value, "createExpression" in document, typeof document.createExpression,
        ].join();
    "#;
    let result = page(script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(
        html.contains("<body>true,true,function,true,function</body>"),
        "{html}"
    );
}

#[test]
fn a_page_reads_the_cookies_of_its_state() {
    let state = json!({"environment": {"cookies": {"theme": "dark"}}});
    let script = r#"
        document.cookie = "seen=1; max-age=60";
        document.cookie = "old=1; expires=Thu, 01 Jan 1970 00:00:00 GMT";
        document.body.dataset.told = document.cookie;
    "#;
    let result = page(script, state).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(html.contains("theme=dark; seen=1\""), "{html}");
    let error = page(r#"document.cookie = "a=1; domain=test";"#, json!({}));
    let error = error.expect_err("a cookie for a parent domain");
    assert!(
        error.contains("the Rust DOM has no Document.cookie for a parent domain"),
        "{error}"
    );
}

#[test]
fn a_page_asks_what_css_the_browser_has() {
    let script = r#"
        document.body.dataset.told = [
            CSS.supports("display", "grid"), CSS.supports("(display: block) and (display: grid)"),
            CSS.supports("not (display: grid"),
            CSS.supports("-webkit-backdrop-filter", "none"), CSS.escape("a.b"),
            CSS.supports("selector(:active-view-transition-type(a)"),
        ].join();
    "#;
    let result = page(script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(
        html.contains(r#"told="true,true,false,false,a\.b,true""#),
        "{html}"
    );
    fails(
        "CSS.supports('color', 'lab(50% 0 0)');",
        "CSS.supports for 'color: lab(50% 0 0)'",
    );
}

#[test]
fn a_menu_keeps_its_empty_variable_and_one_selection_rule() {
    let result = page(
        r#"
        const menu = document.getElementById('root');
        const s = menu.style;
        s.setProperty('--origin', ' ');
        s.zIndex = '5';
        const empty = getComputedStyle(menu).getPropertyValue('--origin');
        s.setProperty('--origin', '3');
        s.userSelect = s.webkitUserSelect = 'none';
        s.transform = 'translate(0, -200%)';
        s.fill = 'url(#paint)';
        menu.textContent = [empty, s.cssText].join('|');
        "#,
        json!({}),
    )
    .expect("opened menu");
    let html = result["html"].as_str().expect("html");
    assert!(html.contains(r##"|--origin: 3; z-index: 5; user-select: none; transform: translate(0px, -200%); fill: url("#paint");"##), "{html}");
}

#[test]
fn progress_and_chart_writes_report_only_changed_properties() {
    let result = page(r#"
const bar = document.getElementById("root");
const group = document.createElementNS("http://www.w3.org/2000/svg", "g");
const mutations = new MutationObserver(() => {});
const counts = [];
for (const target of [bar, group]) mutations.observe(target, {attributes:true});
const count = () => counts.push(mutations.takeRecords().length);
for (const key of ["transition", "outline"]) {
  const value = key === "transition" ? "all 500ms ease" : "none";
  bar.style[key] = value; count();
  bar.style[key] = value; count();
  bar.style[key] = key === "transition" ? "none" : "solid"; count();
}
bar.style.cssText = bar.style.cssText; count();
for (const [name, id] of [["clip-path","a"],["-webkit-clip-path","a"],["-webkit-clip-path","b"],["-webkit-clip-path","b"],["clip-path","b"]]) {
  group.style.setProperty(name, "url(#" + id + ")"); count();
}
bar.textContent = counts.join(",");
"#, json!({})).expect("chart");
    let html = result["html"].as_str().expect("document");
    assert!(html.contains("1,0,1,1,0,1,1,1,0,1,0,0"), "{html}");
}

#[test]
fn a_closing_menu_releases_focus_after_the_microtask() {
    let result = page(
        r#"
        const root = document.getElementById('root');
        root.innerHTML = '<style>.gone,[data-state=closed]{display:none}</style><div><input></div>';
        const field = root.querySelector('input'), menu = field.parentElement;
        const results = [];
        const cases = [
          () => field.style.display = 'none',
          () => menu.className = 'gone',
          () => menu.hidden = true,
          () => menu.setAttribute('data-state', 'closed'),
          () => menu.style.visibility = 'hidden',
          () => field.disabled = true,
          () => { menu.hidden = true; menu.hidden = false; },
          () => menu.style.opacity = '0'
        ];
        function next() {
          const change = cases.shift();
          if (!change) { root.textContent = results.join('|'); return; }
          menu.className = ''; menu.hidden = false; menu.style.cssText = '';
          menu.removeAttribute('data-state');
          field.style.cssText = ''; field.disabled = false;
          field.focus();
          const record = () => document.activeElement.localName;
          const log = [];
          const hear = e => log.push(e.relatedTarget === null ? e.type : 'unexpected target');
          field.addEventListener('blur', hear);
          field.addEventListener('focusout', hear);
          change();
          log.push(record());
          Promise.resolve().then(() => log.push(record()));
          setTimeout(() => {
            log.push(record());
            results.push(log.join(','));
            field.removeEventListener('blur', hear);
            field.removeEventListener('focusout', hear);
            field.blur();
            next();
          }, 50);
        }
        next();
        "#,
        json!({}),
    )
    .expect("menu");
    let html = result["html"].as_str().expect("html");
    let lost = "input,input,blur,focusout,body";
    let kept = "input,input,input";
    assert!(
        html.contains(&[lost, lost, lost, lost, lost, lost, kept, kept].join("|")),
        "{html}"
    );
}

#[test]
fn a_page_reads_computed_styles_of_its_sheets() {
    let script = r#"
        const style = document.head.appendChild(document.createElement("style"));
        style.textContent = "@media (width > 1px) { body { --gap: 2em; margin: var(--gap); color: red } }";
        const { marginTop, color, display } = getComputedStyle(document.body);
        document.body.dataset.told = [marginTop, color, display].join();
    "#;
    let result = page(script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(
        html.contains(r#"told="32px,rgb(255, 0, 0),block""#),
        "{html}"
    );
}

#[test]
fn the_result_has_the_rules_that_a_script_wrote() {
    let script = r#"
        const style = document.head.appendChild(document.createElement("style"));
        for (const color of ["red", "blue"]) {
            style.sheet.insertRule(`.${color} { color: ${color}; }`, style.sheet.cssRules.length);
        }
        document.body.className = "blue";
        style.sheet.cssRules[1].style.top = "0";
        document.body.dataset.told = getComputedStyle(document.body).color;
    "#;
    let result = page(script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(html.contains(r#"told="rgb(0, 0, 255)""#), "{html}");
    let sheets = result["stylesheets"].to_string();
    let rules = r".red { color: red; }\n.blue { color: blue; top: 0px; }";
    assert!(sheets.contains(rules), "{sheets}");
}

#[test]
fn a_page_hears_of_its_own_error() {
    let script = r#"
        addEventListener("error", (event) => {
            document.body.dataset.told = [event.message, event.isTrusted, event.error.name].join();
        });
        setTimeout(() => null.x);
    "#;
    let result = page(script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    let told = "Uncaught TypeError: Cannot read properties of null (reading 'x'),true,TypeError";
    assert!(
        html.contains(&told.replace('\'', "&#39;")) || html.contains(told),
        "{html}"
    );
}

#[test]
fn a_repeated_html_or_body_tag_only_adds_attributes() {
    let text = r#"<!doctype html><meta charset="utf-8"><html lang="en"><head><script type="module" src="/a.js"></script></head><body class="page"><html lang="ko" dir="ltr"><body class="other" id="orders"><p id="told"></p></body></html>"#;
    let script = r#"
        const { documentElement, head, body } = document;
        told.textContent = [
            documentElement.lang, documentElement.dir, body.className, body.id,
            head.children.length, document.querySelectorAll("html, head, body").length,
        ].join("|");
    "#;
    let result = document(text, script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    assert!(html.contains(">en|ltr|page|orders|2|3</p>"), "{html}");
}

/// V8 does not know the memory of WebAssembly, where the document keeps its nodes.
#[test]
fn what_the_document_keeps_counts_toward_the_memory_cap() {
    let keeps = |mebibytes: usize, cap: u64| {
        let script = format!(
            "globalThis.kept = Array.from({{ length: {mebibytes} }}, () =>
                document.createTextNode('x'.repeat(1 << 20)));
            document.body.dataset.kept = kept.length;"
        );
        capped(PAGE, &script, json!({}), cap << 20).expect("a report")
    };
    let under = keeps(16, 96);
    assert_eq!(under["failure"], Value::Null);
    let over = keeps(80, 96);
    assert_eq!(over["failure"]["code"], "memory-cap-exceeded", "{over}");
    // The cap decides, and no lower limit of WebAssembly.
    let large = keeps(160, 384);
    assert_eq!(large["failure"], Value::Null);
    let html = large["html"].as_str().expect("markup");
    assert!(html.contains(r#"data-kept="160""#), "{html}");
}

/// The first script fills the memory up to the cap with nodes that nobody holds.
#[test]
fn a_page_ends_only_for_the_nodes_that_it_still_has() {
    let page = |script: &str| capped(PAGE, script, json!({}), 64 << 20).expect("a report");
    let ends = "for (let i = 0; i < 80; i++) {
            const own = document.createElement('p');
            own.append('x'.repeat(1 << 20));
            // The element and its listener name each other.
            own.addEventListener('click', () => own.remove());
        }";
    let redraws = page(ends);
    assert_eq!(redraws["failure"], Value::Null, "{redraws}");
    let holds = page(&ends.replace(
        "own.append(",
        "(globalThis.all ??= []).push(own); own.append(",
    ));
    assert_eq!(holds["failure"]["code"], "memory-cap-exceeded");
    // For a page that can see its garbage go, only what the document uses decides.
    for watch in ["new WeakRef({});", "new FinalizationRegistry(() => {});"] {
        let watches = page(&format!("{watch} {ends}"));
        assert_eq!(watches["failure"], Value::Null, "{watch}: {watches}");
    }

    // What the page has left finds everything as it was.
    let script = format!(
        "const tree = document.createElement('div');
        tree.innerHTML = '<ul><li>one</li></ul>';
        tree.querySelector('ul').own = 'own';
        tree.querySelector('ul').addEventListener('told', () => {{ document.body.dataset.told = 'yes'; }});
        const [text] = tree.querySelector('li').childNodes;
        let records;
        const options = {{ childList: true }};
        new MutationObserver((all) => {{ records = all; }}).observe(tree, options);
        const gone = document.createElement('b');
        gone.own = 'gone';
        tree.append(gone);
        gone.remove();
        {ends}
        globalThis.look = () => {{
            // The document dropped the options, and gets them again.
            new MutationObserver(() => {{}}).observe(document.body, options);
            const list = text.parentNode.parentNode;
            list.dispatchEvent(new Event('told'));
            document.body.dataset.found = [
                list.own, list.parentNode.outerHTML, records.length, list.parentNode === tree,
            ].join();
        }};
        setTimeout(look, 40);"
    ).replace("const gone", "let gone").replace("gone.remove();", "gone.remove(); gone = null;");
    let state = json!({"virtualClock": true});
    let kept = capped(PAGE, &script, state, 64 << 20).expect("a report");
    let html = kept["html"].as_str().unwrap_or_else(|| panic!("{kept}"));
    assert!(html.contains(r#"data-told="yes""#), "{html}");
    assert!(
        html.contains(r#"data-found="own,&lt;div&gt;&lt;ul&gt;&lt;li&gt;one&lt;/li&gt;&lt;/ul&gt;&lt;/div&gt;,2,true""#),
        "{html}"
    );
}

/// Far below the cap, the document frees what a page has dropped once that is more than 8 MiB.
/// So many objects are named in more than the usual room for texts.
#[test]
fn a_page_that_draws_again_and_again_does_not_grow() {
    let grown = |script: &str| {
        let report = capped(PAGE, script, json!({}), 384 << 20).expect("a report");
        assert_eq!(report["failure"], Value::Null, "{report}");
        let checkpoints = report["memory"]["checkpoints"].as_array().expect("memory");
        let external = |entry: &Value| entry["externalBytes"].as_u64().expect("a number");
        external(checkpoints.last().expect("a checkpoint")) >> 20
    };
    let draws = |then: &str| {
        grown(&format!(
            "for (let i = 0; i < 20_000; i++) {{ root.textContent = 'x'.repeat(2048) + i; {then} }}"
        ))
    };
    let dropped = draws("");
    let kept = draws("(globalThis.all ??= []).push(root.firstChild);");
    assert!(dropped < 24 && kept > 40, "{dropped} and {kept} MiB");
}

/// A page can draw which of its elements are collected. V8 collects at moments of its own, which the
/// load and the cap move, but an element only goes when the document lets go of it.
#[test]
fn a_page_sees_its_elements_go_at_the_same_moments_in_each_run() {
    // The worker itself keeps elements of the markup, and until the report those of later scripts.
    let page = "<!doctype html><body><div id=own></div><div id=root></div><script>
        const registry = new FinalizationRegistry((held) => root.append('gone ' + held + ' '));
        const seen = [];
        for (let i = 0; i < 24; i++) {
            const element = document.createElement('b');
            own.append(element);
            seen.push(new WeakRef(element));
            registry.register(element, i);
        }
        let round = 0;
        const draw = () => {
            const list = document.createElement('ul');
            for (let i = 0; i < 1000; i++) {
                const item = document.createElement('li');
                item.append('text ' + i);
                item.addEventListener('click', () => list);
                list.append(item);
            }
            Array.from({ length: 60_000 }, (_, i) => ({ i }));
            root.replaceChildren(list);
            own.firstChild?.remove();
            // To ask keeps it for the task, so each is asked once.
            if (round >= 4) own.title += seen[round - 4].deref() ? 'o' : 'x';
            if (++round < 28) setTimeout(draw, round % 3 ? 0 : 5);
            else root.replaceChildren();
        };
        setTimeout(draw, 0);
    </script></body>";
    let root = tempfile::tempdir().expect("built page");
    let html = root.path().join("index.html");
    fs::write(&html, page).expect("document");
    let run = |cap: u64| {
        let job = BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html: html.clone(),
            document_scripts: true,
            state: json!({}),
            memory_cap_bytes: cap << 20,
            ..BrowserlessExecutionJob::default()
        };
        let ran = BrowserlessRenderer::new().execute_browserless(&job);
        let mut report = ran.expect("a report").output;
        assert_eq!(report["failure"], Value::Null, "{report}");
        for own in ["metrics", "memory"] {
            report.as_object_mut().expect("a report").remove(own);
        }
        report
    };
    let reports = std::thread::scope(|scope| {
        let run = &run;
        let runs = [256, 384, 256, 384, 256, 384].map(|cap| scope.spawn(move || run(cap)));
        runs.map(|run| run.join().expect("a run"))
    });
    let html = reports[0]["html"].as_str().expect("HTML");
    let (_, title) = html.split_once(r#"title=""#).expect("a title");
    let (title, _) = title.split_once('"').expect("a title");
    assert!(title.contains('x') && title.contains('o'), "{title}");
    assert!(html.contains("gone 0 "), "{html}");
    for report in &reports {
        assert!(*report == reports[0], "{title}: {}", report["html"]);
    }
}

/// Each part of the worker is the only one that keeps an element while the document frees others.
#[test]
fn what_only_the_worker_keeps_is_there_after_a_collection() {
    let script = r#"
        const seen = (name, element) => {
            if (element.own === name) document.body.setAttribute("data-" + name, element.outerHTML);
        };
        const make = (name, tag = "i") => {
            const element = document.createElement(tag);
            element.own = name;
            element.append(document.createElement("b"));
            return element;
        };
        // A task with its arguments.
        setTimeout(seen, 60, "task", make("task"));
        // A listener that waits for its signal.
        const abort = new AbortController();
        {
            const element = make("signal");
            abort.signal.addEventListener("abort", () => seen("signal", element));
        }
        // The focus.
        {
            const element = make("focus", "button");
            root.append(element);
            element.focus();
        }
        // A sheet that is still on its way when its link goes.
        {
            const link = make("sheet", "link");
            link.rel = "stylesheet";
            link.href = "/missing.css";
            link.onerror = (event) => seen("sheet", event.target);
            document.head.append(link);
            queueMicrotask(() => link.remove());
        }
        // A style that was asked, of an element that left.
        const style = getComputedStyle(root.appendChild(make("style")));
        root.lastChild.remove();
        for (let i = 0; i < 40; i++) document.createElement("p").append("x".repeat(1 << 20));
        setTimeout(() => {
            abort.abort();
            seen("focus", document.activeElement);
            document.body.setAttribute("data-style", typeof style.color);
        }, 80);
    "#;
    let state = json!({"virtualClock": true});
    let report = capped(PAGE, script, state, 384 << 20).expect("a report");
    assert_eq!(report["failure"], Value::Null, "{report}");
    let html = report["html"].as_str().expect("markup");
    for name in ["task", "signal", "focus", "sheet", "style"] {
        assert!(html.contains(&format!("data-{name}=")), "no {name}: {html}");
    }
}

#[test]
fn form_data_pairs_belong_to_the_page_realm() {
    page(
        "const data = new FormData(); data.append('key', 'value'); if (!(data.entries().next().value instanceof Array)) throw Error('foreign array');",
        json!({}),
    )
    .expect("the pair uses the page's Array prototype");
}

#[test]
fn a_page_defines_its_own_elements() {
    let text = PAGE.replace(
        r#"<div id="root"></div>"#,
        r#"<x-time datetime="1"></x-time><p>Text</p>"#,
    );
    let script = r#"
        const parsed = document.querySelector("x-time");
        const log = [];
        class Time extends HTMLElement {
            static get observedAttributes() { return ["datetime"]; }
            #count = 0;
            constructor() { super(); log.push(`made ${this === parsed}`); }
            connectedCallback() { this.textContent = `${this.tagName} ${++this.#count}`; }
            disconnectedCallback() { log.push("gone"); }
            attributeChangedCallback(...values) { log.push(values.join("|")); }
        }
        const defined = customElements.whenDefined("x-time");
        customElements.get("x-time") || customElements.define("x-time", Time);
        const made = document.createElement("x-time");
        const direct = new Time();
        parsed.setAttribute("datetime", "2");
        parsed.after(made, direct);
        made.remove();
        log.push(await defined === Time);
        document.querySelector("p").textContent = [
            parsed instanceof Time, made.constructor === Time, direct.localName,
            customElements.get("x-time") === Time, String(parsed), ...log,
        ].join();
    "#;
    let result = document(&text, script, json!({})).expect("a result");
    let html = result["html"].as_str().expect("markup");
    let shown = r#"<x-time datetime="2">X-TIME 1</x-time><x-time>X-TIME 1</x-time><p>true,true,x-time,true,[object HTMLElement],made true,datetime||1|,made false,made false,datetime|1|2|,gone,true</p>"#;
    assert!(html.contains(shown), "{html}");
}

#[test]
fn an_element_of_the_page_shows_its_shadow_tree() {
    let text = PAGE.replace(
        r#"<div id="root"></div>"#,
        r#"<x-time datetime="1">Before</x-time><p>Text</p>"#,
    );
    let script = r#"
        customElements.define("x-time", class extends HTMLElement {
            #root = this.shadowRoot ? this.shadowRoot : this.attachShadow({ mode: "open" });
            connectedCallback() {
                const part = document.createElement("span");
                part.setAttribute("part", "root");
                part.textContent = "just now";
                this.#root.replaceChildren(part);
            }
        });
        const time = document.querySelector("x-time");
        const heard = [];
        time.addEventListener("click", (event) => heard.push(event.target === time));
        time.shadowRoot.firstChild.click();
        document.querySelector("p").textContent = [
            time.shadowRoot.innerHTML, time.shadowRoot instanceof ShadowRoot,
            getComputedStyle(time.shadowRoot.firstChild).display, ...heard,
        ].join();
    "#;
    let result = document(&text, script, json!({})).expect("a result");
    let body = &result["tree"]["children"][1]["children"];
    let boundary = &body[0]["shadowBoundary"];
    assert_eq!(boundary["projection"], "represented", "{boundary}");
    assert_eq!(boundary["children"][0]["children"][0]["value"], "just now");
    assert_eq!(
        body[1]["children"][0]["value"],
        r#"<span part="root">just now</span>,true,inline,true"#
    );
}

#[test]
fn vuetify_theme_sheet_updates_a_mounted_button() {
    let result = page(r#"
const app = document.getElementById("root");
app.className = "v-application";
app.innerHTML = '<button class="v-btn">Save</button>';
const button = app.firstChild;
const print = new CSSStyleSheet({media:"print", disabled:true});
if (!print.disabled || print.media.mediaText !== "print") throw Error("lost options");
const theme = new CSSStyleSheet();
theme.replaceSync(".v-application { --v-theme-primary: blue } .v-btn { color: var(--v-theme-primary) }");
const sheets = document.adoptedStyleSheets;
sheets.push(theme);
const style = getComputedStyle(button);
const before = style.color;
const next = new CSSStyleSheet();
next.replaceSync(".v-btn { color: red }");
sheets[0] = next;
const changed = style.color;
const host = document.createElement("div");
app.appendChild(host);
const shadow = host.attachShadow({mode:"open"});
shadow.innerHTML = '<button class="v-btn">Other</button>';
shadow.adoptedStyleSheets = [next];
sheets.length = 0;
if (getComputedStyle(shadow.firstChild).color !== changed) throw Error("lost shadow sheet");
document.adoptedStyleSheets = [theme];
if (sheets !== document.adoptedStyleSheets || sheets[0] !== theme) throw Error("lost live list");
theme.replace(".v-btn { color: green }").then(sheet => {
  button.textContent = [before, changed, style.color, sheet === theme].join("/");
});
"#, json!({})).expect("theme");
    let adopted = &result["stylesheets"][0];
    assert_eq!(adopted["kind"], "adopted");
    assert_eq!(adopted["status"], "readable");
    assert!(
        adopted["cssText"]
            .as_str()
            .expect("rules")
            .contains("color: green"),
        "{adopted}"
    );
    let html = result["html"].as_str().expect("document");
    assert!(
        html.contains("rgb(0, 0, 255)/rgb(255, 0, 0)/rgb(0, 128, 0)/true"),
        "{html}"
    );
}

#[test]
fn a_field_that_no_script_changed_keeps_the_value_of_its_markup() {
    let script = r#"
        const field = (value) => {
            const input = document.createElement("input");
            input.setAttribute("value", "a");
            input.value = value;
            document.getElementById("root").append(input);
        };
        field("a");
        field("b");
    "#;
    let result = page(script, json!({})).expect("fields");
    let text = result["tree"].to_string();
    let found = text.split("\"source\":\"").skip(1);
    let sources: Vec<_> = found.map(|rest| rest.split('"').next()).collect();
    assert_eq!(sources, [Some("markup"), Some("property")], "{text}");
}

/// What the document does later comes among the timers of the page, at one place in each run.
#[test]
fn tasks_of_the_document_keep_their_order_with_the_timers_of_the_page() {
    let script = r#"
        root.innerHTML = "<details><summary>one</summary>two</details><input value=three>";
        const [details, input] = root.children;
        const heard = [];
        const hear = (target, ...types) => {
            for (const type of types) target.addEventListener(type, () => heard.push(type));
        };
        hear(details, "toggle");
        hear(input, "select");
        hear(window, "popstate", "hashchange");
        const after = (at, change) => setTimeout(() => {
            change();
            setTimeout(() => heard.push("0"), 0);
            setTimeout(() => heard.push("200"), 200);
        }, at);
        after(50, () => { details.open = true; });
        after(500, () => input.select());
        after(1000, () => { location.hash = "x"; });
        after(1500, () => history.back());
        setTimeout(() => { document.body.dataset.heard = heard.join(" "); }, 2000);"#;
    let expected = [
        "toggle 0 200",
        "select 0 200",
        "popstate hashchange 0 200",
        "popstate hashchange 0 200",
    ];
    for _ in 0..3 {
        let result = page(script, json!({})).expect("a report");
        let html = result["html"].as_str().expect("HTML");
        let heard = format!(r#"data-heard="{}""#, expected.join(" "));
        assert!(html.contains(&heard), "{html}");
    }
}

#[test]
fn a_popover_says_that_it_opened_before_a_later_timer_runs() {
    let script = r#"
        const root = document.getElementById("root");
        root.innerHTML = "<p></p><div popover>Text</div>";
        const [line, popover] = root.children;
        const heard = [];
        popover.addEventListener("toggle", (event) => heard.push(event.newState));
        const turn = (time) => new Promise((go) => setTimeout(go, time));
        popover.showPopover();
        await turn(0);
        heard.push("timer");
        popover.hidePopover();
        await turn(20);
        heard.push("timer");
        popover.showPopover();
        await turn(200);
        line.textContent = heard.join();
    "#;
    let result = page(script, json!({})).expect("a popover");
    let html = result["html"].as_str().expect("markup");
    assert!(
        html.contains("<p>open,timer,closed,timer,open</p>"),
        "{html}"
    );
}

/// The memo of memos `/explore` that shows a video.
const VIDEO: &str = r#"
    const root = document.getElementById("root");
    root.innerHTML = "<p>Watch this:</p><div></div><p>Later.</p>";
    const block = root.children[1];
    const part = document.createElement("div");
    part.innerHTML = `<iframe width="560" height="315" src="https://www.youtube.com/embed/1" title="Video" allowfullscreen></iframe>`;
    const frame = part.firstChild;
    const heard = [];
    frame.addEventListener("load", () => heard.push("load"));
    const turn = () => new Promise((go) => setTimeout(go, 20));
"#;

#[test]
fn a_memo_shows_the_box_of_its_video() {
    let script = format!(
        r#"{VIDEO}
        await turn();
        heard.push("in");
        block.append(frame);
        await turn();
        await turn();
        // Chrome 159 loads a frame again when it moves.
        heard.push("moved");
        root.append(frame);
        await turn();
        block.textContent = heard.join();"#
    );
    let result = page(&script, json!({})).expect("a memo");
    let html = result["html"].as_str().expect("markup");
    let shown = r#"<div>in,load,moved,load</div><p>Later.</p><iframe width="560" height="315" src="https://www.youtube.com/embed/1" title="Video" allowfullscreen=""></iframe></div>"#;
    assert!(html.contains(shown), "{html}");
    let root = &result["tree"]["children"][1]["children"][0];
    let frame = &root["children"][3];
    assert_eq!(frame["tag"], "iframe", "{root}");
    assert_eq!(frame["attributes"]["width"], "560", "{frame}");
    assert_eq!(frame["attributes"]["height"], "315", "{frame}");
    assert!(frame["children"].as_array().is_none_or(Vec::is_empty));
}

#[test]
fn a_page_that_reads_the_window_of_a_frame_ends_with_its_name() {
    let script = format!("{VIDEO} block.append(frame); frame.contentWindow;");
    fails(&script, "HTMLIFrameElement.contentWindow");
}

#[test]
fn a_page_that_reads_the_document_of_a_frame_ends_with_its_name() {
    let script = format!("{VIDEO} block.append(frame); frame.contentDocument;");
    fails(&script, "HTMLIFrameElement.contentDocument");
}

#[test]
fn menu_width_keeps_the_css_text_until_measured() {
    let script = "const menu = document.getElementById('root'); menu.style.width='50%'; menu.dataset.size=getComputedStyle(menu).width;";
    let result = page(script, json!({})).expect("unmeasured menu");
    assert!(
        result["html"]
            .as_str()
            .expect("html")
            .contains("data-size=\"50%\"")
    );
    assert_eq!(
        result["measurementReads"]["reads"][0]["api"],
        "getComputedStyle.width"
    );
    assert_eq!(result["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    let boxes = json!({"/html[1]/body[1]/div[1]":{"x":0,"y":0,"width":120,"height":24,"resize":{"contentWidth":110.5}}});
    let result = measured(
        PAGE,
        script,
        json!({}),
        BrowserlessExecutionJob::default().memory_cap_bytes,
        Some(boxes),
    )
    .expect("measured menu");
    assert!(
        result["html"]
            .as_str()
            .expect("html")
            .contains("data-size=\"110.5px\"")
    );
    assert_eq!(result["measurementReads"]["count"], 1);
}

#[test]
fn the_chart_bar_writes_its_percentage_into_the_style_attribute() {
    let result = page(
        r#"document.getElementById("root").style.width = "13.710166968056894%";"#,
        json!({}),
    )
    .expect("chart");
    let bar = &result["tree"]["children"][1]["children"][0];
    assert_eq!(bar["attributes"]["style"], "width: 13.7102%;");
}

#[test]
fn a_chart_can_reset_the_canvas_to_zero() {
    let result = page(
        r#"const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 0;
        document.getElementById("root").append(canvas);"#,
        json!({}),
    )
    .expect("a chart");
    let size = &result["canvases"][0]["intrinsicSize"];
    assert_eq!(size["width"], 0);
    assert_eq!(size["height"], 0);
}

#[test]
fn the_color_picker_preserves_the_attribute_until_a_style_write() {
    let result = page(
        r##"const root = document.getElementById("root");
        root.setAttribute("style", "background-color:#d9eaea");
        root.textContent = root.style.cssText + "|" + root.getAttribute("style");
        root.style.backgroundColor = "#26ab3c";"##,
        json!({}),
    )
    .expect("color picker");
    let root = &result["tree"]["children"][1]["children"][0];
    assert_eq!(
        root["children"][0]["value"],
        "background-color: rgb(217, 234, 234);|background-color:#d9eaea"
    );
    assert_eq!(
        root["attributes"]["style"],
        "background-color: rgb(38, 171, 60);"
    );
}

#[test]
fn the_calendar_keeps_both_terms_of_the_aspect_ratio() {
    let result = page(r#"
        const root = document.getElementById("root");
        root.style.aspectRatio = "1.35";
        const first = root.getAttribute("style");
        root.style.aspectRatio = "auto 16/9";
        root.textContent = [first, root.style.aspectRatio, getComputedStyle(root).aspectRatio].join("|");
    "#, json!({})).expect("calendar");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "aspect-ratio: 1.35 / 1;|auto 16 / 9|auto 16 / 9"
    );
}

#[test]
fn task_list_offsets_are_local_to_the_item_after_registration() {
    let result = page(r#"
        const root = document.getElementById("root");
        document.body.style.setProperty("--offset", "12px");
        const read = () => getComputedStyle(root).getPropertyValue("--offset");
        const values = [read()];
        const definition = {name: "--offset", inherits: false, initialValue: "0px", syntax: "<length>"};
        CSS.registerProperty(definition);
        values.push(read());
        root.style.setProperty("--offset", "5.5px");
        values.push(read());
        root.style.setProperty("--offset", "20%");
        values.push(read());
        root.style.setProperty("--offset", "0");
        values.push(read());
        try { CSS.registerProperty(definition); } catch (e) { values.push(e.name); }
        root.textContent = values.join();
    "#, json!({})).expect("task list");
    let root = &result["tree"]["children"][1]["children"][0];
    assert_eq!(
        root["children"][0]["value"],
        "12px,0px,5.5px,0px,0px,InvalidModificationError"
    );
}

#[test]
fn a_missing_font_sheet_does_not_hide_the_rules_after_the_import() {
    let script = r#"
        const root = document.getElementById("root");
        const link = document.createElement("link");
        link.rel = "stylesheet";
        link.href = "/outer.css";
        const report = e => root.textContent = e.type + "/" + getComputedStyle(root).color;
        link.addEventListener("load", report);
        link.addEventListener("error", report);
        document.head.appendChild(link);
    "#;
    let state = json!({"virtualClock": true, "environment":{"resources":{
        "/outer.css":{"body":"@import \"https://static.test/a.css\"; #root{color:red}"}
    }}});
    let result = page(script, state).expect("denied import");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "error/rgb(255, 0, 0)"
    );
}

#[test]
fn a_script_reads_the_gap_before_and_after_its_sheet_loads() {
    let result = page(
        r##"
        const root = document.getElementById("root");
        const style = document.createElement("style");
        style.textContent = "#root{row-gap:3px}";
        document.head.append(style);
        const link = document.createElement("link");
        link.rel = "stylesheet";
        link.href = "/late.css";
        const read = () => getComputedStyle(root).rowGap;
        link.addEventListener("load", () => root.textContent += "/" + read());
        document.head.append(link);
        root.textContent = read();
    "##,
        json!({"virtualClock":true, "environment":{"resources":{"/late.css":{"body":"#root{row-gap:17px}"}}}}),
    )
    .expect("linked sheet");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "3px/17px"
    );
}

#[test]
fn an_autofill_animation_preserves_the_display_of_the_login_field() {
    let result = page(r#"
        const sheet = document.createElement("style");
        sheet.textContent = "@keyframes reset { from { display: block } } input { display:block; animation: reset 10ms }";
        document.head.append(sheet);
        const field = document.body.appendChild(document.createElement("input"));
        document.getElementById("root").textContent = getComputedStyle(field).display;
    "#, json!({})).expect("login field");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "block"
    );
}

#[test]
fn a_collapsing_card_reads_the_transition_times() {
    let result = page(
        r#"
        const card = document.getElementById("root");
        card.style.transition = "height .35s ease";
        const style = getComputedStyle(card);
        card.textContent = [style.transitionDuration, style.transitionDelay].join();
    "#,
        json!({}),
    )
    .expect("card");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "0.35s,0s"
    );
}

#[test]
fn a_tooltip_arrow_uses_the_visible_tooltip_box() {
    let result = page(
        r#"
        const tooltip = document.createElement("aside");
        tooltip.style.cssText = "position:absolute; display:none";
        const arrow = tooltip.appendChild(document.createElement("div"));
        arrow.style.position = "absolute";
        Object.assign(arrow.style, {top:"auto",right:"auto",bottom:"0px",left:"0px"});
        if (!arrow.style.cssText.includes("inset: auto auto 0px 0px;")) throw Error(arrow.style.cssText);
        document.body.append(tooltip);
        const hidden = arrow.offsetParent === null;
        tooltip.style.display = "block";
        document.getElementById("root").textContent = [hidden, arrow.offsetParent === tooltip,
            tooltip.offsetParent === document.body].join();
    "#,
        json!({}),
    )
    .expect("tooltip");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "true,true,true"
    );
}

#[test]
fn mail_and_the_error_page_serialize_flex_and_font_names() {
    let result = page(
        r#"
        const root = document.getElementById("root");
        const s = root.style;
        s.flexBasis = "auto";
        s.flexGrow = "0";
        s.flexShrink = "0";
        s.flexDirection = "row";
        s.flexWrap = "nowrap";
        const mail = root.getAttribute("style");
        s.cssText = 'font-family:system-ui,"Segoe UI",Roboto';
        root.textContent = mail + "/" + s.cssText;
    "#,
        json!({}),
    )
    .expect("inline style");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        r#"flex: 0 0 auto; flex-flow: row;/font-family: system-ui, "Segoe UI", Roboto;"#
    );
}

#[test]
fn computed_editor_transform_keeps_an_identity_matrix() {
    let result = page(
        r#"
        const root = document.getElementById("root");
        root.style.transform = "translate(0)";
        root.textContent = getComputedStyle(root).transform;
    "#,
        json!({}),
    )
    .expect("editor transform");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "matrix(1, 0, 0, 1, 0, 0)"
    );
}

#[test]
fn the_editor_measures_a_single_character() {
    let result = page(
        r#"
        const text=document.getElementById("root").appendChild(document.createTextNode("x"));
        const range=document.createRange();
        range.setEnd(text,1);
        range.setStart(text,0);
        range.getClientRects();
    "#,
        json!({}),
    )
    .expect("cursor");
    assert!(
        result["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .iter()
            .any(|r| r["api"] == "Range.getClientRects")
    );
}

#[test]
fn editor_rectangles_keep_signed_dimensions() {
    let result = page(
        r#"
        const empty = new DOMRect();
        if ([empty.x,empty.y,empty.width,empty.height,empty.left,new DOMRect(1).width].some(v=>v!==0)) throw Error("defaults");
        empty.x=5;
        if (empty.left!==5) throw Error("setter");
        const r = new DOMRect(10, 20, -8, -6);
        document.getElementById("root").textContent =
            [r.x,r.y,r.width,r.height,r.left,r.top,r.right,r.bottom].join();
    "#,
        json!({}),
    )
    .expect("editor rectangle");
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["children"][0]["value"],
        "10,20,-8,-6,2,14,10,20"
    );
}

#[test]
fn a_menu_reads_both_axes_of_the_locked_body() {
    let result = page(
        r#"
        const sheet = document.createElement("style");
        sheet.textContent = "body[data-scroll-locked]{overflow:unset!important}";
        document.head.append(sheet);
        const body = document.body;
        body.style.overflow = "hidden";
        const style = getComputedStyle(body);
        const values = [style.overflowY];
        body.setAttribute("data-scroll-locked", "");
        values.push(style.overflowY, style.overflowX);
        body.removeAttribute("data-scroll-locked");
        values.push(style.overflowY);
        document.getElementById("root").textContent = values.join();
    "#,
        json!({}),
    )
    .expect("menu");
    let root = &result["tree"]["children"][1]["children"][0];
    assert_eq!(
        root["children"][0]["value"],
        "hidden,visible,visible,hidden"
    );
}

#[test]
fn navigation_registers_a_unitless_property() {
    let result = page(r#"
        const root = document.getElementById("root");
        const definition = {name: "--progress", inherits: false, initialValue: "0", syntax: "<number>"};
        CSS.registerProperty(definition);
        document.body.style.setProperty("--progress", "1");
        const read = () => getComputedStyle(root).getPropertyValue("--progress");
        const values = [read()];
        root.style.setProperty("--progress", ".5");
        values.push(read());
        root.style.setProperty("--progress", "1px");
        values.push(read());
        try { CSS.registerProperty({...definition, name:"--bad", initialValue:"0px"}); }
        catch (e) { values.push(e.name); }
        root.textContent = values.join();
    "#, json!({})).expect("navigation");
    let root = &result["tree"]["children"][1]["children"][0];
    assert_eq!(root["children"][0]["value"], "0,0.5,0,SyntaxError");
}

/// Compare live memory at the same checkpoint after collection on both pages.
fn external(script: &str) -> u64 {
    let ran = page(&format!("new WeakRef({{}}); {script}"), json!({})).expect("a result");
    assert_eq!(ran["failure"], Value::Null, "{ran}");
    let root = tree_node_with_id(&ran["tree"], "root").expect("root");
    assert_eq!(root["children"][0]["value"], "ready", "{ran}");
    let samples = ran["memory"]["checkpoints"].as_array().expect("samples");
    let output = samples
        .iter()
        .find(|sample| sample["checkpoint"] == "output")
        .expect("output");
    assert_eq!(output["collected"], true, "{samples:?}");
    output["externalBytes"].as_u64().expect("external bytes")
}

#[test]
fn the_memory_of_a_worker_counts_from_its_start() {
    let alone = external("document.getElementById('root').textContent = 'ready';");
    let one = external(
        r#"
        if (typeof document === "undefined") {
            postMessage("ready");
        } else {
            self.one = new Worker("/a.js?worker", { type: "module" });
            self.one.onmessage = event => {
                document.getElementById("root").textContent = event.data;
            };
        }
        "#,
    );
    // The stack and the tables of an instance are there before its script runs.
    assert!(one > alone + 1024 * 1024, "{alone} {one}");
}

#[test]
fn a_worker_that_throws_at_its_start_tells_the_page() {
    let script = r#"
        const worker = new Worker("/a.js?worker");
        worker.addEventListener("error", (event) => {
            document.getElementById("root").textContent =
                [event.message, event.isTrusted, event.lineno].join();
        });
    "#;
    // The same file is the page's module and the worker's script, which has no document.
    let result = page(script, json!({})).expect("a result");
    let root = &result["tree"]["children"][1]["children"][0];
    let text = root["children"][0]["value"].as_str().expect("a message");
    assert!(text.starts_with("Uncaught ReferenceError"), "{text}");
}
