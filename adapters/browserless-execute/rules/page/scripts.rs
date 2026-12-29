//! The scripts on a V8 stack, innermost first. A bundle can run its modules
//! from text and name each one itself (`sourceURL`). Such names tell the
//! update client from the application in one file.
use super::super::{protocol::protocol, utf16};
use super::{find, space};
use std::cell::RefCell;

protocol! { MODULE = 1, SERVED = 2, PLACE = 5 }

/// A place in the text of the stack. `file` identifies a served script by
/// its name below the served folder, whether the stack has its path or its URL.
struct Place {
    start: usize,
    length: usize,
    line: f64,
    column: f64,
    module: bool,
    file: u32,
}

#[derive(Default)]
pub(super) struct Stack {
    places: Vec<Place>,
    text: Vec<u16>,
    names: Vec<Vec<u16>>,
    numbers: Vec<f64>,
}

impl Stack {
    /// The names of the modules on the stack.
    pub(super) fn modules(&self) -> impl Iterator<Item = &[u16]> {
        let named = self.places.iter().filter(|place| place.module);
        named.map(|place| &self.text[place.start..place.start + place.length])
    }

    /// The served scripts on the stack. No script has number zero.
    pub(super) fn files(&self) -> impl Iterator<Item = u32> {
        self.places
            .iter()
            .map(|place| place.file)
            .filter(|file| *file != 0)
    }

    fn read(&mut self, input: &[u16], folder: usize) -> Option<()> {
        self.places.clear();
        self.text.clear();
        self.numbers.clear();
        let (folder, stack) = input.split_at_checked(folder)?;
        self.text.extend_from_slice(stack);
        let mut start = 0;
        for line in stack.split(|u| matches!(u, 10 | 13 | 0x2028 | 0x2029)) {
            if let Some((from, name, at)) = place(line) {
                let file = served(name, folder).map_or(0, |file| self.number(file));
                self.places.push(Place {
                    start: start + from,
                    length: name.len(),
                    line: at[0],
                    column: at[1],
                    module: module(name),
                    file,
                });
            }
            start += line.len() + 1;
        }
        for place in &self.places {
            let kind = (u32::from(place.module) * MODULE) | (u32::from(place.file != 0) * SERVED);
            self.numbers.extend([
                f64::from(kind),
                place.start as f64,
                place.length as f64,
                place.line,
                place.column,
            ]);
        }
        Some(())
    }

    fn number(&mut self, file: &[u16]) -> u32 {
        let known = self.names.iter().position(|name| name == file);
        let index = known.unwrap_or_else(|| {
            self.names.push(file.to_vec());
            self.names.len() - 1
        });
        index as u32 + 1
    }
}

/// `at name:line:column` or `(name:line:column)` at the end of a line.
fn place(line: &[u16]) -> Option<(usize, &[u16], [f64; 2])> {
    let line = line.strip_suffix(&[41]).unwrap_or(line);
    let bounds = |u: &u16| space(*u) || matches!(u, 40 | 41);
    let from = line.iter().rposition(bounds)? + 1;
    let before = &line[..from];
    let opens = before.ends_with(&[40]) || before.ends_with(&[97, 116, 32]);
    let (rest, column) = number(&line[from..])?;
    let (name, row) = number(rest)?;
    (opens && !name.is_empty()).then_some((from, name, [row, column]))
}

/// Splits `:digits` off the end.
fn number(units: &[u16]) -> Option<(&[u16], f64)> {
    let colon = units.iter().rposition(|u| !(48..=57).contains(u))?;
    let digits = &units[colon + 1..];
    if units[colon] != 58 || digits.is_empty() {
        return None;
    }
    let value = String::from_utf16(digits).ok()?.parse().ok()?;
    Some((&units[..colon], value))
}

fn starts(units: &[u16], scheme: &str) -> bool {
    let mut units = units.iter();
    scheme.bytes().all(|b| {
        let lower = |u: &u16| u8::try_from(*u).map(|u| u.to_ascii_lowercase());
        units.next().is_some_and(|u| lower(u) == Ok(b))
    })
}

/// A name with a scheme of its own, as `webpack-internal:` or `http:`.
fn module(name: &[u16]) -> bool {
    if ["file:", "node:", "evalmachine:"]
        .iter()
        .any(|scheme| starts(name, scheme))
    {
        return false;
    }
    let letter = |u: u16| u8::try_from(u).is_ok_and(|u| u.is_ascii_alphabetic());
    let Some((&first, rest)) = name.split_first() else {
        return false;
    };
    let end = rest
        .iter()
        .position(|u| !letter(*u) && !matches!(u, 43 | 45 | 46));
    letter(first) && end.is_some_and(|end| rest[end] == 58)
}

