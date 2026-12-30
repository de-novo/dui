//! The server's own update client: a script that opened a connection to the
//! server and that the developer did not write. The host decides who wrote a
//! script from its source map and the files of the project.
use super::super::{protocol::protocol, utf16};
use super::{among, same, scripts};
use std::cell::RefCell;

protocol! { NOT_COVERING = 0, COVERING = 1, LOOK_INSIDE = 2, STYLE_FIELDS = 8 }

/// What such a client draws text with, which is no text itself.
pub const SILENT: &[&str] = &["style", "script"];

#[derive(Default)]
struct Client {
    files: Vec<u32>,
    folders: Vec<Vec<u16>>,
}

fn folder(name: &[u16]) -> &[u16] {
    let end = name.iter().rposition(|u| *u == 47);
    end.map_or(&[], |end| &name[..=end])
}

impl Client {
    /// The module that opened the connection, and those around it that called
    /// it. Whoever only loaded the client lies elsewhere.
    fn note(&mut self, stack: &scripts::Stack) {
        let Some(innermost) = stack.modules().next().map(folder) else {
            self.files.extend(stack.files().next());
            return;
        };
        for folder in stack.modules().map(folder) {
            if innermost.starts_with(folder) && !self.folders.iter().any(|known| known == folder) {
                self.folders.push(folder.to_vec());
            }
        }
    }

    /// The client itself, or a script that the client called directly, such
    /// as the one that draws its messages.
    fn made(&self, stack: &scripts::Stack) -> bool {
        if let Some(name) = stack.modules().next() {
            return self.folders.iter().any(|known| known == folder(name));
        }
        let mut files = stack.files();
        let Some(maker) = files.next() else {
            return false;
        };
        let caller = files.find(|file| *file != maker);
        self.files.contains(&maker) || caller.is_some_and(|file| self.files.contains(&file))
    }
}

thread_local! {
    static CLIENT: RefCell<Client> = RefCell::new(Client::default());
}

/// The current stack is that of a client which opened a connection.
#[unsafe(no_mangle)]
pub extern "C" fn dui_client_note() {
    scripts::last(|stack| CLIENT.with_borrow_mut(|client| client.note(stack)));
}

/// Whether the client drew what the current stack created.
#[unsafe(no_mangle)]
pub extern "C" fn dui_client_made() -> bool {
    scripts::last(|stack| CLIENT.with_borrow(|client| client.made(stack)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_client_known() -> bool {
    CLIENT.with_borrow(|client| !client.files.is_empty() || !client.folders.is_empty())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_client_file(file: u32) -> bool {
    CLIENT.with_borrow(|client| client.files.contains(&file))
}

/// Whether a `position` takes the box out of the page.
fn lifted(position: &[u16]) -> bool {
    among(position, &["fixed", "absolute"])
}

/// Pinned to both edges of the window, or as long as the window is.
fn spans(from: &[u16], to: &[u16], size: &[u16], whole: f64) -> bool {
    if [from, to].iter().any(|edge| {
        String::from_utf16_lossy(edge)
            .strip_suffix("px")
            .and_then(|n| n.parse::<f64>().ok())
            .is_some_and(|v| v > 0.0)
    }) {
        return false;
    }
    let pinned = |edge: &[u16]| !edge.is_empty() && !same(edge, "auto");
    pinned(from) && pinned(to) || same(size, &format!("{whole}px")) || same(size, "100%")
}

/// The computed display, position, top, right, bottom, left, width and
/// height, each followed by NUL. A badge in a corner or a text for screen
/// readers does not cover the page. A frame has no children to look at.
#[unsafe(no_mangle)]
pub extern "C" fn dui_client_covers(width: f64, height: f64, frame: bool) -> u32 {
    utf16::read(|units| {
        let mut parts = units.split(|u| *u == 0);
        let fields: [_; STYLE_FIELDS as usize] =
            std::array::from_fn(|_| parts.next().unwrap_or_default());
        let [display, position, top, right, bottom, left, wide, high] = fields;
        if same(display, "none") {
            NOT_COVERING
        } else if lifted(position)
            && spans(left, right, wide, width)
            && spans(top, bottom, high, height)
        {
            COVERING
        } else if frame {
            NOT_COVERING
        } else {
            LOOK_INSIDE
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_client_lifted() -> bool {
    utf16::read(lifted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(stack: &str) -> bool {
        scripts::show(stack);
        dui_client_made()
    }

    #[test]
    fn modules_belong_to_the_folders_around_the_one_that_connected() {
        assert!(!dui_client_known());
        scripts::show(
            "at (pack:///tool/client/socket.js:1:1)\nat (pack:///tool/index.js:1:1)\n\
            at (pack:///app/main.js:1:1)\nat (/run/served/all.js:1:1)",
        );
        dui_client_note();
        assert!(dui_client_known());
        assert!(drawn("at pack:///tool/client/overlay.js:4:2"));
        assert!(drawn("at pack:///tool/box.js:4:2"));
        assert!(!drawn("at pack:///app/main.js:4:2"));
        assert!(!drawn("at pack:///tool/other/box.js:4:2"));
        // One file holds both, so the file says nothing.
        assert!(!drawn("at /run/served/all.js:4:2"));
        assert!(!drawn(""));
    }

    #[test]
    fn a_file_is_the_client_or_was_called_by_it() {
        scripts::show("at /run/served/client.js:1:1\nat /run/served/main.js:1:1");
        dui_client_note();
        assert!(dui_client_file(dui_page_file("client.js")));
        assert!(!dui_client_file(dui_page_file("main.js")));
        assert!(drawn(
            "at /run/served/overlay.js:1:1\nat /run/served/overlay.js:2:1\nat file:///run/served/client.js:1:1"
        ));
        assert!(!drawn(
            "at /run/served/view.js:1:1\nat /run/served/main.js:1:1\nat /run/served/client.js:1:1"
        ));
    }

    fn dui_page_file(name: &str) -> u32 {
        scripts::show(&format!("at /run/served/{name}:1:1"));
        scripts::dui_page_maker()
    }

    #[test]
    fn a_cover_reaches_both_edges_in_both_directions() {
        let covers = |style: &str, frame| {
            utf16::write(&style.replace(' ', "\0"));
            dui_client_covers(390., 844.5, frame)
        };
        for (style, result) in [
            ("block absolute auto auto auto auto auto auto", LOOK_INSIDE),
            ("block fixed auto auto 20px 20px auto auto", LOOK_INSIDE),
            ("block fixed 0px 0px 20px 0px auto auto", LOOK_INSIDE),
            ("none fixed 0 0 0 0 auto auto", NOT_COVERING),
            ("block fixed 0px 0px 0px 0px auto auto", COVERING),
            ("block absolute auto auto auto auto 390px 844.5px", COVERING),
            ("block fixed 0px auto auto 0px 100% 100%", COVERING),
            ("block fixed 0px 0px auto 0px auto auto", LOOK_INSIDE),
            ("block fixed 0px  0px 0px auto auto", LOOK_INSIDE),
            ("block static 0px 0px 0px 0px 390px 844.5px", LOOK_INSIDE),
        ] {
            assert_eq!(covers(style, false), result, "{style}");
            let framed = result.min(COVERING) * u32::from(result == COVERING);
            assert_eq!(covers(style, true), framed, "{style}");
        }
        utf16::write("absolute");
        assert!(dui_client_lifted());
        utf16::write("relative");
        assert!(!dui_client_lifted());
    }
}
