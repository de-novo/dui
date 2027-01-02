use super::{File, Server, Value, json, live::Page};

fn follow(take: &str, files: &[File<'_>], state: Value) -> Page {
    let server = Server::new(
        r#"<!doctype html><p>first</p><script type="module" src="/assets/main.js"></script>"#,
        files,
    );
    let main=["const show = (text) => { document.querySelector('p').textContent = text; }; const take = async (data) => { ",take," }; new EventSource('/events').onmessage = ({ data }) => { take(data).catch((error) => show(error.name)); };"].concat();
    server.set("/assets/main.js", "text/javascript", &main);
    let page = Page::start(server, state, None);
    page.opened();
    page
}

fn show(page: &Page, data: &str, expected: &str) -> Value {
    let report = page.change(data);
    assert!(
        report["html"]
            .as_str()
            .expect("html")
            .contains(&format!("<p>{expected}</p>")),
        "{}",
        report["html"]
    );
    report
}

#[test]
fn same_page_headers_and_answers() {
    let page = follow(
        r##"
    const digest = await crypto.subtle.digest('SHA-256', new Uint8Array(4));
    const near = await fetch('/assets/update.json?v=' + digest.byteLength);
    const own = await fetch('/?part=1', { headers: { 'x-part': '1', cookie: 'session=1' } });
    show((await near.json()).word + ' ' + await own.text());"##,
        &[
            (
                "/assets/update.json?v=32",
                "application/json",
                r#"{"word":"new"}"#,
            ),
            ("/?part=1", "text/plain", "content"),
        ],
        json!({}),
    );
    let before = page.server.asked().len();
    let result = show(&page, "go", "new content");
    assert_eq!(
        &page.server.asked()[before..],
        ["/assets/update.json?v=32", "/?part=1"]
    );
    let headers = page.server.last_headers();
    assert!(headers.iter().any(|h| h.eq_ignore_ascii_case("x-part: 1")));
    assert!(
        !headers
            .iter()
            .any(|h| h.to_ascii_lowercase().starts_with("cookie:"))
    );
    let evidence: Vec<_> = result["network"]["answered"]
        .as_array()
        .expect("answers")
        .iter()
        .filter(|v| v["source"] == "local-server" && v["type"] == "fetch")
        .map(|v| {
            v["url"]
                .as_str()
                .expect("url")
                .split('?')
                .next()
                .expect("page")
                .strip_prefix(&format!("http://{}", page.server.address))
                .expect("origin")
        })
        .collect();
    assert_eq!(evidence, ["/assets/update.json", "/"]);
}
#[test]
fn application_data_stays_pending() {
    let other = Server::new("other", &[("/assets/x.json", "text/plain", "other")]);
    let take = r##"
    fetch('/api/users');
    fetch('/assets/save', { method: 'POST', body: '1' });
    fetch('${elsewhere}');
    setTimeout(() => fetch('/assets/later.json'));
    const request = new XMLHttpRequest(); request.open('GET', '/assets/xhr.json'); request.send();
    show('sent');"##
        .replace(
            "${elsewhere}",
            &format!("http://{}/assets/x.json", other.address),
        );
    let page = follow(&take, &[], json!({}));
    let before = page.server.asked();
    let result = show(&page, "go", "sent");
    assert_eq!(page.server.asked(), before);
    assert!(other.asked().is_empty());
    for path in [
        "/api/users",
        "/assets/save",
        "/assets/x.json",
        "/assets/later.json",
        "/assets/xhr.json",
    ] {
        assert!(
            result["network"]["pending"]
                .as_array()
                .expect("pending")
                .iter()
                .any(|v| v["url"].as_str().expect("url").ends_with(path)),
            "{path}"
        );
    }
}
#[test]
fn declared_answer_precedes_the_server() {
    let page = follow(
        "show((await (await fetch('/assets/update.json')).json()).word);",
        &[(
            "/assets/update.json",
            "application/json",
            r#"{"word":"server"}"#,
        )],
        json!({"environment":{"resources":{"/assets/update.json":{"body":{"word":"declared"}}}}}),
    );
    let before = page.server.asked();
    show(&page, "go", "declared");
    assert_eq!(page.server.asked(), before);
}
#[test]
fn a_new_link_loads_the_latest_stylesheet() {
    let page = follow(
        r##"
    const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href: '/assets/page.css' });
    document.querySelector('link')?.remove();
    document.head.append(link);
    await new Promise((resolve) => { link.onload = resolve; });
    show(getComputedStyle(document.querySelector('p')).color);"##,
        &[("/assets/page.css", "text/css", "p { color: rgb(1, 1, 1) }")],
        json!({}),
    );
    show(&page, "one", "rgb(1, 1, 1)");
    page.server
        .set("/assets/page.css", "text/css", "p { color: rgb(2, 2, 2) }");
    let result = show(&page, "two", "rgb(2, 2, 2)");
    assert!(result["stylesheets"].to_string().contains("rgb(2, 2, 2)"));
}
#[test]
fn opening_a_stream_does_not_authorize_requests() {
    let page = Page::start(
        Server::new(
            r##"<!doctype html><p>page</p><script>
      new EventSource('/events').onopen = () => { fetch('/?opening'); };
    </script>"##,
            &[],
        ),
        json!({}),
        None,
    );
    page.opened();
    assert!(!page.server.asked().iter().any(|path| path == "/?opening"));
}
#[test]
fn a_missing_script_does_not_authorize_its_folder() {
    let page = follow(
        r##"
    await import('/data/missing.js').catch(() => {});
    fetch('/data/status');
    show('done');"##,
        &[],
        json!({}),
    );
    let before = page.server.asked().len();
    show(&page, "go", "done");
    assert_eq!(&page.server.asked()[before..], ["/data/missing.js"]);
}
#[test]
fn each_redirect_checks_the_path_and_declared_answers() {
    let server = Server::new(
        r##"<!doctype html><p>page</p><script>
      new EventSource('/events').onmessage = async () => {
        fetch('/?outside').catch(() => {});
        const response = await fetch('/?start');
        document.querySelector('p').textContent = await response.text();
      };
    </script>"##,
        &[
            ("/?end", "text/plain", "real"),
            ("/?start", "redirect", "/?middle"),
            ("/?middle", "redirect", "/?end"),
            ("/?outside", "redirect", "/api/status"),
        ],
    );
    let page = Page::start(
        server,
        json!({"environment":{"resources":{"/?end":{"body":"mock"}}}}),
        None,
    );
    page.opened();
    let result = show(&page, "save", "mock");
    let mut asked = page.server.asked();
    asked.retain(|p| p.starts_with("/?") || p.starts_with("/api/"));
    asked.sort();
    assert_eq!(asked, ["/?middle", "/?outside", "/?start"]);
    assert!(
        result["network"]["answered"]
            .as_array()
            .expect("answers")
            .iter()
            .any(
                |v| v["url"].as_str().expect("url").ends_with("/?end") && v["source"] == "declared"
            )
    );
}
#[test]
fn animation_budget_resets_on_each_save() {
    let page = follow(
        r##"
    const start = () => document.querySelector('p').animate([{ opacity: 0 }, { opacity: 1 }], 100);
    for (let count = 0; count < Number(data); count += 1) start();
    show(data);"##,
        &[],
        json!({}),
    );
    for n in ["300", "299", "298"] {
        show(&page, n, n);
    }
    show(&page, "600", "NotSupportedError");
}
#[test]
fn repeated_mounts_only_report_present_elements() {
    let page = follow(
        r##"
    for (let count = 0; count < 100; count += 1) {
      const root = Object.assign(document.createElement('main'), { textContent: data });
      document.querySelector('main')?.remove();
      document.body.append(root);
      await null;
    }
    show(data);"##,
        &[],
        json!({}),
    );
    for save in ["1", "2", "3"] {
        let result = show(&page, save, save);
        let tags: Vec<_> = result["mount"]["addedElements"]
            .as_array()
            .expect("mount")
            .iter()
            .filter(|v| v["presentAtSettle"] == true)
            .map(|v| v["tag"].as_str().expect("tag"))
            .collect();
        assert_eq!(tags, ["main", "#text"], "{save}");
    }
}
#[test]
fn update_redirects_stop_at_another_origin_or_the_sixth_hop() {
    let page = follow(
        r##"
    const read = (path) => fetch(path).then((r) => r.text() + r.redirected, (error) => error.message);
    const six = await fetch('/assets/1').then((r) => r.text(), (error) => error.message);
    const seven = await fetch('/assets/0').then((r) => r.text(), (error) => error.message);
    const away = await read('/assets/away');
    const user = await read('/assets/user');
    const tail = await fetch('/assets/tail');
    show([six, seven, away, user, await tail.text(), new URL(tail.url).hash, tail.redirected].join('|'));"##,
        &[
            ("/assets/0", "redirect", "/assets/1"),
            ("/assets/1", "redirect", "2"),
            ("/assets/2", "redirect", "3#part"),
            ("/assets/3", "redirect", "4"),
            ("/assets/4", "redirect", "/assets/5"),
            ("/assets/5", "redirect", "/assets/end"),
            ("/assets/end", "text/plain", "end"),
            ("/assets/away", "redirect", "http://127.0.0.2:9/assets/end"),
            ("/assets/tail", "redirect", "end#part"),
        ],
        json!({}),
    );
    let user = format!("http://a:b@{}/assets/end", page.server.address);
    page.server.set("/assets/user", "redirect", &user);
    let origin = format!("http://{}", page.server.address);
    let limit = format!("{origin}/assets/5 redirects too often");
    let invalid = "Invalid update redirect";
    let result = show(
        &page,
        "go",
        &format!("end|{limit}|{invalid}|{invalid}|end||true"),
    );
    let failed: Vec<_> = result["network"]["failed"]
        .as_array()
        .expect("failures")
        .iter()
        .map(|row| {
            assert_eq!(row["source"], "local-server");
            (row["url"].clone(), row["reason"].clone())
        })
        .collect();
    let row = |path: &str, reason: &str| {
        (
            json!(format!("{origin}{path}")),
            json!(format!("TypeError: {reason}")),
        )
    };
    assert_eq!(
        failed,
        [
            row("/assets/5", &limit),
            row("/assets/away", invalid),
            row("/assets/user", invalid)
        ]
    );
}
#[test]
fn update_answers_drop_the_headers_of_the_encoded_body() {
    let page = follow(
        r##"
    const answer = await fetch('/assets/x', { headers: { Cookie: 'a=1', 'X-Cookie': 'b' } });
    const missing = await fetch('/assets/none');
    const empty = await fetch('/assets/empty');
    show([answer.headers.get('content-encoding'), answer.headers.get('content-length'),
      answer.headers.get('x-kept'), answer.type, missing.status, await missing.text(),
      empty.status, empty.body, empty.headers.get('x-kept')].join('|'));"##,
        &[
            (
                "/assets/x",
                "text/plain\r\nContent-Encoding: identity\r\nX-Kept: yes",
                "body",
            ),
            ("/assets/empty", "no-content", ""),
        ],
        json!({}),
    );
    show(&page, "go", "||yes|basic|404|missing|204||yes");
}

