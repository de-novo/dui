//! What a page that leaves its document tells whoever follows it.
use super::{Server, live::Page};

/// The page runs `opening` at once and every message of the server as a script.
fn follow(opening: &str) -> Page {
    let page = format!(
        "<!doctype html><p>first</p><script>{opening};
      new EventSource('/events').onmessage = ({{ data }}) => {{ (0, eval)(data); }};</script>"
    );
    Page::follow(Server::new(&page, &[]), &[])
}

/// `address` is what the page asks for, below the origin. A reload names none.
#[track_caller]
fn asks_for_a_document(script: &str, address: Option<&str>) {
    let page = follow("");
    page.opened();
    page.server.send(script);
    let fact = page.expect("reload");
    let url = address.map(|path| format!("http://{}{path}", page.server.address));
    assert_eq!(
        fact.get("url").map(|url| url.as_str().expect("address")),
        url.as_deref()
    );
}

#[test]
fn href_asks_for_a_document() {
    asks_for_a_document("location.href = '/next?a=1#part'", Some("/next?a=1#part"));
}

#[test]
fn assign_asks_for_a_document() {
    asks_for_a_document("location.assign('next')", Some("/next"));
}

#[test]
fn replace_asks_for_a_document() {
    asks_for_a_document("location.replace('/next')", Some("/next"));
}

#[test]
fn search_asks_for_a_document() {
    asks_for_a_document("location.search = '?a=1'", Some("/?a=1"));
}

#[test]
fn reload_asks_for_the_same_document() {
    asks_for_a_document("location.reload()", None);
}

#[test]
fn own_address_asks_for_the_same_document() {
    asks_for_a_document("location.href = location.href", None);
}

#[test]
fn fragment_and_history_stay_in_the_document() {
    let page = follow("");
    page.opened();
    page.server
        .send("location.hash = 'part'; history.pushState(null, '', '/other')");
    page.expect("unchanged");
}

#[test]
fn page_that_sends_its_reader_on_is_never_shown_but_one_that_reloads_itself_is() {
    let sent = follow("location.replace('/sign-in')");
    let fact = sent.expect("reload");
    assert_eq!(
        fact["url"],
        format!("http://{}/sign-in", sent.server.address)
    );
    follow("location.reload()").opened();
}
