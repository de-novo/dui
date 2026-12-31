//! A development server builds the fonts of a page when it is asked for the page. That is after
//! `dui map`, so the saved run has no copy of them.

use super::{
    developer_server::{Card, PATIENCE, Server, Viewer, is_current, next},
    echoes::all_questions,
    routes::wait_until,
};
use std::{
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = "<!doctype html><html><head><title>Fonts</title><link rel=\"stylesheet\" href=\"/app.css\"></head>\
                    <body><main></main><script type=\"module\" src=\"/main.js\"></script></body></html>";
const SHEET: &str = "@font-face{font-family:\"Shop Sans\";src:url(./shop.ttf) format(\"truetype\")}\
                     #ruler{position:absolute;white-space:pre;font:100px \"Shop Sans\",serif}";
const SCRIPT: &str = "const ruler = document.createElement('span');
ruler.id = 'ruler';
ruler.textContent = 'AVA';
document.body.appendChild(ruler);
const width = Math.round(ruler.getBoundingClientRect().width);
document.querySelector('main').textContent = `measured ${width} wide`;
new EventSource('/events').onmessage = () => location.reload();";

const REGULAR: &[u8] = include_bytes!(
    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf"
);

/// The same font with letters that are twice as wide.
fn wide_font() -> Vec<u8> {
    wider_font(8)
}

/// The same font with letters that are wider by so many eighths: its em square has fewer units.
fn wider_font(eighths: u16) -> Vec<u8> {
    let mut font = REGULAR.to_vec();
    let entry = font.windows(4).position(|name| name == b"head");
    let entry = entry.expect("a head table") + 8;
    let head = <[u8; 4]>::try_from(&font[entry..entry + 4]).expect("an offset");
    let units = u32::from_be_bytes(head) as usize + 18;
    let em = u16::from_be_bytes([font[units], font[units + 1]]);
    let em = u32::from(em) * 8 / (8 + u32::from(eighths));
    let em = u16::try_from(em).expect("a smaller em square");
    font[units..units + 2].copy_from_slice(&em.to_be_bytes());
    font
}

/// `is_current` also takes a picture that a fresh load has yet to confirm.
fn is_confirmed(card: &Card) -> bool {
    card.condition == "current"
}

/// The width that the page measured, and the font file that its picture names.
fn drawn(viewer: &Viewer, card: &Card) -> (u32, Option<String>) {
    let picture = viewer.picture(card);
    // The text of the script can be in the picture as well.
    let mut texts = picture.split("measured ").skip(1);
    let width = texts.find_map(|text| text.split_once(" wide")?.0.parse().ok());
    let font = picture.find("asset-").map(|at| {
        let name = &picture[at..];
        name[..name.find('"').expect("a name")].to_owned()
    });
    (width.expect("a measured width"), font)
}

/// The next picture, which is to have the font `name`. The message tells what is there instead.
fn next_font(viewer: &Viewer, server: &Server, name: &str, last: &Card) -> Card {
    let started = Instant::now();
    loop {
        let card = viewer.card();
        if is_confirmed(&card) && card.picture != last.picture {
            return card;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "no picture with {name}: {card:?} is {:?}, after {last:?}; {} pages were opened, {:?} are there",
            card.picture.map(|_| drawn(viewer, &card)),
            server.openings(),
            server.pages(),
        );
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_font_that_is_built_after_the_map_is_measured_and_given_to_the_viewers() {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/app.css", Some(SHEET.to_owned()));
    let files = [
        ("index.html", PAGE),
        ("main.js", SCRIPT),
        ("main.ts", ""),
        (".next/dev/static/app.css", SHEET),
    ];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the page without its font", is_current);
    let (without, font) = drawn(&viewer, &first);
    assert_eq!(font, None);
    let saved = viewer.saved_run();

    let mut last = (first, without);
    for (name, content) in [("the font", REGULAR), ("the wide font", &wide_font())] {
        viewer.save_bytes(".next/dev/static/shop.ttf", content);
        server.wait_for_the_open_page();
        server.tell("built");
        let card = next_font(&viewer, &server, name, &last.0);
        let (width, font) = drawn(&viewer, &card);
        let font = font.expect("the picture names the font");
        assert!(
            viewer.asset_bytes(&font) == content,
            "another file as {font}"
        );
        assert_ne!(width, last.1, "the text has the width of another font");
        last = (card, width);
    }
    assert_eq!(viewer.saved_run(), saved, "the saved run is another one");
}

/// The page asks for the stylesheet once more before it listens, and gets the same one. Nobody
/// tells it of the font.
#[test]
fn a_font_that_is_built_while_the_page_opens_to_stay_open_is_shown() {
    let [without, with] = widths_beside_a_new_font(SCRIPT);
    assert_ne!(with, without, "the text has the width of another font");
}

#[test]
fn such_a_font_is_shown_on_a_page_that_measures_nothing() {
    let script = SCRIPT.replace("Math.round(ruler.getBoundingClientRect().width)", "0");
    assert_ne!(script, SCRIPT);
    assert_eq!(widths_beside_a_new_font(&script), [0, 0]);
}

/// The page measured itself before the font was there and does not do so again, whatever the server
/// says. Only a page that is loaded afresh has the size.
#[test]
fn a_font_that_comes_before_a_message_leaves_no_picture_with_the_size_of_the_font_before() {
    let script = SCRIPT.replace(
        "location.reload()",
        "document.body.append(` heard ${event.data}`)",
    );
    let script = script.replace("onmessage = ()", "onmessage = (event)");
    assert!(script.contains("onmessage = (event) => document.body.append("));
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.clone()));
    server.give("/app.css", Some(SHEET.to_owned()));
    let files = [
        ("index.html", PAGE),
        ("main.js", script.as_str()),
        ("main.ts", ""),
        (".next/dev/static/app.css", SHEET),
    ];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the page without its font", is_current);
    let (without, _) = drawn(&viewer, &first);
    server.wait_for_the_open_page();
    assert_at_rest(&server);

    viewer.save_bytes(FONT_FILE, REGULAR);
    server.tell("built");
    let mut seen = first.picture;
    let card = viewer.until("the page with the size of its font", |card| {
        if card.picture == seen {
            return false;
        }
        seen = card.picture;
        let (width, font) = drawn(&viewer, card);
        assert!(
            font.is_none() || width != without || !is_confirmed(card),
            "the new font with the size of the other one: {card:?}"
        );
        font.is_some() && width != without
    });
    assert_at_rest(&server);
    let last = viewer.card();
    assert_eq!(last.picture, card.picture, "the same picture");
    assert!(is_confirmed(&last), "{last:?}");
}

/// A save right after a picture comes while the page opens to stay open. What the server says then
/// reaches nobody.
#[test]
fn each_font_that_is_built_while_the_page_opens_to_stay_open_is_shown() {
    let server = Server::default();
    let (viewer, first) = held_before_it_listens(&server, SCRIPT);
    let mut last = (drawn(&viewer, &first).0, first);
    for (name, content) in [("the font", REGULAR), ("the wide font", &wide_font())] {
        viewer.save_bytes(FONT_FILE, content);
        server.tell("built");
        // The card says "opening" after a save until the page is open.
        let is_next = |card: &Card| card.picture != last.1.picture;
        let card = until_held(&viewer, &server, name, is_next);
        let (width, font) = drawn(&viewer, &card);
        let font = font.expect("the picture names the font");
        assert!(viewer.asset_bytes(&font) == content, "not {name}: {font}");
        assert_ne!(width, last.0, "the text has the width of another font");
        last = (width, card);
    }
    server.set_gate(None);
    assert_at_rest(&server);
    let card = viewer.until("the page is open", is_confirmed);
    assert_eq!(card.picture, last.1.picture, "the same picture");
}

const FONT_FILE: &str = ".next/dev/static/shop.ttf";
const GATE: &str = "/gate.js";

/// What the page with `script` measures before and after the font comes.
fn widths_beside_a_new_font(script: &str) -> [u32; 2] {
    let server = Server::default();
    let (viewer, first) = held_before_it_listens(&server, script);
    let (without, font) = drawn(&viewer, &first);
    assert_eq!(font, None);

    viewer.save_bytes(FONT_FILE, REGULAR);
    let before = server.worker_requests(GATE);
    server.set_gate(None);
    let card = next(&viewer, "the page with its font", &first);
    let (width, font) = drawn(&viewer, &card);
    let font = font.expect("the picture names the font");
    assert!(
        viewer.asset_bytes(&font) == REGULAR,
        "another file as {font}"
    );
    assert_at_rest(&server);
    assert_eq!(viewer.card(), card, "the same picture");
    assert!(is_confirmed(&card), "{card:?}");
    let runs = server.worker_requests(GATE) - before;
    // Executed without the size, with it, and once more to stay open. A page that asks for no size
    // is only drawn again.
    assert_eq!(runs, if width == 0 { 0 } else { 3 });
    [without, width]
}

/// The page with `script` and its first picture. It is held where it opens once more to stay open.
fn held_before_it_listens(server: &Server, script: &str) -> (Viewer, Card) {
    let script = format!("await import('{GATE}');\n{script}");
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.clone()));
    server.give("/app.css", Some(SHEET.to_owned()));
    server.give(GATE, Some(String::new()));
    server.give("/box.svg", Some(drawing(60)));
    server.set_gate(Some(GATE));
    let files = [
        ("index.html", PAGE),
        ("main.js", script.as_str()),
        ("main.ts", ""),
        ("public/box.svg", &drawing(60)),
        (".next/dev/static/app.css", SHEET),
    ];
    let viewer = Viewer::over(server, &files);
    let first = until_held(&viewer, server, "the first picture", is_current);
    (viewer, first)
}

