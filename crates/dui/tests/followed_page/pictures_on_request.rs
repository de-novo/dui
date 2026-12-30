//! Pictures that a development server makes when the page asks for them. Their address names no file
//! of the project, and only its query tells two of them apart.

use super::developer_server::{Card, Server, Viewer, is_current, next};
use serde_json::Value;

const PAGE: &str = r#"<!doctype html><html><head><title>Pictures</title></head><body><main></main>
<img alt="first" src="/_image?href=http%3A%2F%2Felsewhere.test%2Fa.png&amp;w=40">
<img alt="second" src="/_image?href=%2Fassets%2Fb.png&amp;w=40">
<script type="module" src="/main.js"></script></body></html>"#;
const FIRST: &str = "/_image?href=http%3A%2F%2Felsewhere.test%2Fa.png&w=40";
const SECOND: &str = "/_image?href=%2Fassets%2Fb.png&w=40";
const SCRIPT: &str = "new EventSource('/events').onmessage = () => location.reload();
document.querySelector('main').textContent = 'the page';";

fn drawing(color: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="{color}"/></svg>"#
    )
}

/// What the viewer draws for the two pictures of the card.
fn drawn(viewer: &Viewer, card: &Card) -> Vec<Option<String>> {
    fn collect(node: &Value, found: &mut Vec<Option<String>>) {
        match node {
            Value::Object(fields) => {
                if fields.get("tag").is_some_and(|tag| tag == "img") {
                    let asset = node.pointer("/props/assetSrc/value");
                    found.push(asset.and_then(Value::as_str).map(str::to_owned));
                }
                fields.values().for_each(|value| collect(value, found));
            }
            Value::Array(values) => values.iter().for_each(|value| collect(value, found)),
            _ => {}
        }
    }
    let model: Value = serde_json::from_str(&viewer.picture(card)).expect("model");
    let mut assets = Vec::new();
    collect(&model, &mut assets);
    let assets = assets.into_iter();
    assets
        .map(|asset| asset.map(|name| viewer.asset(&name)))
        .collect()
}

#[test]
fn a_picture_made_on_request_is_drawn_and_follows_a_save() {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give(FIRST, Some(drawing("red")));
    server.give(SECOND, Some(drawing("green")));
    let viewer = Viewer::over(&server, &[("index.html", PAGE), ("main.js", SCRIPT)]);
    let card = viewer.until("the page shows", is_current);
    let shown = [Some(drawing("red")), Some(drawing("green"))];
    assert_eq!(drawn(&viewer, &card), shown);
    // Where dui keeps the answers of the server is not for the page or its reader.
    let temporary = viewer.temporary();
    let temporary = temporary.to_str().expect("folder");
    assert!(!viewer.picture(&card).contains(temporary));

    server.give(FIRST, Some(drawing("blue")));
    server.save(Some(SCRIPT.to_owned()));
    let card = next(&viewer, "the saved picture shows", &card);
    let shown = [Some(drawing("blue")), Some(drawing("green"))];
    assert_eq!(drawn(&viewer, &card), shown);
}