/// What the worker counts toward its cap after each save, in MiB. The page draws all again.
fn measured_after_saves(start: &str, items: u32, saves: usize) -> (Vec<u64>, Value) {
    let server = Server::new(
        &format!(
            "<!doctype html><div id=root></div><p id=stays></p><script>
  {start}
  const draw = (data) => {{
    const list = document.createElement('ul');
    for (let i = 0; i < {items}; i++) {{
      const item = document.createElement('li');
      item.className = 'item a' + data;
      item.append('text ' + i, document.createElement('b'));
      item.addEventListener('click', () => data);
      list.append(item);
    }}
    root.replaceChildren(list);
  }};
  draw(0);
  new EventSource('/events').onmessage = ({{ data }}) => {{ draw(data); globalThis.drawn?.(); }};
</script>"
        ),
        &[],
    );
    let cap = (384 << 20).to_string();
    let page = Page::follow(server, &["--heap-cap-bytes".into(), cap.into()]);
    page.opened();
    let mut last = Value::Null;
    let measured = (1..=saves)
        .map(|save| {
            last = page.change(&save.to_string());
            let checkpoints = last["memory"]["checkpoints"].as_array().expect("memory");
            let entry = checkpoints.last().expect("a checkpoint");
            entry["measuredBytes"].as_u64().expect("a number") >> 20
        })
        .collect();
    (measured, last)
}

