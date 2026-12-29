use super::{BrowserlessRenderer, server_fixture};
use dui_ports::Renderer as _;
use serde_json::json;

#[test]
fn server_fetch_preserves_answer_precedence_and_unanswered_keys() {
    let (_directory, mut job) = server_fixture(
        r#"
exports.handler = async (_req, res) => {
  const seen = [];
  for (const url of ['/item?a', '/item?b', '/item?c', '/item?d', '/other']) {
    try {
      const answer = await fetch(url, { method: 'POST' });
      seen.push([answer.headers.get('content-type'), await answer.text()]);
    } catch (error) { seen.push(error.message); }
  }
  res.end(JSON.stringify(seen));
};"#,
    );
    job.state["resources"] = json!({"/other":{"body":"shadowed"}});
    job.state["environment"]["resources"] = json!({
        "https://dui.local/item?a":{"body":null,"contentType":"text/plain"},
        "https://dui.local/item?b":"failed",
        "https://dui.local/item?c":null,
        "/item":{"body":{"id":42}},
        "/item?d":{"body":"shadowed"}
    });
    let output = BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("worker")
        .output;
    assert_eq!(output["status"], 200, "{output}");
    assert_eq!(
        output["html"],
        json!([
            ["text/plain", "null"],
            "fetch failed (declared resource failure)",
            "server-render fetch input is undeclared",
            ["application/json", r#"{"id":42}"#],
            "server-render fetch input is undeclared"
        ])
        .to_string()
    );
    assert_eq!(
        output["diagnostics"]["network"],
        json!({
            "answered":[{"url":"/item?a","source":"declared"},{"url":"/item?d","source":"declared"}],
            "failed":[{"url":"/item?b","source":"declared"}],
            "pending":[{"url":"/item?c","init":{"method":"POST"}},{"url":"/other","init":{"method":"POST"}}]
        })
    );
}

#[test]
fn nested_factory_initializes_with_declared_assets_and_environment() {
    let (_directory, mut job) = server_fixture(
        r#"
exports.app = { make: () => ({
  async init({env, read}) {
    this.text = env.prefix;
    for await (const chunk of read('/hello.txt')) this.text += chunk;
  },
  serve() { return new Response(this.text); }
}) };"#,
    );
    let assets = job.build_output_root.join("public");
    std::fs::create_dir(&assets).expect("assets");
    std::fs::write(assets.join("hello.txt"), "world").expect("asset");
    job.state["serverContract"] = json!({
        "export":"app.make","construct":"factory","initialize":true,"invoke":"serve",
        "assetReader":true,"assetRoots":["missing","/public/"]
    });
    job.state["serverEnv"] = json!({"prefix":"hello "});
    let output = BrowserlessRenderer::new()
        .render_browserless_server(&job)
        .expect("worker")
        .output;
    assert_eq!(output["status"], 200, "{output}");
    assert_eq!(output["html"], "hello world");
}

#[test]
fn class_receives_the_live_manifest_and_only_runs_for_an_official_route() {
    let (_directory, mut job) = server_fixture(
        r#"
module.exports = class Server {
  constructor(manifest) { this.routes = manifest.routes; }
  respond(request) {
    return new Response(this.routes[0].pattern.test(new URL(request.url).pathname) ? "match" : "wrong");
  }
};"#,
    );
    std::fs::write(
        job.build_output_root.join("routes.cjs"),
        r#"exports.table = { routes: [{id:"/item", pattern:/^\/ITEM$/i, params:[]}] };"#,
    )
    .expect("manifest");
    job.state["serverContract"] = json!({
        "export":"default","construct":"class","manifest":{"module":"routes.cjs","export":"default.table"}
    });
    let mut renderer = BrowserlessRenderer::new();
    let missing = renderer
        .render_browserless_server(&job)
        .expect("worker")
        .output;
    assert_eq!(missing["status"], 0, "{missing}");
    assert_eq!(
        missing["diagnostics"]["unresolvedInputs"][0]["pathname"],
        "/users/42"
    );
    job.request_url = "/item".into();
    let matched = renderer
        .render_browserless_server(&job)
        .expect("worker")
        .output;
    assert_eq!(matched["status"], 200, "{matched}");
    assert_eq!(matched["html"], "match");
}

#[test]
fn missing_and_unsupported_contracts_preserve_entry_evaluation_order() {
    let (_directory, mut job) = server_fixture("throw new Error('entry loaded');");
    for (contract, expected) in [
        (
            json!({}),
            "built server entry has no declared construction contract",
        ),
        (
            json!({"export":"handler","construct":"other"}),
            "entry loaded",
        ),
    ] {
        job.state["serverContract"] = contract;
        let report = BrowserlessRenderer::new()
            .render_browserless_server(&job)
            .expect("worker")
            .output;
        assert_eq!(report["status"], 0, "{report}");
        assert_eq!(report["error"]["message"], expected);
    }
}
