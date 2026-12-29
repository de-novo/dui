//! A page that asks its server about a change is not drawn before the answer, as long as that
//! comes in time.
use super::{
    Server, Value, json,
    live::{Page, result},
};

/// What the server sends on the stream runs as a script. An answer replaces the text.
const PAGE: &str = r#"<!doctype html><p>first</p><script>
  const show = (text) => { document.querySelector("p").textContent = text; };
  const live = new WebSocket("ws://" + location.host + "/live");
  live.onopen = () => live.send("open");
  live.onmessage = ({ data }) => show(data);
  new EventSource("/events").onmessage = ({ data }) => { (0, eval)(data); };
</script>"#;
const ASKS: &str = "show('half'); live.send('alone')";

/// The wait lasts as long as a slow computer needs to answer. Tests of an answer in time
/// must not depend on how fast that is.
const PATIENT: &str = "data:text/javascript,const wait=globalThis.setTimeout;\
    globalThis.setTimeout=(run,ms,...rest)=>wait(run,ms===150?20000:ms,...rest);";

fn open(page: &str, node: &[&str]) -> Page {
    let page = Page::launch(Server::new(page, &[]), json!({}), node, |_| Vec::new());
    page.expect("opened");
    // Its two connections can open in two steps.
    assert_eq!(page.server.said(), "open");
    page.server.send("live.send('ready')");
    assert_eq!(page.server.said(), "ready");
    page.server.send("show('ready')");
    while text(&page.next()) != "ready" {}
    page
}

fn patient() -> Page {
    open(PAGE, &["--import", PATIENT])
}

/// The text of the picture; nothing when there is no new one.
fn text(fact: &Value) -> String {
    if fact["follow"] == "unchanged" {
        return String::new();
    }
    assert_eq!(fact["follow"], "changed", "{fact}");
    let html = result(fact)["html"].as_str().expect("html").to_owned();
    let (_, rest) = html.split_once("<p>").expect("text");
    rest.split_once("</p>").expect("text").0.to_owned()
}

fn picture(page: &Page) -> (String, String) {
    let fact = page.next();
    let why = fact["heldFor"].as_str().expect("reason").to_owned();
    (text(&fact), why)
}

fn is(text: &str, why: &str) -> (String, String) {
    (text.to_owned(), why.to_owned())
}

#[test]
fn a_page_that_sends_nothing_is_drawn_at_once() {
    let page = patient();
    page.server.send("show('second')");
    let fact = page.next();
    assert_eq!(text(&fact), "second");
    assert_eq!(fact["heldFor"], "nothing-sent");
    assert_eq!(fact["heldMs"], 0);
}

#[test]
fn the_answer_of_the_server_is_in_the_only_picture_of_a_change() {
    let page = patient();
    page.server.send(ASKS);
    assert_eq!(page.server.said(), "alone");
    page.server.answer("whole");
    // The picture is as new as the answer in it.
    for word in ["queued", "heard", "queued", "heard"] {
        assert_eq!(page.word(), json!({"follow": word}));
    }
    assert_eq!(picture(&page), is("whole", "answered"));
    page.server.send("show('next')");
    assert_eq!(picture(&page), is("next", "nothing-sent"));
}

/// The page still loads something when the answer arrives.
#[test]
fn an_answer_before_the_page_is_at_rest_is_in_its_only_picture() {
    let page = patient();
    page.server.set("/slow.js", "held", "");
    page.server.send(&format!("{ASKS}; import('/slow.js')"));
    assert_eq!(page.server.said(), "alone");
    page.server.answer("whole");
    // Nothing of the change is at rest before this, and the answer is there by then.
    page.server.release("/slow.js");
    assert_eq!(picture(&page), is("whole", "answered"));
}

#[test]
fn a_save_during_the_wait_replaces_the_picture_that_was_kept_back() {
    let page = patient();
    page.server.send(ASKS);
    assert_eq!(page.server.said(), "alone");
    page.server.send("show('second')");
    assert_eq!(picture(&page), is("second", "answered"));
}

#[test]
fn a_change_without_an_answer_is_drawn_and_a_late_answer_draws_again() {
    let page = open(PAGE, &[]);
    page.server.send(ASKS);
    let fact = page.next();
    assert_eq!(text(&fact), "half");
    assert_eq!(fact["heldFor"], "no-answer");
    assert!(
        fact["heldMs"].as_f64().is_some_and(|ms| ms > 100.),
        "{fact}"
    );
    page.server.answer("whole");
    assert_eq!(picture(&page), is("whole", "nothing-sent"));
}

#[test]
fn a_page_that_is_never_answered_stops_waiting() {
    let page = open(PAGE, &[]);
    for (save, why) in ["no-answer", "no-answer", "never-answered", "never-answered"]
        .into_iter()
        .enumerate()
    {
        let shown = format!("save {save}");
        page.server
            .send(&format!("show('{shown}'); live.send('alone')"));
        assert_eq!(picture(&page), is(&shown, why));
    }
}

#[test]
fn a_page_and_a_server_without_end_are_drawn_all_the_same() {
    let page = patient();
    page.server.send(
        "live.onmessage = ({ data }) => { show(data); live.send('more'); }; \
         show('half'); live.send('more')",
    );
    for answer in 1..=8 {
        assert_eq!(page.server.said(), "more");
        page.server.answer(&format!("answer {answer}"));
    }
    assert_eq!(picture(&page), is("answer 8", "answers-without-end"));
}

#[test]
fn a_message_that_changes_nothing_waits_for_no_answer_and_draws_nothing() {
    let page = patient();
    page.server.send("live.send('alone')");
    let fact = page.next();
    assert_eq!(fact["follow"], "unchanged");
    assert_eq!(fact["heldMs"], 0);
}
