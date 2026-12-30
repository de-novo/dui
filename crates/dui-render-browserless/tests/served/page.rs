use super::{Server, json, live::Page, open};

#[test]
fn application_requests_remain_pending() {
    let (report, mut asked) = open(
        r##"<!doctype html><link rel="stylesheet" href="/page.css">
      <p></p><script type="module" src="/main.js"></script>"##,
        &[
            (
                "/main.js",
                "text/javascript",
                r##"import { word } from '/word.js';
      const lazy = await import('/lazy.js');
      document.querySelector('p').textContent = word + lazy.word;
      fetch('/api/plain');
      const request = new XMLHttpRequest(); request.open('GET', '/api/xhr'); request.send();
      const data = document.createElement('link'); data.rel = 'preload'; data.as = 'fetch';
      data.href = '/api/preload'; document.head.append(data);"##,
            ),
            (
                "/word.js",
                "text/javascript",
                r#"export const word = "one";"#,
            ),
            (
                "/lazy.js",
                "text/javascript",
                r#"export const word = "two";"#,
            ),
            ("/page.css", "text/css", "p { color: red }"),
        ],
        None,
    );
    assert!(
        report["html"]
            .as_str()
            .expect("html")
            .contains("<p>onetwo</p>")
    );
    asked.sort();
    assert_eq!(
        asked,
        ["/", "/lazy.js", "/main.js", "/page.css", "/word.js"]
    );
    let mut pending: Vec<_> = report["network"]["pending"]
        .as_array()
        .expect("requests")
        .iter()
        .map(|v| {
            v["url"]
                .as_str()
                .expect("url")
                .splitn(4, '/')
                .nth(3)
                .expect("path")
        })
        .collect();
    pending.sort();
    assert_eq!(pending, ["api/plain", "api/preload", "api/xhr"]);
}
#[test]
fn words_only() {
    let (report, _) = open(
        "<!doctype html><title>Words</title><p>words only</p>",
        &[],
        None,
    );
    assert_eq!(report["completedWithoutFatalError"], true);
    assert!(
        report["html"]
            .as_str()
            .expect("page")
            .contains("<p>words only</p>")
    );
}
#[test]
fn missing_image_is_not_a_copy_of_the_document() {
    let (report, _) = open(
        r##"<!doctype html><img src="/page.png" onload="this.alt='shown'" onerror="this.alt='broken'"><img src="/a.svg" onload="this.alt='shown'" onerror="this.alt='broken'">"##,
        &[
            ("/page.png", "text/html", "<!doctype html><p>the app</p>"),
            (
                "/a.svg",
                "image/svg+xml",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#,
            ),
        ],
        None,
    );
    let alt: Vec<_> = report["html"]
        .as_str()
        .expect("html")
        .split("alt=\"")
        .skip(1)
        .map(|s| s.split_once('"').expect("alt").0)
        .collect();
    assert_eq!(alt, ["broken", "shown"]);
    let images: Vec<_> = report["served"]["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .filter(|v| v["destination"] == "image")
        .map(|v| {
            (
                v["url"]
                    .as_str()
                    .expect("url")
                    .splitn(4, '/')
                    .nth(3)
                    .expect("path"),
                !v.get("sha256").expect("digest").is_null(),
            )
        })
        .collect();
    assert_eq!(images, [("page.png", false), ("a.svg", true)]);
}
#[test]
fn served_input_digests_include_refusals() {
    let page = r##"<!doctype html><link rel="stylesheet" href="/page.css"><link rel="stylesheet" href="/gone.css">
      <script type="module" src="/main.js"></script>"##;
    let server = Server::new(
        page,
        &[
            (
                "/main.js",
                "text/javascript",
                "document.body.append('ready');",
            ),
            ("/page.css", "text/css", "p { color: red }"),
        ],
    );
    let (report, _) = super::execute(&server, None);
    let mut inputs = report["served"]["inputs"]
        .as_array()
        .expect("inputs")
        .clone();
    inputs.sort_by(|a, b| a["url"].as_str().cmp(&b["url"].as_str()));
    let base = format!("http://{}/", server.address);
    // Fixed SHA-256 values of the exact UTF-8 fixture bodies.
    let expected = json!([
        {"url":base,"destination":"document","sha256":"860957ec1f442d10f3eb38df6f7f2e95b4f1ff7a6c8f363c0285dcb7245a260f"},
        {"url":format!("{base}gone.css"),"destination":"style","sha256":null},
        {"url":format!("{base}main.js"),"destination":"script","sha256":"382420e92d07d40f14937e595d277afd77c932f1b6ef902306bdd2a31b9ea84c"},
        {"url":format!("{base}page.css"),"destination":"style","sha256":"9e07b08613fbdd60c86e0c2c79ebb9d9500026029d194b2ed4851042c026f26e"},
    ]);
    assert_eq!(json!(inputs), expected);
    assert_eq!(report["served"].get("message"), Some(&json!(null)));
}
#[test]
fn only_the_document_can_be_the_page_of_a_missing_address() {
    let page =
        r#"<!doctype html><p>nothing here</p><script type="module" src="/gone.js"></script>"#;
    let server = Server::new(page, &[]);
    server.set(
        "/gone.js",
        "missing-page",
        "<!doctype html><p>no script</p>",
    );
    let facts = |report: &serde_json::Value| {
        let served = &report["served"];
        let mut inputs: Vec<_> = (served["inputs"].as_array().expect("inputs").iter())
            .map(|it| (it["destination"].to_string(), !it["sha256"].is_null()))
            .collect();
        inputs.sort();
        (inputs, served["missingPage"] == true)
    };
    let inputs = [("document", true), ("script", false)];
    let inputs = inputs.map(|(name, is_there)| (format!("\"{name}\""), is_there));
    let inputs = inputs.to_vec();
    let (report, _) = super::execute(&server, None);
    assert_eq!(facts(&report), (inputs.clone(), false));
    server.set("/", "missing-page", page);
    let (report, _) = super::execute(&server, None);
    assert_eq!(facts(&report), (inputs, true));
    assert!(
        report["html"]
            .as_str()
            .expect("html")
            .contains("nothing here")
    );
    server.set("/", "missing-page", " \n");
    let refused = super::attempt(&server, None).expect_err("no page at all");
    assert!(refused.contains("does not answer"), "{refused}");
}
#[test]
fn settled_updates_and_reload() {
    let page = Page::start(
        Server::new(
            r#"<!doctype html><p>first</p><script type="module" src="/main.js"></script>"#,
            &[(
                "/main.js",
                "text/javascript",
                r##"new EventSource('/events').onmessage = ({ data }) => {
      if (data === 'reload') location.reload();
      else document.querySelector('p').textContent = data;
    };"##,
            )],
        ),
        json!({}),
        None,
    );
    assert!(
        page.opened()["html"]
            .as_str()
            .expect("html")
            .contains("<p>first</p>")
    );
    assert!(
        page.change("second")["html"]
            .as_str()
            .expect("html")
            .contains("<p>second</p>")
    );
    page.server.send("reload");
    page.expect("reload");
}
#[test]
fn shadow_overlay() {
    let page = Page::start(
        Server::new(
            r##"<!doctype html><p>first</p><script type="module" src="/client.js"></script>
      <script type="module" src="/main.js"></script>"##,
            &[
                (
                    "/client.js",
                    "text/javascript",
                    r##"
      class Message extends HTMLElement {
        constructor(text) {
          super();
          const line = document.createElement('pre');
          line.textContent = text;
          line.style.cssText = 'position: fixed; inset: 0';
          this.attachShadow({ mode: 'open' }).append(line);
        }
      }
      customElements.define('some-message', Message);
      new EventSource('/events').onmessage = ({ data }) => {
        document.querySelector('some-message')?.remove();
        if (data.startsWith('error ')) document.body.append(new Message(data.slice(6)));
        else dispatchEvent(new CustomEvent('text', { detail: data }));
      };"##,
                ),
                (
                    "/main.js",
                    "text/javascript",
                    r##"addEventListener('text', ({ detail }) => {
      const note = document.createElement('aside');
      note.textContent = detail;
      document.body.append(note);
    });"##,
                ),
            ],
        ),
        json!({}),
        None,
    );
    page.opened();
    page.server.send("error src/main.js:3:7 missing bracket");
    let broken = page.expect("broken");
    assert!(broken.get("result").is_none());
    assert_eq!(broken["reason"], "src/main.js:3:7 missing bracket");
    assert!(
        page.change("repaired")["html"]
            .as_str()
            .expect("html")
            .contains("<aside>repaired</aside>")
    );
}
#[test]
fn named_modules() {
    let page = Page::start(
        Server::new(
            r##"<!doctype html><p>first</p><script src="/bundle.js"></script>"##,
            &[(
                "/bundle.js",
                "text/javascript",
                r##"(0, eval)("window.overlay = (text) => {\n      const frame = document.createElement('iframe');\n      frame.style.cssText = 'position: fixed; top: 0; left: 0; width: 100%; height: 100%';\n      frame.onload = () => { frame.contentDocument.body.innerHTML = '<div>' + text + '</div>'; };\n      document.body.append(frame);\n    };\n    //# sourceURL=bundle:///tool/client/overlay.js");
(0, eval)("new EventSource('/events').onmessage = ({ data }) => {\n      if (data.startsWith('error ')) overlay(data.slice(6)); else dispatchEvent(new CustomEvent('text'));\n    };\n    //# sourceURL=bundle:///tool/client/index.js");
(0, eval)("addEventListener('text', () => {\n      const dialog = document.createElement('dialog');\n      dialog.textContent = 'own dialog';\n      document.body.append(dialog);\n    });\n    //# sourceURL=bundle:///src/app.js");"##,
            )],
        ),
        json!({}),
        None,
    );
    page.opened();
    page.change("text");
    page.server.send("error app.js:2 missing bracket");
    let broken = page.expect("broken");
    assert!(broken.get("result").is_none());
    assert_eq!(broken["reason"], "app.js:2 missing bracket");
}
#[test]
fn called_script() {
    let page = Page::start(
        Server::new(
            r##"<!doctype html><p>first</p><script src="/messages.js"></script><script src="/client.js"></script>"##,
            &[
                (
                    "/messages.js",
                    "text/javascript",
                    r##"window.show = (text, place) => {
        const holder = document.createElement('script');
        const message = document.createElement('div');
        message.style.cssText = 'position: fixed;' + place;
        message.textContent = text;
        holder.type = 'text/plain'; holder.style.display = 'block';
        holder.append(message); document.body.append(holder);
      };"##,
                ),
                (
                    "/client.js",
                    "text/javascript",
                    r##"show('ready', 'bottom: 20px; left: 20px');
      new EventSource('/events').onmessage = ({ data }) => {
        if (data === 'badge') show('building', 'bottom: 20px; left: 20px'); else show(data, 'inset: 0');
      };"##,
                ),
            ],
        ),
        json!({}),
        None,
    );
    page.opened();
    page.change("badge");
    page.server.send("main.js:1 missing bracket");
    let broken = page.expect("broken");
    assert!(broken.get("result").is_none());
    assert_eq!(broken["reason"], "main.js:1 missing bracket");
}

