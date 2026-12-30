//! A list that its page scrolls to the end while it opens, beside a running server.

use super::developer_server::{Server, Viewer, is_current};
use serde_json::Value;

const SCRIPT: &str = r#"
const list = document.createElement('div');
// Whether an `auto` list shows a classic scroll bar is not proven, and its size with it.
list.style.cssText =
  'position:relative;width:300px;height:200px;overflow:auto;scrollbar-width:none';
document.querySelector('main').appendChild(list);
for (let at = 0; at < 10; at++) {
  const row = document.createElement('div');
  // A page on which nothing can be seen gets no picture.
  row.style.cssText = 'height:60px;background:#dddddd';
  list.appendChild(row);
}
list.scrollTo({ top: list.scrollHeight, behavior: 'instant' });
"#;
const PAGE: &str = "<!doctype html><html><head><title>List</title></head><body><main></main>\
    <script type=\"module\" src=\"/main.js\"></script></body></html>";

/// The places that the model in `picture` starts its scrolled boxes at.
fn places(picture: &str) -> Vec<Value> {
    fn collect(value: &Value, out: &mut Vec<Value>) {
        if value["property"] == "initialScrollOffsetY" {
            out.push(value["value"]["value"].clone());
        }
        match value {
            Value::Array(items) => items.iter().for_each(|item| collect(item, out)),
            Value::Object(fields) => fields.values().for_each(|field| collect(field, out)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let mut out = Vec::new();
    collect(&serde_json::from_str(picture).expect("model"), &mut out);
    out
}

#[test]
fn a_followed_page_opens_with_its_list_where_the_page_scrolled_it() {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    let viewer = Viewer::over(&server, &[("index.html", PAGE), ("main.js", SCRIPT)]);
    viewer.until("the page opens", |card| {
        is_current(card) && places(&viewer.picture(card)) == [400]
    });
}
