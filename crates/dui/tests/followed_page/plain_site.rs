//! The cards of a site of plain HTML files, which a server gives as they are.

use super::developer_server::{Server, Viewer, is_current, next};

const SCRIPT: &str = "const note = document.createElement('p');
note.textContent = `note of ${document.title}`;
document.querySelector('main')?.append(note);";
const NEXT: &str = "document.querySelector('main')?.append('a later note');";

/// A page with its own text beside the place that the script fills.
fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{title}</title></head><body>
<nav><a href=\"/about.html\">About</a><a href=\"/deep/\">Deep</a>
<a href=\"/classic.html\">Classic</a><a href=\"/words.html\">Words</a></nav>{body}</body></html>"
    )
}

#[test]
fn every_page_of_a_plain_site_is_followed() {
    let module = "<main></main><script type=\"module\" src=\"/main.js\"></script>";
    let classic = "<main></main><script src=\"/main.js\"></script>";
    let pages = [
        ("index.html", "/", page("Home", module)),
        ("about.html", "/about.html", page("About us", module)),
        ("deep/index.html", "/deep/", page("Deep down", module)),
        ("classic.html", "/classic.html", page("Classic", classic)),
        (
            "words.html",
            "/words.html",
            page("Words", "<p>words only</p>"),
        ),
    ];
    let server = Server::default();
    server.give("/main.js", Some(SCRIPT.to_owned()));
    let mut files = vec![("main.js", SCRIPT)];
    for (file, address, text) in &pages {
        server.give(address, Some(text.clone()));
        files.push((file, text));
    }
    let viewer = Viewer::over(&server, &files);
    let cards = viewer.until_all("all pages show", |card| card.condition != "loading");
    assert_eq!(cards.len(), pages.len(), "{cards:?}");
    for (_, address, text) in &pages {
        let card = &cards[&format!("route:{address}")];
        assert!(is_current(card), "{address}: {card:?}");
        let title = text.split(['<', '>']).nth(8).expect("title");
        let shown = if *address == "/words.html" {
            "words only".to_owned()
        } else {
            format!("note of {title}")
        };
        assert!(viewer.picture(card).contains(&shown), "{address}: {shown}");
    }

    // One save of the script that they share.
    server.give("/main.js", Some(NEXT.to_owned()));
    let cards = viewer.until_all("all pages show the save", |card| {
        is_current(card) && {
            let picture = viewer.picture(card);
            picture.contains("a later note") || picture.contains("words only")
        }
    });
    assert_eq!(cards.len(), pages.len());
}

#[test]
fn a_page_without_a_sheet_measures_its_inline_box_on_load_and_reload() {
    let server = Server::default();
    let script = r#"
new EventSource('/events').onmessage = () => location.reload();
const box = document.createElement('div');
document.querySelector('main').appendChild(box);
box.style.width = '160px';
box.style.height = '24px';
box.textContent = 'Measured width ' + box.getBoundingClientRect().width;
"#;
    let page = "<!doctype html><html><head><title>Size</title></head><body><main></main>\
        <script type=\"module\" src=\"/main.js\"></script></body></html>";
    server.give("/", Some(page.into()));
    server.give("/main.js", Some(script.into()));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", script)]);
    let first = viewer.until("initial measurement", is_current);
    let initial = viewer.picture(&first);
    assert!(initial.contains("Measured width 160"), "{initial}");
    server.wait_for_the_open_page();
    server.save(Some(script.replace("160px", "240px")));
    let edited = next(&viewer, "changed box", &first);
    let shown = viewer.picture(&edited);
    assert!(shown.contains("Measured width 240"), "{shown}");
    assert!(!shown.contains("Measured width 160"));
}
