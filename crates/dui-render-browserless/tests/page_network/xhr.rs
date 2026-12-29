use super::*;
const OBSERVE: &str = r#"const observe = (prepare) => new Promise((resolve) => {
  const request = new XMLHttpRequest();
  const events = [];
  const types = ["loadstart", "progress", "load", "error", "abort", "timeout", "loadend"];
  request.onreadystatechange = () => events.push("state " + request.readyState);
  for (const type of types) {
    request["on" + type] = (event) => events.push(type + " " + event.loaded + "/" + event.total);
    request.upload.addEventListener(type, (event) => events.push("upload " + type + " " + event.loaded));
  }
  request.addEventListener("loadend", () => resolve([events, request]));
  prepare(request);
});"#;

#[test]
fn response_events_and_headers() {
    let seen=evaluate(&[OBSERVE,r#"
    const [events, request] = await observe((request) => {
      request.open("get", "/items#part");
      request.send();
    });
    return [events, request.status, request.statusText, request.getAllResponseHeaders(),
      request.getResponseHeader("X-TOTAL"), request.getResponseHeader("none"),
      new URL(request.responseURL).pathname + new URL(request.responseURL).hash, request.responseText];"#].concat(),json!({"resources":{"/items":{"status":422,"statusText":"Unprocessable","headers":{"X-Total":"3","Content-Length":"2"},"body":[]}}}),&[]);
    assert_eq!(
        seen,
        json!([
            [
                "state 1",
                "loadstart 0/0",
                "state 2",
                "state 3",
                "progress 2/2",
                "state 4",
                "load 2/2",
                "loadend 2/2",
            ],
            422,
            "Unprocessable",
            "content-length: 2\r\ncontent-type: application/json\r\nx-total: 3\r\n",
            "3",
            null,
            "/items",
            "[]",
        ])
    );
}

#[test]
fn network_error_finishes_upload_before_download() {
    let seen = evaluate(
        &[
            OBSERVE,
            r#"
    const [events, request] = await observe((request) => {
      request.open("POST", "/items");
      request.send("four");
    });
    return [events, request.readyState, request.status, request.response, request.responseURL,
      request.getAllResponseHeaders()];"#,
        ]
        .concat(),
        json!({"resources":{"/items":"failed"}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            [
                "state 1",
                "loadstart 0/0",
                "upload loadstart 0",
                "state 4",
                "upload error 0",
                "upload loadend 0",
                "error 0/0",
                "loadend 0/0",
            ],
            4,
            0,
            "",
            "",
            "",
        ])
    );
}

#[test]
fn abort_and_reopen() {
    let seen = evaluate(
        &[
            OBSERVE,
            r#"
    let used;
    const [events] = await observe((request) => {
      used = request;
      request.open("GET", "/nothing");
      request.send();
      request.abort();
    });
    const after = used.readyState;
    const again = new Promise((resolve) => { used.onload = () => resolve(used.response); });
    used.open("GET", "/items");
    used.send();
    const idle = new XMLHttpRequest();
    idle.onabort = () => events.push("wrong");
    idle.open("GET", "/nothing");
    idle.abort();
    return [events.slice(0, 6), after, await again, idle.readyState];"#,
        ]
        .concat(),
        json!({"resources":{"/items":{"body":"again"}}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            [
                "state 1",
                "loadstart 0/0",
                "state 4",
                "abort 0/0",
                "loadend 0/0",
                "state 1"
            ],
            0,
            "again",
            1,
        ])
    );
}

#[test]
fn unanswered_timeout_stays_pending() {
    let report = run(
        r#"
    const request = new XMLHttpRequest();
    request.open("GET", "/items");
    request.timeout = 1000;
    request.ontimeout = request.onerror = () => { document.body.textContent = "gave up"; };
    request.send();
    setTimeout(() => { document.body.textContent = "state " + request.readyState; }, 3000);
  "#,
        json!({}),
        &[],
    );
    assert!(
        report["html"]
            .as_str()
            .expect("html")
            .contains("<body>state 1</body>")
    );
    assert_eq!(count(&report, "pending"), 1);
}

#[test]
fn synchronous_requests() {
    let seen = evaluate(
        r#"const sync = (address) => {
      const request = new XMLHttpRequest();
      request.open("GET", address, false);
      try { request.send(); } catch (error) { return [error.name, request.readyState]; }
      return [request.status, request.responseText, request.readyState];
    };
    return [sync("/items"), sync("/broken"), sync("/nothing")];"#,
        json!({"resources":{"/items":{"body":"now"},"/broken":"failed"}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([[200, "now", 4], ["NetworkError", 4], ["NetworkError", 4],])
    );
}

#[test]
fn exception_order_and_names() {
    let seen = evaluate(
        r#"const name = (action) => {
      const request = new XMLHttpRequest();
      try { return action(request) ?? "nothing"; } catch (error) { return error.name; }
    };
    const sent = (request) => { request.open("GET", "/x"); request.send(); };
    return [
      name((request) => request.send()),
      name((request) => request.setRequestHeader("a", "b")),
      name((request) => { sent(request); request.setRequestHeader("a", "b"); }),
      name((request) => { sent(request); request.withCredentials = true; }),
      name((request) => request.open("GET", "http://[")),
      name((request) => request.open("a b", "/x")),
      name((request) => request.open("trace", "/x")),
      name((request) => { request.open("GET", "/x"); request.setRequestHeader("a b", "c"); }),
      name((request) => { request.open("GET", "/x"); request.setRequestHeader("a", "b\nc"); }),
      name((request) => { request.responseType = "json"; return request.responseText; }),
      name((request) => { request.responseType = "json"; request.open("GET", "/x", false); }),
      name((request) => { request.responseType = "unheard"; return "[" + request.responseType + "]"; }),
      name(() => new XMLHttpRequestUpload()),
    ];"#,
        json!({"resources":{}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            "InvalidStateError",
            "InvalidStateError",
            "InvalidStateError",
            "InvalidStateError",
            "SyntaxError",
            "SyntaxError",
            "SecurityError",
            "SyntaxError",
            "SyntaxError",
            "InvalidStateError",
            "InvalidAccessError",
            "[]",
            "TypeError",
        ])
    );
}

#[test]
fn page_owned_response_types() {
    let seen = evaluate(
        r#"const read = (address, type, mime) => new Promise((resolve) => {
      const request = new XMLHttpRequest();
      request.open("GET", address);
      if (mime) request.overrideMimeType(mime);
      request.responseType = type;
      request.onload = () => resolve(request);
      request.send();
    });
    const json = await read("/json", "json");
    const buffer = await read("/json", "arraybuffer");
    const blob = await read("/json", "blob");
    const page = await read("/page", "document");
    const xml = await read("/xml", "");
    const latin = await read("/latin", "text", "text/plain;charset=iso-8859-2");
    return [
      json.response.a, json.response === json.response, buffer.response instanceof ArrayBuffer,
      buffer.response.byteLength, blob.response instanceof Blob, blob.response.type,
      page.response.querySelector("b").textContent, page.responseXML === page.response,
      xml.responseXML.documentElement.localName, (await read("/page", "")).responseXML,
      (await read("/page", "json")).response, (await read("/gone", "json")).response,
      latin.responseText,
    ];"#,
        json!({"resources":{"/json":{"body":{"a":1}},"/page":{"body":"<b>bold</b>","contentType":"text/html"},"/xml":{"body":"<list><item/></list>","contentType":"application/xml"},"/gone":{"status":204}}}),
        &[("latin", &[0xb1])],
    );
    assert_eq!(
        seen,
        json!([
            1,
            true,
            true,
            7,
            true,
            "application/json",
            "bold",
            true,
            "list",
            null,
            null,
            null,
            "ą",
        ])
    );
}

#[test]
fn interface_constants_and_handler_order() {
    let seen = evaluate(
        r#"
    const request = new XMLHttpRequest();
    const order = [];
    request.addEventListener("loadstart", () => order.push("listener"));
    request.onloadstart = () => order.push("replaced");
    request.addEventListener("loadstart", () => order.push("second"));
    request.onloadstart = () => order.push("handler");
    request.open("GET", "/nothing");
    request.send();
    return [String(request), String(request.upload), XMLHttpRequest.name, XMLHttpRequest.DONE, request.LOADING,
      request instanceof XMLHttpRequestEventTarget, request.upload instanceof XMLHttpRequestUpload,
      request.onload, "ontimeout" in request, order];"#,
        json!({"resources":{}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            "[object XMLHttpRequest]",
            "[object XMLHttpRequestUpload]",
            "XMLHttpRequest",
            4,
            3,
            true,
            true,
            null,
            true,
            ["listener", "handler", "second"],
        ])
    );
}
