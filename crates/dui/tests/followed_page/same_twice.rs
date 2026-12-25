//! A page that did not change is the same model each time it is opened.

use super::developer_server::{Server, Viewer};

#[test]
fn the_same_page_loaded_twice_gives_the_same_model() {
    let server = Server::default();
    let script = "const note = document.createElement('p');
note.textContent = 'three notes';
document.querySelector('main').append(note);";
    let viewer = Viewer::open(&server, script);
    let origin = server.start();
    let [first, second] = [(); 2].map(|()| viewer.expanded(&origin));
    assert!(first.to_string().contains("three notes"));
    assert_eq!(first, second);
    let root = &first["executedDocument"]["servedRoot"];
    assert_eq!(root.as_str(), Some(format!("{origin}/").as_str()));
}
