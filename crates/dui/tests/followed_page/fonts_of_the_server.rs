//! A development server can have a font that no file of the project is: Astro names each one of its
//! own at an address that only the server knows.

use super::{
    developer_server::{Card, Server, Viewer, is_current},
    fonts_built_later::{REGULAR, wide_font},
    routes::{OTHERS, open_with, part},
};

const FONT: &str = "/_astro/fonts/shop.ttf";
const MEASURED: &str = "const ruler = document.querySelector('#ruler');
const width = Math.round(ruler.getBoundingClientRect().width);
document.querySelector('main').textContent = `measured ${width} wide`;";
const RULER: &str = "#ruler{position:absolute;white-space:pre;font:100px \"Shop Sans\",serif}";

fn face(sources: &str) -> String {
    format!("@font-face{{font-family:\"Shop Sans\";src:{sources}}}")
}

/// The page whose `rules` stand in it, or in a stylesheet that it links.
fn open(server: &Server, rules: &str, is_linked: bool, script: &str) -> Viewer {
    let head = if is_linked {
        server.give("/app.css", Some(rules.to_owned()));
        "<link rel=\"stylesheet\" href=\"/app.css\">".to_owned()
    } else {
        format!("<style>{rules}</style>")
    };
    let page = format!(
        "<!doctype html><html><head><title>Fonts</title>{head}</head><body><main></main>\
         <span id=\"ruler\">AVA</span><script type=\"module\" src=\"/main.js\"></script></body></html>"
    );
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some(script.to_owned()));
    let files = [
        ("index.html", page.as_str()),
        ("main.js", script),
        ("main.ts", ""),
    ];
    Viewer::over(server, &files)
}

fn is_drawn(card: &Card) -> bool {
    matches!(card.condition.as_str(), "current" | "incomplete")
}

/// The width that the page measured.
fn width(viewer: &Viewer, card: &Card) -> f64 {
    let picture = viewer.picture(card);
    // The text of the script can be in the picture as well.
    let mut texts = picture.split("measured ").skip(1);
    let width = texts.find_map(|text| text.split_once(" wide")?.0.parse().ok());
    width.expect("a measured width")
}

/// The font file that the picture names.
fn font(viewer: &Viewer, card: &Card) -> Vec<u8> {
    let picture = viewer.picture(card);
    let at = picture.find("asset-").expect("the picture names a font");
    let name = &picture[at..];
    viewer.asset_bytes(&name[..name.find('"').expect("a name")])
}

#[test]
fn a_font_that_only_the_server_has_is_measured_and_given_to_the_viewers() {
    for is_linked in [false, true] {
        let widths = [REGULAR.to_vec(), wide_font()].map(|content| {
            let server = Server::default();
            server.give_bytes(FONT, content.clone());
            let rules = face(&format!("url({FONT}) format(\"truetype\")")) + RULER;
            let viewer = open(&server, &rules, is_linked, MEASURED);
            let saved = viewer.saved_run();
            let card = viewer.until("the page in its font", is_drawn);
            assert_eq!(card.condition, "current", "{}", card.reason);
            assert!(font(&viewer, &card) == content, "another font");
            assert_eq!(viewer.saved_run(), saved, "the saved run is another one");
            assert_eq!(server.questions(FONT), 1, "linked: {is_linked}");
            width(&viewer, &card)
        });
        let [regular, wide] = widths;
        assert!(
            (wide - 2.0 * regular).abs() <= 2.0,
            "the text is {regular} and {wide} wide, linked: {is_linked}"
        );
    }
}

/// Nothing asks for a size, so only the picture itself needs the font.
#[test]
fn a_page_that_measures_nothing_has_the_font_of_the_server() {
    let server = Server::default();
    server.give_bytes(FONT, REGULAR.to_vec());
    let rules = face(&format!("url({FONT})")) + RULER;
    let viewer = open(&server, &rules, false, "");
    let card = viewer.until("the page in its font", is_drawn);
    assert_eq!(card.condition, "current", "{}", card.reason);
    assert!(font(&viewer, &card) == REGULAR, "another font");
}