fn served<'a>(name: &'a [u16], folder: &[u16]) -> Option<&'a [u16]> {
    let file = &name[find(name, folder)? + folder.len()..];
    // The path of a file URL ends before its query.
    let url = name.starts_with(&[102, 105, 108, 101, 58]);
    let end = file.iter().position(|u| url && matches!(u, 35 | 63));
    Some(&file[..end.unwrap_or(file.len())])
}

thread_local! {
    static STACK: RefCell<Stack> = RefCell::new(Stack::default());
}

pub(super) fn last<T>(read: impl FnOnce(&Stack) -> T) -> T {
    STACK.with_borrow(read)
}

/// The caller writes the served folder and then the stack. The stack stays
/// the current one for the client rules until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn dui_page_stack(folder: usize) -> usize {
    STACK.with_borrow_mut(|stack| {
        utf16::read(|input| stack.read(input, folder));
        stack.places.len()
    })
}

/// Kind, start, length, line and column of each place.
#[unsafe(no_mangle)]
pub extern "C" fn dui_page_places() -> *const f64 {
    STACK.with_borrow(|stack| stack.numbers.as_ptr())
}

/// The innermost served script on the current stack, or zero.
#[unsafe(no_mangle)]
pub extern "C" fn dui_page_maker() -> u32 {
    last(|stack| stack.files().next().unwrap_or(0))
}

#[cfg(test)]
pub(super) fn show(stack: &str) {
    utf16::write(&format!("/run/served/{stack}"));
    dui_page_stack("/run/served/".len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(stack: &str) -> Vec<(String, u32, u32, u32)> {
        show(stack);
        last(|found| {
            let units: Vec<_> = stack.encode_utf16().collect();
            let (rows, _) = found.numbers.as_chunks::<{ PLACE as usize }>();
            rows.iter()
                .map(|&[kind, start, length, line, column]| {
                    let name = &units[start as usize..(start + length) as usize];
                    let name = String::from_utf16(name).expect("name");
                    (name, kind as u32, line as u32, column as u32)
                })
                .collect()
        })
    }

    #[test]
    fn a_stack_names_modules_and_served_files_in_order() {
        let stack = "Error: at x (y)\n    at draw (webpack-internal:///./src/a.js:3:14)\n    \
            at file:///run/served/ab-main.js?t=1:20:5\n    at async Promise.all (index 0)\n    \
            at new Overlay (/run/served/ab-main.js:7:9)\n    at node:internal/x:1:2";
        let expected = [
            ("webpack-internal:///./src/a.js", MODULE, 3, 14),
            ("file:///run/served/ab-main.js?t=1", SERVED, 20, 5),
            ("/run/served/ab-main.js", SERVED, 7, 9),
            ("node:internal/x", 0, 1, 2),
        ]
        .map(|(name, kind, line, column)| (name.to_owned(), kind, line, column));
        assert_eq!(places(stack), expected);
        // The path and the URL of one file are one script.
        assert_eq!(last(|stack| stack.files().collect::<Vec<_>>()), [1, 1]);
        assert_eq!(dui_page_maker(), 1);
    }

    #[test]
    fn only_a_place_at_the_end_of_a_line_counts() {
        for text in [
            "",
            "at a:1",
            "at :1:2",
            "at a:1:2 ",
            "at a:1:2))",
            "xat\u{a0}a:1:2",
            "at a:1:x",
            "a:1:2",
            "\u{2003}a:1:2",
        ] {
            assert_eq!(places(text), [], "{text:?}");
        }
        let found = places("bat a:1:2\rx(b:3:4:5\u{2028}(c:6:7)");
        let names: Vec<_> = found.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, ["a", "b:3", "c"]);
        assert_eq!(dui_page_maker(), 0);
    }

    #[test]
    fn file_and_host_schemes_are_no_module_names() {
        let module = |name: &str| module(&name.encode_utf16().collect::<Vec<_>>());
        for name in ["http://a/b.js", "Turbopack:x", "a+b-c.d:x", "files:x"] {
            assert!(module(name), "{name}");
        }
        for name in [
            "file:///a",
            "FILE:a",
            "Node:fs",
            "evalmachine:",
            "a1:x",
            "/a:b",
            "a",
        ] {
            assert!(!module(name), "{name}");
        }
    }
}
