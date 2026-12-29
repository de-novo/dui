//! One declared request as observed through both supported handler interfaces.
use super::{BrowserlessRenderer, server_fixture};
use dui_ports::Renderer as _;
use serde_json::{Value, json};

fn run(web: bool, change: impl FnOnce(&mut Value)) -> Value {
    let (_directory, mut job) = server_fixture(
        r#"exports.handler = (req, res) => {
  res.end(JSON.stringify([req.method, req.url, req.headers.cookie, req.headers['x-value'],
    req.headers.host, req.headers['user-agent'], req.headers.accept, req.headers['x-forwarded-proto']]));
};
exports.respond = req => {
  const url = new URL(req.url);
  const headers = ['cookie', 'x-value', 'host', 'user-agent', 'accept', 'x-forwarded-proto'];
  return new Response(JSON.stringify([req.method, url.pathname + url.search,
    ...headers.map(name => req.headers.get(name))]));
};"#,
    );
    if web {
        job.state["serverContract"] =
            json!({"export":"respond","construct":"direct","invoke":"respond"});
    }
    job.request_url = "/users/42?keep=a%20b&remove=1&q=old&q=older#fragment".into();
    job.state["serverRequest"] = json!({
        "method":"post",
        "headers":{"X-Value":["one", 2, false], "Cookie":"prior=1", "Accept":null, "HOST":"example.test"},
        "cookies":{"x/y":"a b+!()", "z":"한"},
        "searchParams":{"remove":null,"q":["a b",null,false,2]},
        "provenance":{"headers":"example"}
    });
    job.state["requestProvenance"] = json!({"headers":"ignored","cookies":"state"});
    change(&mut job.state);
    BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("worker")
        .output
}

fn applied() -> Value {
    json!([
        {"type":"headers","provenance":"example"},
        {"type":"cookies","provenance":"state"},
        {"type":"searchParams","provenance":"declared"}
    ])
}

#[test]
fn node_and_fetch_apply_the_same_inputs_and_provenance() {
    for web in [false, true] {
        let output = run(web, |_| {});
        assert_eq!(output["status"], 200, "{output}");
        let seen: Value =
            serde_json::from_str(output["html"].as_str().expect("body")).expect("request");
        assert_eq!(
            seen,
            json!([
                "POST",
                "/users/42?keep=a+b&q=a+b&q=false&q=2",
                "prior=1; x%2Fy=a%20b%2B!(); z=%ED%95%9C",
                "one, 2, false",
                "example.test",
                "dui-browserless/1",
                "text/html,application/xhtml+xml",
                "https"
            ])
        );
        assert_eq!(output["diagnostics"]["appliedInputs"], applied());
    }
}

#[test]
fn empty_primary_request_takes_precedence_and_preserves_url_bytes() {
    for web in [false, true] {
        let output = run(web, |state| state["request"] = json!({}));
        let seen: Value =
            serde_json::from_str(output["html"].as_str().expect("body")).expect("request");
        assert_eq!(
            seen,
            json!([
                "GET",
                "/users/42?keep=a%20b&remove=1&q=old&q=older",
                null,
                null,
                "dui.local",
                "dui-browserless/1",
                "text/html,application/xhtml+xml",
                "https"
            ])
        );
        assert_eq!(output["diagnostics"]["appliedInputs"], json!([]));
    }
}

#[test]
fn invalid_official_expression_keeps_input_evidence_and_never_calls_either_handler() {
    for web in [false, true] {
        let output = run(web, |state| {
            state["serverRouteMatcher"]["namedRegex"] = json!("[")
        });
        assert_eq!(output["status"], 0, "{output}");
        assert_eq!(output["html"], "");
        assert_eq!(output["diagnostics"]["appliedInputs"], applied());
        let missing = &output["diagnostics"]["unresolvedInputs"][0];
        assert_eq!(missing["type"], "route-matcher-missing");
        assert_eq!(missing["pathname"], "/users/42");
        assert!(
            missing["reason"]
                .as_str()
                .expect("reason")
                .contains("could not be applied")
        );
    }
}

#[test]
fn node_streams_keep_header_order_callbacks_and_the_response_body() {
    let (_directory, job) = server_fixture(
        r#"
exports.handler = (req,res,context) => {
  res.setHeader('Set-Cookie','first=1');
  res.appendHeader('set-cookie','second=2');
  res.writeHead(203,'Local',{'X-Answer':'yes'});
  res.setHeader('x-delete',1);
  res.removeHeader('X-Delete');
  const facts = [req.headersDistinct.host,req.socket === req.connection,req.httpVersion,
    req.socket.encrypted,res.headersSent,res.statusMessage,res.getHeaderNames(),res.getHeader('x-answer')];
  res.write(JSON.stringify(facts));
  context.waitUntil(Promise.resolve());
  setTimeout(() => res.end(Buffer.from(' done')),1);
};"#,
    );
    let output = BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("render")
        .output;
    assert_eq!(output["status"], 203, "{output}");
    assert_eq!(
        output["headers"],
        json!({"set-cookie":["first=1","second=2"],"x-answer":"yes"})
    );
    assert_eq!(
        output["html"],
        r#"[["dui.local"],true,"1.1",true,true,"Local",["set-cookie","x-answer"],"yes"] done"#
    );
}
