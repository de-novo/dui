use super::*;
#[test]
fn written_answers_keep_status_headers_and_body() {
    let resources = json!({
    "/error":{"status":500,"statusText":"Internal Server Error","headers":{"Content-Type":"application/problem+json","X-Request":["a","b"]},"body":{"title":"Broken"}},
    "/created":{"status":201,"body":{"id":1}},
    "/gone":{"status":204},"/missing":{"status":404},"/plain":{"body":"text","contentType":"text/plain"},"https://api.example/items":{"body":[]}
    });
    let result = evaluate(
        r#"return Promise.all(["/error","/created","/gone","/missing","/plain","https://api.example/items"].map(async (address) => {
    const response = await fetch(address);
    const { status, ok, statusText, type, url } = response;
    return { status, ok, statusText, type, path: new URL(url).pathname,
      content: response.headers.get("content-type"), extra: response.headers.get("x-request"),
      empty: response.body === null, text: await response.text() };
  }));"#,
        json!({"resources":resources}),
        &[],
    );
    let rows = [
        (
            "/error",
            500,
            "Internal Server Error",
            "basic",
            Some("application/problem+json"),
            Some("a, b"),
            false,
            r#"{"title":"Broken"}"#,
        ),
        (
            "/created",
            201,
            "",
            "basic",
            Some("application/json"),
            None,
            false,
            r#"{"id":1}"#,
        ),
        ("/gone", 204, "", "basic", None, None, true, ""),
        ("/missing", 404, "", "basic", None, None, true, ""),
        (
            "/plain",
            200,
            "",
            "basic",
            Some("text/plain"),
            None,
            false,
            "text",
        ),
        (
            "/items",
            200,
            "",
            "cors",
            Some("application/json"),
            None,
            false,
            "[]",
        ),
    ];
    let expected=rows.map(|(path,status,status_text,kind,content,extra,empty,text)|json!({"path":path,"status":status,"ok":status<300,"statusText":status_text,"type":kind,"content":content,"extra":extra,"empty":empty,"text":text}));
    assert_eq!(result, json!(expected));
}