/// The picture that is `wanted`. The page is held where it opens once more to stay open. It can be
/// executed more than once before it has the picture.
fn until_held(
    viewer: &Viewer,
    server: &Server,
    what: &str,
    wanted: impl Fn(&Card) -> bool,
) -> Card {
    let mut passed = server.let_through();
    let card = viewer.until(what, |card| {
        let is_wanted = wanted(card);
        if !is_wanted && server.arrived() > passed {
            server.let_one_through();
            passed += 1;
        }
        is_wanted
    });
    let started = Instant::now();
    while server.arrived() <= passed {
        assert!(
            started.elapsed() < PATIENCE,
            "after {what} no page opens to stay open: {:?}; {}",
            viewer.card(),
            server.gate_report()
        );
        thread::sleep(Duration::from_millis(20));
    }
    card
}

/// dui asks the server for nothing any more, so it opens no further page either.
fn assert_at_rest(server: &Server) {
    let rests = || {
        let before = all_questions(server);
        thread::sleep(Duration::from_secs(3));
        all_questions(server) == before
    };
    wait_until("dui asks for nothing any more", rests);
    assert!(rests(), "it stays like that");
}

#[test]
fn a_font_that_never_comes_opens_no_further_page() {
    let server = Server::default();
    let (viewer, first) = held_before_it_listens(&server, SCRIPT);
    let before = server.worker_requests(GATE);
    server.set_gate(None);
    assert_at_rest(&server);
    assert_eq!(viewer.card(), first, "the same picture");
    let runs = server.worker_requests(GATE) - before;
    assert!(runs <= 1, "the page ran {runs} times more");
}