/// The style comes from a script, as with Vite.
#[test]
fn all_screens_share_one_question_for_a_font() {
    let server = Server::default();
    server.give_bytes(FONT, REGULAR.to_vec());
    server.give("/part.js", Some(part("notes")));
    let rules = face(&format!("url({FONT})")) + "body{font:20px \"Shop Sans\"}";
    let main = format!(
        "const style = document.createElement('style');
style.textContent = `{rules}`;
document.head.append(style);
await import('/part.js');"
    );
    let viewer = open_with(&server, &main);
    let cards = viewer.until_all("each screen in its font", is_current);
    assert_eq!(cards.len(), 1 + OTHERS.len());
    for card in cards.values() {
        assert!(font(&viewer, card) == REGULAR, "another font");
    }
    assert_eq!(server.questions(FONT), 1);
}

#[test]
fn a_page_without_its_font_says_which_one_and_why() {
    let server = Server::default();
    let rules = face(&format!("url({FONT})")) + RULER;
    let viewer = open(&server, &rules, false, "");
    let card = viewer.until("the page without its font", is_drawn);
    assert_eq!(card.condition, "incomplete");
    assert_eq!(
        card.reason,
        format!("Font \"Shop Sans\" is missing: {FONT} answered 404")
    );
    assert_eq!(server.questions(FONT), 1);
}

/// A browser goes on to the next family, so the text has the size of that font.
#[test]
fn a_text_without_its_font_is_measured_in_the_next_one() {
    let shop = face(&format!("url({FONT})"));
    let gone = "@font-face{font-family:Gone;src:url(/gone.ttf)}";
    let widths = ["Gone,\"Shop Sans\"", "\"Shop Sans\""].map(|families| {
        let server = Server::default();
        server.give_bytes(FONT, REGULAR.to_vec());
        let ruler = RULER.replace("\"Shop Sans\"", families);
        let viewer = open(&server, &[&shop, gone, &ruler].concat(), false, MEASURED);
        let card = viewer.until("the page", is_drawn);
        (width(&viewer, &card), card.reason)
    });
    let [(next, reason), (own, nothing)] = widths;
    assert_eq!(next, own);
    assert_eq!(reason, "Font \"Gone\" is missing: /gone.ttf answered 404");
    assert_eq!(nothing, "");
}

#[test]
fn a_later_source_of_a_rule_gives_the_font() {
    let server = Server::default();
    server.give_bytes(FONT, REGULAR.to_vec());
    let sources = format!("local(\"Shop Sans\"),url(/shop.woff2) format(\"woff2\"),url({FONT})");
    let viewer = open(&server, &(face(&sources) + RULER), false, "");
    let card = viewer.until("the page in its font", is_drawn);
    assert_eq!(card.condition, "current", "{}", card.reason);
    assert!(font(&viewer, &card) == REGULAR, "another font");
}

#[test]
fn a_rule_whose_sources_all_fail_gives_one_note() {
    let server = Server::default();
    let sources = "local(\"Shop Sans\"),url(/shop.woff2) format(\"woff2\"),url(/shop.woff)";
    let viewer = open(&server, &(face(sources) + RULER), false, "");
    let card = viewer.until("the page without its font", is_drawn);
    assert_eq!(card.condition, "incomplete");
    assert_eq!(
        card.reason,
        "Font \"Shop Sans\" is missing: /shop.woff answered 404; /shop.woff2 answered 404"
    );
}

/// Another family, another range and a family that comes after one that draws the text.
#[test]
fn a_font_that_no_shown_text_needs_is_neither_asked_for_nor_missed() {
    let server = Server::default();
    server.give_bytes(FONT, REGULAR.to_vec());
    let rules = [
        &face(&format!("url({FONT})")),
        "@font-face{font-family:\"Shop Sans\";src:url(/hangul.ttf);unicode-range:U+AC00-D7A3}",
        "@font-face{font-family:\"Shop Serif\";src:url(/serif.ttf)}",
        "@font-face{font-family:\"Later\";src:url(/later.ttf)}",
        "#ruler{font:100px \"Shop Sans\",\"Later\",serif}.none{font-family:\"Shop Serif\"}",
    ]
    .concat();
    let viewer = open(&server, &rules, false, "");
    let card = viewer.until("the page in its font", is_drawn);
    assert_eq!(card.condition, "current", "{}", card.reason);
    for path in ["/hangul.ttf", "/serif.ttf", "/later.ttf"] {
        assert_eq!(server.questions(path), 0, "{path}");
    }
}
