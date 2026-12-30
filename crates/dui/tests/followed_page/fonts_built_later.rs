//! A development server builds the fonts of a page when it is asked for the page. That is after
//! `dui map`, so the saved run has no copy of them.

use super::developer_server::{Card, Server, Viewer, is_current, next};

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

/// The same font with letters that are twice as wide: its em square has half of the units.
fn wide_font() -> Vec<u8> {
    let mut font = REGULAR.to_vec();
    let entry = font.windows(4).position(|name| name == b"head");
    let entry = entry.expect("a head table") + 8;
    let head = <[u8; 4]>::try_from(&font[entry..entry + 4]).expect("an offset");
    let units = u32::from_be_bytes(head) as usize + 18;
    let em = u16::from_be_bytes([font[units], font[units + 1]]);
    font[units..units + 2].copy_from_slice(&(em / 2).to_be_bytes());
    font
}

/// The width that the page measured, and the font file that its picture names.
fn drawn(viewer: &Viewer, card: &Card) -> (u32, Option<String>) {
    let picture = viewer.picture(card);
    let (_, rest) = picture.split_once("measured ").expect("a measured width");
    let (width, _) = rest.split_once(" wide").expect("a measured width");
    let font = picture.find("asset-").map(|at| {
        let name = &picture[at..];
        name[..name.find('"').expect("a name")].to_owned()
    });
    (width.parse().expect("a number"), font)
}

#[test]
fn a_font_that_is_built_after_the_map_is_measured_and_given_to_the_viewers() {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/app.css", Some(SHEET.to_owned()));
    let files = [("index.html", PAGE), ("main.js", SCRIPT), ("main.ts", "")];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the page without its font", is_current);
    let (without, font) = drawn(&viewer, &first);
    assert_eq!(font, None);
    let saved = viewer.saved_run();

    viewer.save_file("dist/app.css", SHEET);
    let mut last = (first, without);
    for (name, content) in [("one", REGULAR), ("two", &wide_font())] {
        viewer.save_bytes("dist/shop.ttf", content);
        // The save changes the page as well. One that stays the same keeps its sizes.
        server.give(
            "/main.js",
            Some(format!("{SCRIPT}\ndocument.title = '{name}';")),
        );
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
