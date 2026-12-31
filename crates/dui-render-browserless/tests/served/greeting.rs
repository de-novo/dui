//! What a server says to a page that has just connected is part of the page that a browser shows: a
//! framework can wait for it before it takes the page over.
use super::{
    File, Server, Value, execute, json,
    live::{Page, result},
};

/// Takes the page over after the last word of the greeting. Its effect asks the backend.
const TAKES_OVER: &str = r#"<!doctype html><main><p>from the server</p><button>0</button></main>
<script>
  const button = document.querySelector("button");
  new EventSource("/events").onmessage = ({ data }) => {
    if (data !== "last") return;
    button.onclick = () => { button.textContent = "clicked"; };
    document.querySelector("p").textContent = "drawn in an effect";
    fetch("/api/notes");
  };
</script>"#;

fn greeting(page: &str, words: &[&str]) -> Server {
    let server = Server::new(page, &[] as &[File<'_>]);
    server.greet(words);
    server
}

fn html(report: &Value) -> &str {
    report["html"].as_str().expect("html")
}

#[test]
fn a_page_that_its_server_starts_is_drawn_after_that() {
    let (report, asked) = execute(&greeting(TAKES_OVER, &["first", "last"]), None);
    assert!(html(&report).contains("<p>drawn in an effect</p>"));
    assert_eq!(asked, ["/", "/events"], "the page's own request went out");
    let pending = &report["network"]["pending"][0]["url"];
    assert!(
        pending
            .as_str()
            .is_some_and(|url| url.ends_with("/api/notes"))
    );
}

#[test]
fn a_page_that_stays_open_begins_after_the_greeting() {
    let page = Page::follow(greeting(TAKES_OVER, &["last"]), &[]);
    let mut words = Vec::new();
    let opened = loop {
        let word = page.word();
        words.push(word["follow"].as_str().expect("word").to_owned());
        if word["result"].is_string() {
            break word;
        }
    };
    assert!(html(&result(&opened)).contains("<p>drawn in an effect</p>"));
    // Each receipt is followed by "heard" before the result, which is current then.
    let place = |name| words.iter().rposition(|word| word == name);
    assert!(place("queued") < place("heard"), "{words:?}");
    assert_eq!(page.word()["follow"], "listens");
}

#[test]
fn a_server_that_never_stops_talking_does_not_keep_the_page_away() {
    // Every connection is greeted, so every word is answered with a new one.
    let server = greeting(
        r#"<!doctype html><p></p><script>
              const connect = () => {
                const stream = new EventSource("/events");
                stream.onmessage = () => { stream.close(); connect(); };
                document.querySelector("p").textContent += "x";
              };
              connect();
            </script>"#,
        &["again"],
    );
    Page::follow(server, &[]).expect("opened");
}

/// The page takes in a save that comes while it opens, or is opened again for it.
#[test]
fn a_save_while_the_page_opens_is_not_lost() {
    let page = |take: &str| {
        format!(
            r#"<!doctype html><p>old</p><script>
              new EventSource("/events").onmessage = () => {{ {take} }};
            </script>"#
        )
    };
    let takes = page("document.querySelector('p').textContent = 'new';");
    let (report, _) = execute(&greeting(&takes, &["save"]), None);
    assert!(html(&report).contains("<p>new</p>"));
    let reloads = greeting(&page("location.reload();"), &["save"]);
    let page = Page::follow(reloads, &[]);
    assert_eq!(page.expect("reload").get("url"), None);
}

#[test]
fn a_page_whose_server_says_nothing_opens_as_well() {
    let silent = greeting(TAKES_OVER, &[]);
    let (report, _) = execute(&silent, None);
    assert!(html(&report).contains("<p>from the server</p>"));
    assert_eq!(report["network"]["pending"], json!([]));
}
