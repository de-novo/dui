//! A screen that is not open gets its picture for another stylesheet without a run of its scripts.

use super::{
    developer_server::{Server, Viewer, is_current},
    request_ids::{DOCUMENT, OTHER, SCRIPT, look, open_with_document},
    routes::wait_until,
};

const SHEET: &str = "/a.css";

fn sheet(color: &str, width: u32) -> Option<String> {
    Some(format!("#box{{width:{width}px;height:30px;color:{color}}}"))
}

/// The first change leaves the size that the page measured. That says nothing about the next one,
/// which the page would have begun with.
#[test]
fn a_later_stylesheet_with_another_size_runs_the_page_again() {
    let server = Server::default();
    server.give(SHEET, sheet("red", 90));
    let document = format!(
        "<!doctype html><html><head><title>Notes</title><link rel=\"stylesheet\" href=\"{SHEET}\"></head>\
         <body><div id=\"box\">box</div><p></p><script type=\"module\" src=\"{SCRIPT}\"></script></body></html>"
    );
    let script = "const { width } = document.querySelector('#box').getBoundingClientRect();
document.querySelector('p').textContent = `measured ${width} wide`;";
    let viewer = open_with_document(&server, document, script);
    let card = || viewer.cards()[OTHER].clone();
    let shows = |viewer: &Viewer, text: &str| {
        let card = card();
        is_current(&card) && viewer.picture(&card).contains(text)
    };
    assert!(shows(&viewer, "measured 90 wide"));

    let (runs, before) = (server.worker_requests(SCRIPT), card().picture);
    server.give(SHEET, sheet("blue", 90));
    look(&server, &viewer, 1);
    wait_until("the other color shows", || card().picture != before);
    assert!(shows(&viewer, "measured 90 wide"));
    assert_eq!(
        server.worker_requests(SCRIPT),
        runs,
        "no script runs for it"
    );

    server.give(SHEET, sheet("blue", 120));
    look(&server, &viewer, 2);
    wait_until("the page measures the other width", || {
        shows(&viewer, "measured 120 wide")
    });
    assert_eq!(card().condition, "current");
}