/// Each run of the page finds another font than the layout before it, so a measurement never agrees
/// and takes all the runs that it may. A font that really is another file gives a new measurement,
/// and after the last change dui rests.
#[test]
fn a_font_that_goes_on_changing_opens_no_page_after_its_last_change() {
    // `MAX_ROUNDS` in `prepare/bridge_report.rs`.
    const ROUNDS: usize = 4;
    // `LayoutBridge::begin_again` gives the page as many once more, as if nothing were known of it.
    const MEASUREMENT: usize = 2 * ROUNDS;
    // Executed without the size, with it, and once more to stay open.
    const LAST: usize = 3;
    let server = Server::default();
    let (viewer, _) = held_before_it_listens(&server, SCRIPT);
    let held = server.arrived();
    // The held page is opened to stay open, and the new font ends that. After a measurement comes
    // the next opening, which the last change ends.
    // No width may come twice: the size that a run was told would fit by chance.
    for (page, eighths) in (held..=held + MEASUREMENT + 1).zip(1..) {
        wait_until("the page runs again", || server.arrived() >= page);
        viewer.save_bytes(FONT_FILE, &wider_font(eighths));
        server.let_one_through();
    }
    server.set_gate(None);
    assert_at_rest(&server);
    let runs = server.worker_requests(GATE) - held;
    assert_eq!(runs, MEASUREMENT + 1 + LAST);
    let last = server.openings() - 1;
    assert_eq!(server.pages(), [last], "one page stays open");
}

