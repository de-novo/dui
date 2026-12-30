//! What a page measures that hears its server while it opens once more to stay open. It is told the
//! sizes of the run before it for as long as nothing changed that they come from.

use super::{
    developer_server::{PATIENCE, Server, Viewer, is_current},
    routes::wait_until,
};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const GATE: &str = "/gate.js";
const PICTURE: &str = "/shelf.svg";
const FONT: &str = "/shelf.ttf";
const SHEET: &str = "/site.css";
const NOTHING: &str = "nothing";
const PAGE: &str = "<!doctype html><html><head><title>Shelf</title>\
                    <style>b { font: 40px Shelf }</style>\
                    <link rel=\"stylesheet\" href=\"/site.css\"></head><body><main></main>\
                    <div class=\"box\"></div><p><img alt=\"\" src=\"/shelf.svg\"></p><p><b>Shelf</b></p>\
                    <script type=\"module\" src=\"/main.js\"></script></body></html>";
/// Every word is taken in before the page goes on, which `/heard.js` tells the test. It asks for
/// the sizes only then, all in one document. One that it does not know stands there as NaN.
const SCRIPT: &str = "const all = (what) => document.querySelector(what);
const load = async () => document.fonts.add(await new FontFace('Shelf', 'url(/shelf.ttf)').load());
const words = {
  nothing() {},
  sheet: () => new Promise((done) => {
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = '/site.css';
    link.onload = done;
    all('link').replaceWith(link);
  }),
  picture: () => new Promise((done) => {
    const img = document.createElement('img');
    img.alt = '';
    img.onload = done;
    img.src = '/shelf.svg';
    all('img').replaceWith(img);
  }),
  async font() {
    document.fonts.clear();
    await load();
  },
};
let heard = '';
new EventSource('/events').onmessage = async ({ data }) => {
  await words[data]();
  heard = ' after a word';
  await import('/heard.js');
};
await load();
await import('/gate.js');
const wide = (what) => Math.round(all(what).getBoundingClientRect().width);
all('main').textContent = `Box ${wide('.box')} picture ${wide('img')} font ${wide('b')};${heard}`;";

fn drawing(width: u32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"20\"><rect width=\"{width}\" height=\"20\"/></svg>"
    )
}

fn sheet(width: u32) -> String {
    format!(".box {{ width: {width}px; height: 20px }}")
}

fn font(name: &str) -> Vec<u8> {
    let viewer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/render-gpui");
    fs::read(viewer.join(name)).expect("a font")
}

/// The widths of the box, the picture and the text.
fn widths(shown: &str) -> Option<[u32; 3]> {
    let (_, rest) = shown.split_once("Box ")?;
    let (row, _) = rest.split_once(';')?;
    let row = row.replace("picture ", "").replace("font ", "");
    let widths: Vec<_> = row
        .split(' ')
        .map_while(|width| width.parse().ok())
        .collect();
    widths.try_into().ok()
}

/// What a word during the opening led to.
struct Spoken {
    first: [u32; 3],
    last: [u32; 3],
    /// The documents that were laid out for the last picture, to answer what the page measured
    /// after the word. Only a page that stayed open has them.
    laid_out: Option<u64>,
}

/// Opens the page, makes the change and says `word` while it opens to stay open.
fn spoken_to(word: &str, change: impl FnOnce(&Server, &Viewer)) -> Spoken {
    let server = Server::default();
    let (drawing, sheet) = (drawing(60), sheet(200));
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/heard.js", Some(String::new()));
    server.give(GATE, Some(String::new()));
    server.give(PICTURE, Some(drawing.clone()));
    server.give(SHEET, Some(sheet.clone()));
    server.give_bytes(
        FONT,
        font("fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf"),
    );
    server.set_gate(Some(GATE));
    let files = [
        ("index.html", PAGE),
        ("main.js", SCRIPT),
        ("site.css", &sheet),
        ("shelf.svg", &drawing),
    ];
    let viewer = Viewer::over(&server, &files);
    let started = Instant::now();
    let mut passed = 0;
    let first = loop {
        assert!(
            started.elapsed() < PATIENCE,
            "no size: {}",
            server.gate_report()
        );
        let card = viewer.card();
        if let Some(widths) = card.picture.and_then(|_| widths(&viewer.picture(&card))) {
            break widths;
        }
        if server.arrived() > passed {
            server.let_one_through();
            passed += 1;
        }
        thread::sleep(Duration::from_millis(20));
    };
    wait_until("the page that stays open waits", || {
        server.arrived() > passed
    });
    change(&server, &viewer);
    let heard = server.worker_requests("/heard.js");
    server.tell(word);
    wait_until("it heard the word", || {
        server.worker_requests("/heard.js") > heard
    });
    server.set_gate(None);
    server.wait_for_the_open_page();
    let card = viewer.until("the page shows", |card| {
        is_current(card)
            && card.picture.is_some()
            // Without a change it stays the page that heard the word.
            && (word != NOTHING || viewer.picture(card).contains("after a word"))
    });
    let shown = viewer.picture(&card);
    let last = widths(&shown).unwrap_or_else(|| panic!("a size is missing: {shown}"));
    let worker = &viewer.live()["screens"][0]["picture"]["times"]["worker"];
    let count = || worker["layouts"]["count"].as_u64().unwrap_or(0);
    let laid_out = worker.is_object().then(count);
    println!("{word}: {laid_out:?} layouts, {last:?}");
    Spoken {
        first,
        last,
        laid_out,
    }
}

#[test]
fn a_word_that_changes_nothing_leaves_the_page_its_sizes() {
    let Spoken {
        first,
        last,
        laid_out,
    } = spoken_to(NOTHING, |_, _| {});
    // The last one is 114 only in the font of the page.
    assert_eq!(first, [200, 60, 114]);
    assert_eq!(last, first);
    // One layout can take longer than all of a word may take, and then a size is missing.
    assert_eq!(laid_out, Some(0), "it was told no size of the run before");
}

#[test]
fn a_saved_stylesheet_gives_the_new_sizes() {
    let Spoken { first, last, .. } = spoken_to("sheet", |server, viewer| {
        server.give(SHEET, Some(sheet(280)));
        viewer.save_file("site.css", &sheet(280));
    });
    assert_eq!(last, [280, first[1], first[2]]);
}

#[test]
fn a_saved_picture_gives_the_new_sizes() {
    let Spoken { first, last, .. } = spoken_to("picture", |server, viewer| {
        server.give(PICTURE, Some(drawing(90)));
        viewer.save_file("shelf.svg", &drawing(90));
    });
    assert_eq!(last, [first[0], 90, first[2]]);
}

#[test]
fn a_saved_font_gives_the_new_sizes() {
    let Spoken { first, last, .. } = spoken_to("font", |server, _| {
        server.give_bytes(FONT, font("fonts/RobotoMono.ttf"));
    });
    assert_eq!(last[..2], first[..2]);
    // Every letter of that font is 24 wide.
    assert_eq!(last[2], 120);
}
