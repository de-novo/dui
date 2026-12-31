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

/// The page tells an interface of the platform from a plain object by all of this.
#[test]
fn interface_of_the_page() {
    let seen = evaluate(
        r#"const refused = (action) => { try { action(); return "nothing"; } catch (error) {
      return [error.name, error instanceof TypeError, error instanceof DOMException].join(); } };
    const open = XMLHttpRequest.prototype.open;
    class Counted extends XMLHttpRequest {
      constructor() { super(); this.opened = 0; }
      open(...args) { this.opened++; return super.open(...args); }
    }
    const counted = new Counted();
    counted.open("GET", "/x");
    const made = Reflect.construct(XMLHttpRequest, [], Counted);
    const field = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, "readyState");
    return [
      open instanceof Function, [open.name, open.length],
      [field.get.name, field.set, field.enumerable, field.configurable],
      Function.prototype.toString.call(open).includes("[native code]"),
      Object.getPrototypeOf(XMLHttpRequest) === XMLHttpRequestEventTarget,
      Object.getPrototypeOf(XMLHttpRequestEventTarget) === EventTarget,
      [counted instanceof Counted, counted instanceof EventTarget, counted.readyState, counted.opened],
      [made instanceof Counted, made.readyState], Object.keys(counted), String(counted),
      refused(() => XMLHttpRequest()), refused(() => new open()), refused(() => open.call({}, "GET", "/")),
      refused(() => open.call(new EventTarget(), "GET", "/")),
      refused(() => XMLHttpRequest.prototype.readyState), refused(() => new XMLHttpRequest().send()),
      refused(() => { new XMLHttpRequest().timeout = Symbol(); }).split(",")[0],
      refused(() => new XMLHttpRequest().open({ toString() { throw new DOMException("", "Mine"); } }, "/")),
    ];"#,
        json!({"resources":{}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            true,
            ["open", 2],
            ["get readyState", null, false, true],
            true,
            true,
            true,
            [true, true, 1, 1],
            [true, 0],
            ["opened"],
            "[object XMLHttpRequest]",
            "TypeError,true,false",
            "TypeError,true,false",
            "TypeError,true,false",
            "TypeError,true,false",
            "TypeError,true,false",
            "InvalidStateError,false,true",
            "TypeError",
            "Mine,false,true",
        ])
    );
}

#[test]
fn stacks_begin_where_the_page_called() {
    let seen = evaluate(
        r#"const sends = () => new XMLHttpRequest().send();
    const opens = () => new XMLHttpRequest().open("\ud800", "/x");
    return [sends, opens].map((action) => {
      try { action(); } catch (error) {
        const [message, first] = error.stack.split("\n");
        // The page's own letter comes back, and only then becomes one that a report can hold.
        return [message.replace("\ud800", "lone"), first.trim().split(" ")[1], error.stack.includes("wasm")];
      }
    });"#,
        json!({"resources":{}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            [
                "InvalidStateError: The request must be opened and not sent yet.",
                "sends",
                false
            ],
            ["SyntaxError: \"lone\" is no method", "opens", false],
        ])
    );
}

/// Every handler uses the request again while the call that fired its event still runs.
#[test]
fn handlers_use_the_request_again() {
    let seen = evaluate(
        r#"const request = new XMLHttpRequest();
    const order = [];
    let again = 2;
    const types = ["readystatechange", "loadstart", "progress", "load", "abort", "loadend"];
    for (const type of types) request["on" + type] = () => {
      order.push(type + " " + request.readyState);
      request.onerror = request.onerror;
      if (type === "progress" && again-- > 0) {
        request.abort();
        request.open("GET", "/items");
        request.send();
      }
    };
    request.open("GET", "/items");
    request.send();
    await new Promise((resolve) => setTimeout(resolve, 1));
    let depth = 0;
    const endless = new XMLHttpRequest();
    endless.onreadystatechange = () => {
      depth++;
      endless.abort();
      endless.open("GET", "/items");
      endless.send();
      endless.abort();
    };
    const errors = [];
    addEventListener("error", (event) => { errors.push(event.error.name); event.preventDefault(); });
    endless.open("GET", "/items");
    return [order.join(), request.responseText, depth > 10, errors.includes("RangeError")];"#,
        json!({"resources":{"/items":{"body":"three"}}}),
        &[],
    );
    let cycle = "readystatechange 1,loadstart 1,readystatechange 2,readystatechange 3,progress 3,";
    let aborted = "readystatechange 4,abort 4,loadend 4,";
    let first = cycle;
    assert_eq!(
        seen,
        json!([
            format!("{first}{aborted}{cycle}{aborted}{cycle}readystatechange 4,load 4,loadend 4"),
            "three",
            true,
            true,
        ])
    );
}

#[test]
fn answers_keep_their_place_among_microtasks() {
    let seen = evaluate(
        r#"const order = [];
    const request = new XMLHttpRequest();
    const note = (name) => Promise.resolve().then(() => order.push(name));
    request.onload = () => { order.push("load"); note("after load"); };
    request.onloadend = () => order.push("loadend");
    setTimeout(() => order.push("timer"), 0);
    note("before");
    request.open("GET", "/items");
    request.send();
    order.push("sent");
    note("after").then(() => order.push("later"));
    await new Promise((resolve) => setTimeout(resolve, 1));
    return order;"#,
        json!({"resources":{"/items":{"body":"x"}}}),
        &[],
    );
    assert_eq!(
        seen,
        json!([
            "sent",
            "before",
            "load",
            "loadend",
            "after",
            "after load",
            "later",
            "timer"
        ])
    );
}