#[test]
fn a_client_wrapper_only_covers_the_page_while_the_dialog_is_open() {
    let page = Page::start(
        Server::new(
            r#"<!doctype html><p>first</p><script src="/client.js"></script>"#,
            &[(
                "/client.js",
                "text/javascript",
                r#"
        const events = new EventSource('/events');
        const holder = document.createElement('script');
        holder.type = 'text/plain';
        holder.style.cssText = 'position:absolute;display:block';
        const portal = holder.appendChild(document.createElement('div'));
        const root = portal.attachShadow({mode:'open'});
        root.innerHTML = '<style>aside {display:none} aside.open {display:block;position:fixed;inset:0}</style><aside></aside>';
        const dialog = root.querySelector('aside');
        document.body.append(holder);
        const style = getComputedStyle(holder);
        for (const obj of [window,document,holder,style]) {
          if ('clientStyle' in obj || 'client_style' in obj) throw Error('host method on page');
        }
        events.onmessage = ({data}) => {
          dialog.className = data === 'closed' ? '' : 'open';
          dialog.textContent = data;
          holder.title = data;
        };"#,
            )],
        ),
        json!({}),
        None,
    );
    page.opened();
    page.server.send("main.js:1 missing bracket");
    assert_eq!(page.expect("broken")["reason"], "main.js:1 missing bracket");
    page.change("closed");
}
