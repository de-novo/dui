//! `/api/glyph-fonts`: a font of this computer that has a character the fonts of the browser
//! viewer lack. A browser page cannot read installed font files; the server that opened the
//! viewer runs on the same computer and can. It listens on loopback only, so the file stays on
//! the computer it is installed on.

use crate::viewer::http::{NO_STORE, Request, Response};
use fontdb::{Database, FaceInfo, Source, Style, Weight};
use rustybuzz::ttf_parser::{Face, cmap};
use std::sync::OnceLock;

/// A larger file is a font for a whole script; the viewer brings its own for those.
const LARGEST_FILE: usize = 16 * 1024 * 1024;

static INSTALLED: OnceLock<Database> = OnceLock::new();

/// The request names characters only, never a font or a file.
/// Answers `?text=<characters>[&monospace=1]` with a font file that has all of them.
pub(super) fn answer(request: &Request) -> Result<Response, Response> {
    request.require_same_origin()?;
    request.require_get()?;
    if !request.names_loopback() {
        return Err(Response::empty(403));
    }
    let text = request.query.get("text").filter(|text| !text.is_empty());
    let text = text.ok_or_else(|| Response::empty(400))?;
    let monospace = request.query.get("monospace").is_some_and(|on| on == "1");
    let fonts = INSTALLED.get_or_init(|| {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        fonts
    });
    let file = font_with(fonts, text, monospace).ok_or_else(|| Response::empty(404))?;
    Ok(Response::new(200, "font/ttf", NO_STORE, file))
}

/// The file of the installed face that fits best: regular, as wide as asked, and the smallest,
/// because the viewer needs only these characters from it.
fn font_with(fonts: &Database, text: &str, monospace: bool) -> Option<Vec<u8>> {
    let mut found: Vec<_> = (fonts.faces())
        .filter_map(|face| {
            let size = fonts.with_face_data(face.id, |data, index| {
                (data.len() <= LARGEST_FILE && draws(data, index, text)).then_some(data.len())
            })??;
            Some((rank(face, monospace), size, path_of(face), face))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1, &a.2, a.3.index).cmp(&(b.0, b.1, &b.2, b.3.index)));
    let (_, _, _, face) = found.first()?;
    fonts.with_face_data(face.id, |data, _| data.to_vec())
}

fn rank(face: &FaceInfo, monospace: bool) -> (bool, bool, u16) {
    (
        face.style != Style::Normal,
        face.monospaced != monospace,
        face.weight.0.abs_diff(Weight::NORMAL.0),
    )
}

/// Orders files of one size, so the same computer always gives the same answer.
fn path_of(face: &FaceInfo) -> String {
    match &face.source {
        Source::File(path) | Source::SharedFile(path, _) => path.display().to_string(),
        Source::Binary(_) => String::new(),
    }
}

/// Whether the face draws every character of `text` as a glyph of its own. A character map of
/// format 13 gives one glyph to many characters: a font of last resort, which draws only a
/// sign for "missing" (OpenType, `cmap`, format 13).
fn draws(data: &[u8], index: u32, text: &str) -> bool {
    let Ok(face) = Face::parse(data, index) else {
        return false;
    };
    let last_resort = face.tables().cmap.is_some_and(|map| {
        (map.subtables.into_iter())
            .any(|table| matches!(table.format, cmap::Format::ManyToOneRangeMappings(_)))
    });
    !last_resort
        && (text.chars()).all(|c| {
            face.glyph_index(c)
                .is_some_and(|glyph| glyph.0 != 0 && face.glyph_bounding_box(glyph).is_some())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::{assets::ViewerAssets, server::handle_connection, test_support::state};
    use std::{
        io::{Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
    };

    const FONTS: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../adapters/render-gpui/fixtures/page-fonts/fonts/"
    );

    fn fonts(names: &[&str]) -> Database {
        let mut fonts = Database::new();
        for name in names {
            let file = std::fs::read(format!("{FONTS}{name}")).expect("fixture");
            fonts.load_font_data(file);
        }
        fonts
    }

    /// The status line for a request with these headers; `{addr}` is the server's address.
    fn status(headers: &str) -> String {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listen");
        let addr = listener.local_addr().expect("address");
        let mut client = TcpStream::connect(addr).expect("connect");
        let headers = headers.replace("{addr}", &addr.to_string());
        write!(client, "GET /api/glyph-fonts HTTP/1.1\r\n{headers}\r\n").expect("request");
        let (server, _) = listener.accept().expect("accept");
        handle_connection(server, state(Vec::new()), ViewerAssets::EmbeddedGpui);
        let mut answer = Vec::new();
        client.read_to_end(&mut answer).expect("answer");
        let answer = String::from_utf8_lossy(&answer);
        answer.split(' ').nth(1).expect("a status").to_owned()
    }

    #[test]
    fn only_the_viewer_of_this_computer_is_answered() {
        assert_eq!(status("Host: other.example\r\n"), "403");
        assert_eq!(
            status("Host: {addr}\r\nOrigin: http://other.example\r\n"),
            "403"
        );
        // Let through, and refused only because it names no characters.
        assert_eq!(status("Host: {addr}\r\n"), "400");
    }

    #[test]
    fn a_font_is_given_only_for_characters_it_draws() {
        let fonts = fonts(&["DuiTestVar.ttf"]);
        let file = std::fs::read(format!("{FONTS}DuiTestVar.ttf")).expect("fixture");
        let drawn = (Face::parse(&file, 0).expect("a face")).glyph_index('A');
        assert!(drawn.is_some(), "the fixture has an A");
        assert_eq!(font_with(&fonts, "A", false), Some(file));
        assert_eq!(font_with(&fonts, "A\u{2318}", false), None);
    }
}
