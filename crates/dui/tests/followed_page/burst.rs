//! Saves that arrive while the open page is still applying the preceding save.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::wait_until,
};

#[test]
fn queued_saves_show_at_most_the_in_flight_picture_then_the_latest() {
    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
const main = document.querySelector('main');
const start = Date.now();
const seen = [];
main.textContent = 'ready';
globalThis.applySave = n => {
  seen.push(n);
  if (n === 2) main.style.color = '#123456';
  main.textContent = 'saves ' + seen.join(',') + ' clock ' + (Date.now() - start);
};
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    let initial = viewer.until("the page opens", is_current);
    let mut previous = "/save.js?1".to_owned();
    server.hold(&[&previous]);
    server.update(&previous, "applySave(1);");

    // A request acknowledges delivery. Queue the next event before allowing
    // this module to finish, including a final event with no DOM change.
    let mut pictures = std::collections::BTreeSet::new();
    let mut intermediate = None;
    for n in 2..=21 {
        let path = format!("/save.js?{n}");
        let script = if n == 21 {
            String::new()
        } else {
            format!("applySave({n});")
        };
        server.give(&path, Some(script));
        server.hold(&[&path]);
        server.tell(&path);
        let card = viewer.card();
        if card.picture != initial.picture && pictures.insert(card.picture) {
            intermediate = Some(viewer.picture(&card));
        }
        server.release(&previous);
        wait_until(&path, || server.questions(&path) > 0);
        previous = path;
    }
    server.release(&previous);
    let latest = viewer.until("all saves in order", |card| {
        is_current(card)
            && viewer
                .picture(card)
                .contains("saves 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20 clock 0")
    });
    let model = viewer.picture(&latest);
    assert!(model.contains(r#""color":"rgb(18, 52, 86)""#), "{model}");
    pictures.insert(latest.picture);
    assert!(pictures.len() <= 2, "{pictures:?}");
    if let Some(earlier) = intermediate {
        assert!(
            earlier.contains("saves 1 clock 0"),
            "a queued save was published"
        );
    }
}

#[test]
fn a_worker_hears_the_save_already_queued_when_it_needs_a_fresh_page() {
    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
document.querySelector('main').textContent = 'ready';
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    let opened = server.openings();
    let first = "/large-update.js";
    let last = "/last-update.js";
    server.hold(&[first]);
    // Reserve backing storage without touching the pages. This fills over
    // three quarters of the worker's remaining room below its 384 MiB cap.
    server.update(
        first,
        "globalThis.held = new ArrayBuffer(292 * 1024 * 1024);
         document.querySelector('main').textContent = 'first save';",
    );
    server.give(
        last,
        Some("document.querySelector('main').textContent = 'last save';".to_owned()),
    );
    server.tell(last);
    server.release(first);
    wait_until("the worker renews under memory pressure", || {
        server.openings() > opened
    });
    assert_eq!(
        server.questions(last),
        1,
        "an event cannot be replayed by reopening"
    );
}

#[test]
fn a_delivered_save_loses_a_module_then_recovers_with_new_content() {
    use super::developer_server::next;

    const PART: &str = "/interrupted.js";
    struct Held<'a>(&'a Server);
    impl Drop for Held<'_> {
        fn drop(&mut self) {
            self.0.release(PART);
        }
    }

    let script = |text: &str| {
        format!(
            "new EventSource('/events').onmessage = () => location.reload();
             document.querySelector('main').textContent = '{text}';"
        )
    };
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("original notes"));
    let good = viewer.until("original page opens", is_current);
    assert!(viewer.picture(&good).contains("original notes"));
    server.wait_for_the_open_page();

    server.give(PART, Some(String::new()));
    server.hold(&[PART]);
    let held = Held(&server);
    let before = server.questions(PART);
    server.save(Some(format!(
        "import '{PART}';\n{}",
        script("unfinished notes")
    )));
    wait_until("saved page requests its dependency", || {
        server.questions(PART) > before
    });
    server.give(PART, None);
    drop(held);

    let failed = viewer.until("dependency fails", |card| card.condition == "failed");
    assert!(failed.reason.contains(PART), "{failed:?}");
    assert_eq!(failed.picture, good.picture);
    assert!(viewer.picture(&failed).contains("original notes"));

    server.give(PART, Some(String::new()));
    server.save(Some(format!(
        "import '{PART}';\n{}",
        script("recovered notes")
    )));
    let recovered = next(&viewer, "repair becomes current", &failed);
    let picture = viewer.picture(&recovered);
    assert!(picture.contains("recovered notes"));
    assert!(!picture.contains("unfinished notes"));
}
