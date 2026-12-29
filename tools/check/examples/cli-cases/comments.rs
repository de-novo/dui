//! Keep review comments the same over the CLI, MCP and the viewer server, across two runs.
use super::{Case, Duration, Result, Value, array, hosts, json, path, string, viewer};

pub(super) fn check(c: &Case) -> Result<Value> {
    c.toggle()?;
    let capture = || c.run(&["run", path(&c.site), path(&c.site.join("dui.json"))]);
    let run = capture()?;
    let run = string(&run["output"]);
    let mut wide = Value::Null;
    for (over_mcp, author, body, target) in [
        (
            false,
            "alice",
            "Clarify header contrast on home screen",
            json!({"kind":"screen","path":"/"}),
        ),
        (
            true,
            "bob",
            "Mobile CTA wraps at 375px",
            json!({"kind":"cell","path":"/","width":375}),
        ),
        (
            false,
            "alice",
            "Verify navigation transition",
            json!({"kind":"transition","path":"/","to":"/details"}),
        ),
    ] {
        let input = json!({"run":run,"target":target,"author":author,"body":body});
        let added = if over_mcp {
            hosts::mcp(c, "comment_add", input)?
        } else {
            c.run(&["comment", "add", &input.to_string()])?
        };
        let comment = &added["comment"];
        assert_eq!(comment["status"], "open", "{comment}");
        for (key, value) in target.as_object().ok_or("target")? {
            assert_eq!(comment["location"][key], *value, "{comment}");
        }
        if over_mcp {
            wide = comment["id"].clone();
        }
    }
    let list = c.run(&["comment", "list", &json!({"run":run}).to_string()])?;
    assert_eq!(list, hosts::mcp(c, "comment_list", json!({"run":run}))?);
    assert_eq!(list["summary"]["total"], 3);
    assert_eq!(list["summary"]["open"], 3);

    let resolved = hosts::mcp(c, "comment_resolve", json!({"id":wide}))?;
    assert_eq!(resolved["comment"]["status"], "resolved");
    let reopened = c.run(&["comment", "reopen", string(&wide)])?;
    assert_eq!(reopened["comment"]["status"], "open");

    // Comments belong to the project, so a later run shows them at the same place.
    let next = capture()?;
    let next = string(&next["output"]);
    let kept = hosts::mcp(c, "comment_list", json!({"run":next,"path":"/"}))?;
    assert_eq!(kept["summary"]["total"], 3);

    let (_server, url) = viewer::start(
        &mut c.command(&[], &["open", "--no-open", next]),
        Duration::from_secs(30),
    )?;
    let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
    let shown = array(&runs).first().ok_or("the server lists no run")?;
    let query = viewer::query(&[("projectId", string(&shown["projectId"])), ("path", "/")]);
    let api = format!("{url}/api/comments");
    let served: Value = serde_json::from_str(&viewer::get(&format!("{api}?{query}"))?)?;
    assert_eq!(served["summary"]["total"], 3);
    let posted = viewer::post(
        &api,
        &json!({
            "op": "add",
            "run": shown["key"],
            "target": {"kind":"screen","path":"/"},
            "author": "viewer-user",
            "body": "Posted from viewer API",
        }),
    )?;
    assert_eq!(posted["comment"]["body"], "Posted from viewer API");
    Ok(json!({"ok":true,"comments":4,"cliMcpParity":true,"crossRunPersistence":true}))
}
