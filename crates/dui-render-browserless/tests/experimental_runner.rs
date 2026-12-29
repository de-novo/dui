//! Replay the diagnostic entry through the shipped bounded worker.
#[path = "../examples/execute-browserless/runner.rs"]
mod runner;
use serde_json::{Value, json};
use std::fs;

#[test]
fn replay_module_inputs_and_failures() {
    let root = tempfile::tempdir().expect("fixture");
    let file = |name: &str| root.path().join(name);
    fs::write(file("index.html"),r#"<!doctype html><html><head><script type="module" src="/client.js"></script></head><body><div id="root"></div><script>window.order=['inline']</script></body></html>"#).expect("page");
    fs::write(
        file("client.js"),
        r#"
        import {name} from './name.js';
        order.push(name);
        const output=document.querySelector('#root');
        output.className='a b';
        output.textContent='initial';
        setTimeout(()=>{order.push('timer');output.textContent=order.join(' ');},4);
        window.__debugY=[Date.now(),Math.random(),innerWidth,innerHeight,window.titleInput,
          {kind:'undefined'}, {kind:'undefined',value:42},
          {absent:undefined,keep:{kind:'undefined'},source:'user',stack:'words'}];
    "#,
    )
    .expect("client");
    fs::write(file("name.js"), "export const name='loaded';").expect("dependency");
    fs::write(
        file("bootstrap.js"),
        "window.titleInput=window.__browserlessState.title;",
    )
    .expect("bootstrap");
    fs::write(file("state.json"), r#"{"title":"demo"}"#).expect("state");
    fs::write(file("error.js"), "throw new Error('broken module')").expect("failure");
    fs::write(
        file("plain.html"),
        "<html><body><p>static</p></body></html>",
    )
    .expect("plain");
    for (page, entry, expected) in [
        (
            "index.html",
            None,
            Ok(json!([
                1735689600000_u64,
                0.5262538872193545,
                1440,
                920,
                null,
                {"kind":"undefined"}, {"kind":"undefined","value":42},
                {"keep":{"kind":"undefined"},"source":"user","stack":"words"}
            ])),
        ),
        (
            "index.html",
            Some("client.js"),
            Ok(json!([
                1700000000000_u64,
                0.011704753153026104,
                390,
                844,
                "demo",
                {"kind":"undefined"}, {"kind":"undefined","value":42},
                {"keep":{"kind":"undefined"},"source":"user","stack":"words"}
            ])),
        ),
        ("index.html", Some("error.js"), Err("broken module")),
        ("plain.html", None, Err("no module script entry in HTML")),
    ] {
        let path = |name: &str| file(name).to_string_lossy().into_owned();
        let mut args = vec![
            "--html".to_string(),
            path(page),
            "--out".into(),
            path("out/report.json"),
        ];
        if let Some(module) = entry {
            args.extend(["--module".into(), module.into()]);
        }
        if entry == Some("client.js") {
            args.extend(
                [
                    "--seed",
                    "7",
                    "--fixed-now",
                    "1700000000000",
                    "--width",
                    "390",
                    "--height",
                    "844",
                ]
                .map(str::to_owned),
            );
            args.extend([
                "--state-json".into(),
                path("state.json"),
                "--bootstrap-js".into(),
                path("bootstrap.js"),
            ]);
        }
        runner::run(&args).expect("execute");
        let out: Value =
            serde_json::from_slice(&fs::read(file("out/report.json")).expect("report"))
                .expect("json");
        assert_eq!(out["settled"], expected.is_ok());
        assert_eq!(out["network"]["pending"], json!([]));
        match expected {
            Ok(probe) => {
                assert_eq!(out["debugY"], probe);
                assert_eq!(out["modules"], json!([path("client.js"), path("name.js")]));
                assert_eq!(out["timerDrain"]["virtualNow"], 4);
                assert_eq!(
                    out["elements"][3],
                    json!({"tag":"div","classes":["a","b"],"id":"root","attributes":{"class":"a b","id":"root"},"depth":1,"index":3,"text":"inline loaded timer","xpath":"/html[1]/body[1]/div[1]"})
                );
            }
            Err(message) => assert_eq!(out["moduleError"]["message"], message),
        }
    }
}

#[test]
fn declared_resource_is_answered_and_unrecorded_request_stays_pending() {
    let root = tempfile::tempdir().expect("fixture");
    let path = |name: &str| root.path().join(name).to_string_lossy().into_owned();
    fs::write(
        path("index.html"),
        r#"<body><main></main><script type="module" src="fetch.js"></script>"#,
    )
    .expect("page");
    fs::write(path("fetch.js"),r#"
        fetch('/message').then(r=>r.json()).then(v=>document.querySelector('main').textContent=v.message);
        fetch('/missing');
    "#).expect("module");
    fs::write(path("state.json"),json!({"environment":{"resources":{"https://dui.local/message":{"body":{"message":"answer"}}}}}).to_string()).expect("state");
    runner::run(&[
        "--html".into(),
        path("index.html"),
        "--state-json".into(),
        path("state.json"),
        "--out".into(),
        path("result.json"),
    ])
    .expect("execute");
    let out: Value =
        serde_json::from_slice(&fs::read(path("result.json")).expect("output")).expect("report");
    assert_eq!(out["network"]["answered"][0]["source"], "declared");
    assert_eq!(
        out["network"]["pending"].as_array().expect("pending").len(),
        1
    );
    assert_eq!(
        out["network"]["pending"][0]["url"],
        "https://dui.local/missing"
    );
    assert_eq!(out["network"]["failed"], json!([]));
    assert!(
        out["html"]
            .as_str()
            .expect("html")
            .contains("<main>answer</main>")
    );
}