fn drawing(width: u32) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"20\"></svg>")
}

/// The page itself loads the picture, so the question to the server tells that it changed.
#[test]
fn a_picture_that_is_saved_while_the_page_opens_to_stay_open_is_shown() {
    const PICTURE: &str = "const img = document.createElement('img');
img.src = '/box.svg';
await new Promise((done) => { img.onload = done; document.body.prepend(img); });
const ruler = img;";
    let (_, rest) = SCRIPT.split_once("const width").expect("the measurement");
    let server = Server::default();
    let script = format!("{PICTURE}\nconst width{rest}");
    let (viewer, first) = held_before_it_listens(&server, &script);
    assert_eq!(drawn(&viewer, &first).0, 60);

    server.give("/box.svg", Some(drawing(90)));
    viewer.save_file("public/box.svg", &drawing(90));
    server.set_gate(None);
    let card = next(&viewer, "the page with the new picture", &first);
    assert_eq!(drawn(&viewer, &card).0, 90);
    assert_at_rest(&server);
}

/// The open page keeps the picture and the size that it has, but dui reads the new file.
#[test]
fn a_picture_that_is_saved_before_a_message_leaves_no_size_of_the_one_before() {
    const PICTURE: &str = "const img = document.createElement('img');
img.src = '/box.svg';
await new Promise((done) => { img.onload = done; document.body.prepend(img); });
const width = Math.round(img.getBoundingClientRect().width);
document.querySelector('main').textContent = `measured ${width} wide`;
new EventSource('/events').onmessage = (event) => document.body.append(` heard ${event.data}`);";
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(PICTURE.to_owned()));
    server.give("/app.css", Some(String::new()));
    server.give("/box.svg", Some(drawing(60)));
    let files = [
        ("index.html", PAGE),
        ("main.js", PICTURE),
        ("main.ts", ""),
        ("public/box.svg", &drawing(60)),
    ];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the page with its picture", is_current);
    assert_eq!(drawn(&viewer, &first).0, 60);
    server.wait_for_the_open_page();
    assert_at_rest(&server);

    server.give("/box.svg", Some(drawing(90)));
    viewer.save_file("public/box.svg", &drawing(90));
    server.tell("built");
    let mut seen = first.picture;
    viewer.until("the page with the size of the new picture", |card| {
        if card.picture == seen {
            return false;
        }
        seen = card.picture;
        let (width, _) = drawn(&viewer, card);
        assert!(
            width == 90 || !is_confirmed(card),
            "the size before: {card:?}"
        );
        width == 90
    });
    assert_at_rest(&server);
    let last = viewer.card();
    assert!(is_confirmed(&last), "{last:?}");
    assert_eq!(drawn(&viewer, &last).0, 90);
}

/// Next writes what it builds for a page to a folder that dui does not watch, and leaves the files
/// of the build before it there.
#[test]
fn a_page_has_the_fonts_of_the_stylesheets_that_it_loaded() {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/app.css", Some(SHEET.replace("shop", "none")));
    let files = [("index.html", PAGE), ("main.js", SCRIPT), ("main.ts", "")];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the page without its font", is_current);
    let (without, font) = drawn(&viewer, &first);
    assert_eq!(font, None);
    let saved = viewer.saved_run();

    let mut last = (first, without);
    for (name, content) in [("regular", REGULAR), ("wide", &wide_font())] {
        let sheet = SHEET.replace("shop", name);
        viewer.save_bytes(&format!(".next/dev/static/{name}.ttf"), content);
        viewer.save_file(&format!(".next/dev/static/{name}.css"), &sheet);
        server.give("/app.css", Some(sheet));
        server.wait_for_the_open_page();
        server.tell("built");
        let card = next(&viewer, "the page with its font", &last.0);
        let (width, font) = drawn(&viewer, &card);
        let font = font.expect("the picture names the font");
        assert!(
            viewer.asset_bytes(&font) == content,
            "another file as {font}"
        );
        assert_ne!(width, last.1, "the text has the width of another font");
        last = (card, width);
    }
    assert_eq!(viewer.saved_run(), saved, "the saved run is another one");
}
