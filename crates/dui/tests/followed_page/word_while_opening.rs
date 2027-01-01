//! What a page measures that hears of a save while it opens once more to stay open. It ends with
//! the sizes of the saved file.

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
new EventSource('/events').onmessage = async ({ data }) => {
  await words[data]();
  await import('/heard.js');
};
await load();
await import('/gate.js');
const wide = (what) => Math.round(all(what).getBoundingClientRect().width);
all('main').textContent = `Box ${wide('.box')} picture ${wide('img')} font ${wide('b')};`;";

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
    /// The last one is 114 only in the font of the page.
    first: [u32; 3],
    last: [u32; 3],
}

/// Opens the page, makes the change and says `word` while it opens to stay open.
fn spoken_to(word: &str, change: impl FnOnce(&Server, &Viewer)) -> Spoken {
    let spoken = spoken_over(true, &sheet(200), word, change);
    assert_eq!(spoken.first, [200, 60, 114]);
    spoken
}

/// The same, where the project can have no file for the picture.
fn spoken_over(
    has_file: bool,
    sheet: &str,
    word: &str,
    change: impl FnOnce(&Server, &Viewer),
) -> Spoken {
    let server = Server::default();
    let drawing = drawing(60);
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/heard.js", Some(String::new()));
    server.give(GATE, Some(String::new()));
    server.give(PICTURE, Some(drawing.clone()));
    server.give(SHEET, Some(sheet.to_owned()));
    server.give_bytes(
        FONT,
        font("fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf"),
    );
    server.set_gate(Some(GATE));
    let mut files = vec![
        ("index.html", PAGE),
        ("main.js", SCRIPT),
        ("site.css", sheet),
    ];
    if sheet.contains("@font-face") {
        files.push((".next/dev/static/site.css", sheet));
    }
    if has_file {
        files.push(("shelf.svg", drawing.as_str()));
    }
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
    let card = viewer.until("the page shows", is_current);
    let shown = viewer.picture(&card);
    let last = widths(&shown).unwrap_or_else(|| panic!("a size is missing: {shown}"));
    Spoken { first, last }
}

#[test]
fn a_saved_stylesheet_gives_the_new_sizes() {
    let Spoken { first, last } = spoken_to("sheet", |server, viewer| {
        server.give(SHEET, Some(sheet(280)));
        viewer.save_file("site.css", &sheet(280));
    });
    assert_eq!(last, [280, first[1], first[2]]);
}

#[test]
fn a_saved_picture_gives_the_new_sizes() {
    let Spoken { first, last } = spoken_to("picture", |server, viewer| {
        server.give(PICTURE, Some(drawing(90)));
        viewer.save_file("shelf.svg", &drawing(90));
    });
    assert_eq!(last, [first[0], 90, first[2]]);
}

#[test]
fn a_saved_font_gives_the_new_sizes() {
    let Spoken { first, last } = spoken_to("font", |server, _| {
        server.give_bytes(FONT, font("fonts/RobotoMono.ttf"));
    });
    assert_eq!(last[..2], first[..2]);
    // Every letter of that font is 24 wide.
    assert_eq!(last[2], 120);
}

/// No layout of a running page knows the size of a picture that only the server has.
#[test]
fn another_picture_that_is_no_file_of_the_project_gives_the_new_sizes() {
    let Spoken { first, last } = spoken_over(false, &sheet(200), "picture", |server, _| {
        server.give(PICTURE, Some(drawing(90)));
    });
    assert_eq!(first, [200, 60, 114]);
    assert_eq!(last, [200, 90, 114]);
}

/// The build writes the font of a stylesheet that the page has already loaded.
#[test]
fn a_font_that_comes_for_the_stylesheet_gives_the_new_sizes() {
    let sheet = "@font-face { font-family: Late; src: url(late.ttf) }
                 .box { width: max-content; font: 40px Late, serif }
                 .box::before { content: 'Shelf' }";
    let Spoken { first, last } = spoken_over(true, sheet, "sheet", |_, viewer| {
        let late = font("fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf");
        viewer.save_bytes(".next/dev/static/late.ttf", &late);
    });
    assert_ne!(first[0], 114);
    assert_eq!(last, [114, first[1], first[2]]);
}