#[test]
fn head_and_opaque_responses() {
    let state = json!({"resources":{"/items":{"body":[1]},"https://api.example/items":{"status":500,"body":"x"}}});
    assert_eq!(
        evaluate(
            r#"const head = await fetch("/items", { method: "HEAD" });
    const opaque = await fetch("https://api.example/items", { mode: "no-cors" });
    return [head.status, head.headers.get("content-type"), await head.text(),
      opaque.type, opaque.status, await opaque.text()];"#,
            state,
            &[]
        ),
        json!([200, "application/json", "", "opaque", 0, ""])
    );
}
#[test]
fn network_failure_belongs_to_the_page() {
    let r = run(
        r#"fetch("/items").catch((error) => {
      document.body.textContent = [error instanceof TypeError, error.message].join();
    });"#,
        json!({"resources":{"/items":"failed"}}),
        &[],
    );
    assert!(
        r["html"]
            .as_str()
            .expect("page")
            .contains("<body>true,Failed to fetch</body>")
    );
    assert_eq!(count(&r, "failed"), 1);
}
#[test]
fn aborts_leave_only_the_unaffected_request() {
    let r = run(
        r#"
    const show = (text) => document.body.append(text + ";");
    const early = new AbortController();
    early.abort();
    fetch("/early", { signal: early.signal }).catch((error) => show("early " + error.name));
    const later = new AbortController();
    fetch("/later", { signal: later.signal }).catch((error) => show("later " + error.name));
    fetch(new Request("/request", { signal: later.signal })).catch((error) => show("request " + error.name));
    setTimeout(() => later.abort(), 100);
    const reason = new AbortController();
    fetch("/reason", { signal: reason.signal }).catch((error) => show("reason " + error));
    setTimeout(() => reason.abort("typed again"), 100);
    fetch("/kept");"#,
        json!({}),
        &[],
    );
    let html = r["html"].as_str().expect("page");
    for text in [
        "early AbortError;",
        "later AbortError;",
        "request AbortError;",
        "reason typed again;",
    ] {
        assert!(html.contains(text), "{html}");
    }
    assert_eq!(count(&r, "pending"), 1);
    assert_eq!(r["network"]["pending"][0]["url"], "https://dui.local/kept");
}
#[test]
fn page_deadline_leaves_unanswered_requests_pending() {
    let r = run(
        r#"
    const late = () => { document.body.textContent = "gave up"; };
    fetch("/standard", { signal: AbortSignal.timeout(8000) }).catch(late);
    const own = new AbortController();
    setTimeout(() => own.abort(), 5000);
    fetch("/own", { signal: own.signal }).catch(late);"#,
        json!({}),
        &[],
    );
    assert!(r["html"].as_str().expect("page").contains("<p>first</p>"));
    assert_eq!(count(&r, "pending"), 2);
}
#[test]
fn abandoned_retries_leave_one_entry() {
    let r = run(
        r#"
    let rounds = 0;
    const poll = () => {
      const limit = new AbortController();
      fetch("/poll", { signal: limit.signal }).catch(() => {});
      setTimeout(() => { limit.abort(); if (++rounds < 5) poll(); }, 1000);
    };
    poll();"#,
        json!({}),
        &[],
    );
    assert_eq!(count(&r, "pending"), 1);
}
#[test]
fn state_applies_to_backend_requests_only() {
    for mode in ["waiting", "failed"] {
        let state = json!({"environment":{"requests":mode,"resources":{"/items":{"body":[]}}}});
        let r = run(
            r#"
    const show = (name, promise) => promise.then(
      () => document.body.append(name + " answered;"), () => document.body.append(name + " failed;"));
    show("written", fetch("/items"));
    show("unknown", fetch("/other", { method: "POST" }));
    show("shipped", fetch("/words.json"));
    const request = new XMLHttpRequest();
    request.open("GET", "/items");
    show("xhr", new Promise((resolve, reject) => { request.onload = resolve; request.onerror = reject; }));
    request.send();"#,
            state,
            &[("words.json", b"{}")],
        );
        let html = r["html"].as_str().expect("page");
        assert!(html.contains("shipped answered;"));
        if mode == "waiting" {
            assert!(html.contains("</script>shipped answered;</body>"));
            assert_eq!(count(&r, "pending"), 3);
        } else {
            for name in ["written", "unknown", "xhr"] {
                assert!(html.contains(&format!("{name} failed;")));
            }
            assert_eq!(count(&r, "pending"), 0);
        }
    }
}
#[test]
fn written_answer_precedes_built_file() {
    for mode in ["waiting", "failed"] {
        let state =
            json!({"environment":{"requests":mode,"resources":{"/items.json":{"body":[]}}}});
        let r = run(
            r#"
    const request = new XMLHttpRequest();
    request.open("GET", "/items.json");
    request.onload = () => document.body.append("answered");
    request.send();
    fetch("/items.json").then(() => document.body.append("answered"));"#,
            state,
            &[("items.json", b"[]")],
        );
        assert!(
            !r["html"]
                .as_str()
                .expect("page")
                .contains("answered</body>")
        );
        assert_eq!(
            count(
                &r,
                if mode == "waiting" {
                    "pending"
                } else {
                    "failed"
                }
            ),
            2
        );
    }
}

#[test]
fn ambiguous_query_falls_back_to_path_and_local_paths_decode_once() {
    let values = evaluate(
        r#"return Promise.all(["/choice?v=1#fragment","/choice?v=2","/a%2520b.txt","data:,inline"].map(async url => (await fetch(url)).text()));"#,
        json!({"resources":{
            "/choice?v=1":[{"body":"one"},{"body":"two"}],
            "/choice?v=2":{"body":"query"},
            "/choice":{"body":"path"}
        }}),
        &[("a%20b.txt", b"once"), ("a b.txt", b"twice")],
    );
    assert_eq!(values, json!(["path", "query", "once", "inline"]));
}
