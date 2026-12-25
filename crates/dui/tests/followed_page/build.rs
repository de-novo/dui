//! The card of a page whose server tells it nothing, such as one of built files.

use super::developer_server::{Server, Viewer, is_current, next};
use std::{thread, time::Duration};

fn drawing(text: &str) -> String {
    format!(
        "const note = document.createElement('p');
note.textContent = '{text}';
document.querySelector('main').append(note);"
    )
}

#[test]
fn a_page_without_a_word_from_its_server_shows_the_next_build() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &drawing("three notes"));
    let first = viewer.until("the page opens", is_current);
    for _ in 0..25 {
        thread::sleep(Duration::from_millis(100));
        assert_eq!(viewer.card(), first, "the picture stays as it is");
    }
    assert_eq!(server.openings(), 0, "the page listens to nothing");

    server.give("/main.js", Some(drawing("four notes")));
    let second = next(&viewer, "the next build shows", &first);
    assert!(viewer.picture(&second).contains("four notes"));
}