/// Whoever keeps what each save replaces fills the memory of a page that stays open. Garbage may
/// wait for its collection, so a stretch of saves counts with its lowest.
#[test]
fn a_page_that_draws_all_again_for_each_save_does_not_grow() {
    let (measured, _) = measured_after_saves("", 200, 250);
    for saves in [50..125, 175..250] {
        let lowest = measured[saves].iter().min().expect("saves");
        assert!(*lowest < measured[0] + 40, "{measured:?} MiB");
    }
}

/// A page that can see its garbage go stays open as long, and finds what it still has.
#[test]
fn a_page_with_a_weak_reference_stays_open_for_500_saves() {
    let start = "stays.own = 'own';
  const seen = new WeakRef(stays);
  globalThis.drawn = () => { document.body.dataset.seen = seen.deref()?.own; };";
    let (measured, last) = measured_after_saves(start, 100, 500);
    let lowest = measured[400..].iter().min().expect("saves");
    assert!(*lowest < measured[0] + 40, "{measured:?} MiB");
    let html = last["html"].as_str().expect("HTML");
    assert!(html.contains(r#"data-seen="own""#), "{html}");
}

#[test]
fn changing_a_real_sheet_keeps_its_rules_without_running_page_getters() {
    let page = follow(
        r##"
        if (data === "count") { show(String(window.reads)); return; }
        window.reads ??= 0;
        const previous = document.querySelector("link");
        previous?.remove();
        const link = document.createElement('link');
        link.rel = 'stylesheet';
        link.href = '/assets/page.css';
        const loaded = new Promise((resolve) => { link.onload = resolve; });
        document.head.append(link);
        await loaded;
        const color = getComputedStyle(document.querySelector('p')).color;
        const sheet = link.sheet;
        const observe = (target, key) => {
          Object.defineProperty(target, key, { configurable: true, get() {
            window.reads += 1;
            throw Error('reading a page getter for ' + key);
          }});
        };
        observe(sheet.media, "mediaText");
        for (const key of ['media', 'disabled', 'cssRules']) observe(sheet, key);
        for (const key of ['localName', 'getAttribute', 'ownerDocument', 'sheet']) observe(link, key);
        show(color);
        "##,
        &[("/assets/page.css", "text/css", "p { color: rgb(1, 1, 1) }")],
        json!({}),
    );
    for (step, value) in [("first", "rgb(1, 1, 1)"), ("second", "rgb(2, 2, 2)")] {
        if step == "second" {
            page.server
                .set("/assets/page.css", "text/css", "p { color: rgb(2, 2, 2) }");
        }
        let report = show(&page, step, value);
        let sheet = report["stylesheets"]
            .as_array()
            .expect("sheets")
            .iter()
            .find(|s| s["kind"] == "link")
            .expect("link");
        assert_eq!(sheet["status"], "readable", "{sheet}");
        assert!(
            sheet["cssText"].as_str().expect("css").contains(value),
            "{sheet}"
        );
        assert_eq!(sheet["disabled"], false);
        assert_eq!(sheet["media"], "");
        show(&page, "count", "0");
    }
}

#[test]
fn reading_an_adopted_sheet_keeps_its_media_and_disabled_state() {
    let page = follow(
        r##"
        if (data === "count") { show(String(window.reads)); return; }
        window.reads = 0;
        const sheet = new CSSStyleSheet({ media: "print", disabled: true });
        sheet.replaceSync("p { color: green }");
        document.adoptedStyleSheets = [sheet];
        function observe(object, key) {
          Object.defineProperty(object, key, { get() {
             window.reads += 1;
             throw Error('app read ' + key);
          }});
        }
        observe(sheet.media, 'mediaText');
        for (const key of ['media', 'disabled', 'cssRules']) observe(sheet, key);
        show("installed");
        "##,
        &[],
        json!({}),
    );
    let report = show(&page, "add", "installed");
    let adopted = &report["stylesheets"][0];
    assert_eq!(adopted["kind"], "adopted");
    assert_eq!(adopted["status"], "readable", "{adopted}");
    assert!(adopted["cssText"].as_str().expect("css").contains("green"));
    assert_eq!(adopted["disabled"], true);
    assert_eq!(adopted["media"], "print");
    show(&page, "count", "0");
}

#[test]
fn a_sheetless_link_does_not_borrow_rules_through_an_owner_node_getter() {
    let page = follow(
        r##"
        if (data === "count") { show(String(window.reads)); return; }
        window.reads = 0;
        const style = document.createElement("style");
        document.head.append(style);
        style.sheet.insertRule("p { color: green }");
        const link = document.createElement("link");
        link.rel = "stylesheet";
        document.head.append(link);
        Object.defineProperty(style.sheet, "ownerNode", { get() {
          window.reads += 1;
          return link;
        }});
        show("installed");
        "##,
        &[],
        json!({}),
    );
    let report = show(&page, "add", "installed");
    let sheets = report["stylesheets"].as_array().expect("sheets");
    assert_eq!(sheets.len(), 2, "{sheets:?}");
    let style = &sheets[0];
    assert_eq!(style["kind"], "style");
    assert_eq!(style["status"], "readable", "{style}");
    assert_eq!(style["cssText"], "p { color: green }", "{style}");
    let link = &sheets[1];
    assert_eq!(link["kind"], "link");
    assert_eq!(link["status"], "unreadable", "{link}");
    assert_eq!(link["source"], "unavailable-resource", "{link}");
    assert!(link.get("cssText").is_none(), "{link}");
    show(&page, "count", "0");
}

#[test]
fn an_adopted_sheet_keeps_its_rule_without_reading_a_css_text_getter() {
    let page = follow(
        r##"
        if (data === "count") { show(String(window.reads)); return; }
        window.reads = 0;
        const sheet = new CSSStyleSheet();
        sheet.replaceSync("p { color: green }");
        document.adoptedStyleSheets = [sheet];
        Object.defineProperty(sheet.cssRules[0], "cssText", { get() {
          window.reads += 1;
          return "p { color: red }";
        }});
        show("installed");
        "##,
        &[],
        json!({}),
    );
    let report = show(&page, "add", "installed");
    let adopted = &report["stylesheets"][0];
    assert_eq!(adopted["kind"], "adopted");
    assert_eq!(adopted["status"], "readable", "{adopted}");
    assert_eq!(adopted["cssText"], "p { color: green; }", "{adopted}");
    show(&page, "count", "0");
}
