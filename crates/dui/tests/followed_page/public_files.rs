//! An application that draws nothing until it has read a file which its project ships as it is,
//! such as its translations.

use super::developer_server::{Server, Viewer, is_current};

/// Listens to the server, but takes nothing in. It shows its words, and then asks its backend.
const SCRIPT: &str = "new EventSource('/events').onmessage = () => {};
const words = await (await fetch('/locales/en/common.json?v=unknown')).json();
document.querySelector('main').textContent = `${document.title}: ${words.loading}`;
document.querySelector('main').append(await (await fetch('/api/notes')).text());";
const WORDS: &str = "public/locales/en/common.json";

fn page(title: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{title}</title></head><body>
<a href=\"/about.html\"></a><main></main><script type=\"module\" src=\"/main.js\"></script>
</body></html>"
    )
}

#[test]
fn a_page_that_waits_for_its_translations_is_drawn_and_follows_them() {
    let server = Server::default();
    let (home, about) = (page("Home"), page("About"));
    server.give("/", Some(home.clone()));
    server.give("/about.html", Some(about.clone()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    let files = [
        ("index.html", home.as_str()),
        ("about.html", about.as_str()),
        ("main.js", SCRIPT),
        (WORDS, r#"{"loading": "Loading notes"}"#),
    ];
    let viewer = Viewer::over(&server, &files);
    let cards = viewer.until_all("both pages show", |card| card.condition != "loading");
    assert_eq!(cards.len(), 2, "{cards:?}");
    for (screen, title) in [("route:/", "Home"), ("route:/about.html", "About")] {
        let card = &cards[screen];
        assert!(is_current(card), "{screen}: {card:?}");
        let picture = viewer.picture(card);
        assert!(picture.contains(&format!("{title}: Loading notes")));
    }

    // The next look at the screens finds the new translation.
    server.wait_for_the_open_page();
    viewer.save_file(WORDS, r#"{"loading": "One moment"}"#);
    server.tell("something");
    viewer.until_all("the new words show on the other page", |card| {
        is_current(card) && {
            let picture = viewer.picture(card);
            picture.contains("About: One moment") || picture.contains("Home: ")
        }
    });
    assert_eq!(server.questions("/locales/en/common.json?v=unknown"), 0);
    assert_eq!(server.questions("/api/notes"), 0);
}

#[test]
fn a_page_that_fails_before_it_draws_names_its_error() {
    let server = Server::default();
    for script in [
        "throw new Error('no notes');",
        "setTimeout(() => { throw new Error('no notes'); });",
        "fetch('/words.json').then(() => { throw new Error('no notes'); });",
    ] {
        let home = page("Home");
        server.give("/", Some(home.clone()));
        server.give("/main.js", Some(script.to_owned()));
        let files = [
            ("index.html", home.as_str()),
            ("main.js", script),
            ("public/words.json", "{}"),
        ];
        let viewer = Viewer::over(&server, &files);
        let card = viewer.until("the page ended", |card| card.condition != "loading");
        assert_eq!(card.condition, "failed", "{script}: {card:?}");
        assert!(card.reason.contains("no notes"), "{script}: {card:?}");
    }
}
