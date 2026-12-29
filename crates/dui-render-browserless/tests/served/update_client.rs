//! Which texts over the page are the server's word, and which are the application's own.
use super::{
    Server, Value, fs, json,
    live::{Page, result},
};

const COVER: &str = "const cover = (text) => {
    const box = document.createElement('div');
    box.style.cssText = 'position: fixed; inset: 0';
    box.textContent = text;
    document.body.append(box);
  };";
const CLIENT: &str = "/client.js";
const MODULE: &str = "module";
const CLASSIC: &str = "text/javascript";
const ORDER: &str = "Order 17 is ready";

/// The page of `script`, once the server said `word`: its fact and the message that it draws and
/// that nothing proves.
fn after(script: &str, word: &str, at: &str, kind: &str) -> (Value, Value) {
    let project = tempfile::tempdir().expect("project");
    for file in ["src/orders.js", "node_modules/tool/client.js"] {
        let file = project.path().join(file);
        fs::create_dir_all(file.parent().expect("folder")).expect("folders");
        fs::write(file, "").expect("source");
    }
    let server = Server::new(
        &format!(
            r#"<!doctype html><main></main><script type="{kind}" src="{at}"></script>
      <script type="module" src="/main.js"></script>"#
        ),
        &[
            (
                "/main.js",
                "text/javascript",
                "document.querySelector('main').append('orders');",
            ),
            (at, "text/javascript", script),
        ],
    );
    let page = Page::follow(server, &["--project-root".into(), project.path().into()]);
    page.opened();
    page.server.send(word);
    let fact = page.next();
    let unproven = if fact.get("result").is_some() {
        result(&fact)["served"]["unprovenMessage"].clone()
    } else {
        Value::Null
    };
    (fact, unproven)
}

fn shows(text: &str) -> String {
    format!("{COVER} new EventSource('/events').onmessage = ({{ data }}) => cover({text});")
}

#[test]
fn dialog_of_an_authored_script_is_the_application_s_also_with_the_server_s_words() {
    for (script, word, kind) in [
        (shows("'Confirm order'"), "order", MODULE),
        (shows("data"), ORDER, MODULE),
        (shows("data"), ORDER, CLASSIC),
    ] {
        let (fact, unproven) = after(&script, word, "/base/src/orders.js?t=1", kind);
        assert_eq!(fact["follow"], "changed", "{kind}: {fact}");
        assert_eq!(unproven, Value::Null);
    }
}

#[test]
fn text_of_an_unknown_script_that_the_server_did_not_say_is_drawn_and_not_verified() {
    let (fact, unproven) = after(&shows("'Confirm order'"), "order", CLIENT, MODULE);
    assert_eq!(fact["follow"], "changed", "{fact}");
    assert_eq!(unproven, "Confirm order");
}

#[test]
fn bundle_that_draws_the_page_too_can_show_a_dialog_of_its_own() {
    for (draws, kind) in [
        (".after(document.createElement('ul'));", MODULE),
        (".after(document.createElement('ul'));", CLASSIC),
        (".innerHTML = '<ul></ul>';", MODULE),
        (".outerHTML = '<main><ul></ul></main>';", MODULE),
        (".insertAdjacentHTML('afterend', '<ul></ul>');", MODULE),
    ] {
        let script = format!("document.querySelector('main'){draws}{}", shows("data"));
        let (fact, unproven) = after(&script, ORDER, CLIENT, kind);
        assert_eq!(fact["follow"], "changed", "{draws} {kind}: {fact}");
        assert_eq!(unproven, ORDER);
    }
}

#[test]
fn installed_client_that_repeats_the_server_s_words_has_its_message_held_back() {
    let word = json!({
        "type": "error",
        "err": {"message": "\u{1b}[31mmissing   bracket\u{1b}[39m\nin orders.js"},
    })
    .to_string();
    let own = shows("'missing bracket'");
    for at in [CLIENT, "/node_modules/tool/client.js"] {
        let (fact, _) = after(&own, &word, at, MODULE);
        assert_eq!(fact["follow"], "broken", "{at}: {fact}");
    }
    // A part with other words around it.
    let script = shows(r"'Failed: ' + JSON.parse(data).err.message.split('\u001b')[1].slice(4)");
    let (_, unproven) = after(&script, &word, CLIENT, MODULE);
    assert_eq!(unproven, "Failed: missing   bracket");
}

#[test]
fn client_can_repeat_what_failed_in_the_page() {
    let script = format!(
        "{COVER} new EventSource('/events').onmessage = () => {{
    addEventListener('error', ({{ message }}) => cover(message));
    addEventListener('load-orders', () => {{ throw new Error('orders is not a list'); }});
    dispatchEvent(new Event('load-orders'));
  }};"
    );
    let (fact, unproven) = after(&script, "run", CLIENT, MODULE);
    assert_eq!(fact["follow"], "broken", "{unproven}");
    let reason = fact["reason"].as_str().expect("reason");
    assert!(reason.contains("orders is not a list"), "{reason}");
}
