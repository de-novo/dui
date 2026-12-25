//! Not for main: is a save lost, or is the picture the same?
use super::developer_server::{Server, Viewer, is_current};
use std::{thread, time::Duration};

fn script(after: &str) -> String {
    format!(
        "new EventSource('/events').onmessage = ({{ data }}) =>
  data === 'saved' ? location.reload() : import(data);
const note = document.createElement('p');
note.textContent = 'three notes';
document.querySelector('main').append(note);
{after};"
    )
}

fn differs(a: &serde_json::Value, b: &serde_json::Value, at: &str, found: &mut Vec<String>) {
    match (a, b) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for (key, value) in a {
                differs(value, b.get(key).unwrap_or(&serde_json::Value::Null), &format!("{at}/{key}"), found);
            }
        }
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            for (key, (a, b)) in a.iter().zip(b).enumerate() {
                differs(a, b, &format!("{at}/{key}"), found);
            }
        }
        _ if a != b => found.push(at.to_owned()),
        _ => {}
    }
}

fn once(late: bool, name: &str) {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script(""));
    let first = viewer.until("the page opens", is_current);
    let before = viewer.picture(&first);
    if late {
        server.wait_for_the_open_page();
    }
    server.give("/part.js", Some(String::new()));
    server.save(Some(script("import('/part.js').catch(() => {})")));
    thread::sleep(Duration::from_secs(12));
    let now = viewer.card();
    let after = viewer.picture(&now);
    let mut found = Vec::new();
    let read = |text: &str| serde_json::from_str(text).expect("model");
    differs(&read(&before), &read(&after), "", &mut found);
    println!(
        "PROOF {name} late={late} {:?} -> {:?} {} part asked {} openings {} differs {found:?}",
        first.picture, now.picture, now.condition, server.questions("/part.js"), server.openings()
    );
}

#[test]
fn proof() {
    thread::scope(|scope| {
        for turn in 0..4 {
            for late in [false, true] {
                scope.spawn(move || once(late, &format!("turn {turn}")));
            }
        }
    });
}
