//! IntersectionObserver initialization and measured intersections.
//! https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer
//! https://webidl.spec.whatwg.org/#es-dictionary
//! https://webidl.spec.whatwg.org/#es-union
//! https://webidl.spec.whatwg.org/#create-sequence-from-iterable

#[path = "intersection/delivery.rs"]
pub mod delivery;
#[path = "intersection/projection.rs"]
pub mod projection;
use super::protocol::protocol;
use std::cell::RefCell;

// Each step requests one operation on a live Window value. No application
// object or half-converted dictionary is held by the Wasm instance.
protocol! {
    CALLBACK = 0, DICTIONARY = 1, DELAY = 2, ROOT = 3, ROOT_MARGIN = 4,
    SCROLL_MARGIN = 5, THRESHOLD = 6, METHOD = 7, OPEN = 8, NEXT_METHOD = 9,
    NEXT = 10, DONE = 11, VALUE = 12, ITEM = 13, SCALAR = 14,
    TRACK_VISIBILITY = 15, INITIALIZE = 16, TYPE_ERROR = 17,
    UNDEFINED = 0, NULL = 1, OBJECT = 2, CALLABLE = 3, TRUE = 4,
    ELEMENT = 5, DOCUMENT = 6, OTHER = 7,
    INVALID_ROOT_MARGIN = 0, INVALID_SCROLL_MARGIN = 1, INVALID_RANGE = 2,
    NO_CLIP = 0, VIEWPORT = 1, SCROLLPORT = 2, CLIPPED = 3, UNRESOLVED = 4,
    HEADER = 28, TARGET = 29, MARGIN = 30,
    MARK_INTERSECTION = 1, AFTER_RESIZE = 2, LIVE_READ = 4, NO_BOX = 0,
    INITIAL = 1, LAYOUT_BOX = 2, HIDDEN_BOX = 3, VISUAL_BOX = 4,
    ENTRY = 4,
    CHECK_TARGET = 32, READ_TARGET = 33, CHECK_ROOT = 34,
    READ_VIEWPORT = 35, READ_ROOT = 36, MEASURE = 37, HIT = 38, MISS = 39,
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_step(action: u32, fact: u32, number: f64) -> u32 {
    if fact > OTHER {
        return TYPE_ERROR;
    }
    let object = matches!(fact, OBJECT | CALLABLE);
    match action {
        CALLBACK if fact == CALLABLE => DICTIONARY,
        DICTIONARY if matches!(fact, UNDEFINED | NULL) => INITIALIZE,
        DICTIONARY if object => DELAY,
        DELAY => ROOT,
        ROOT if matches!(fact, UNDEFINED | NULL | ELEMENT | DOCUMENT) => ROOT_MARGIN,
        ROOT_MARGIN => SCROLL_MARGIN,
        SCROLL_MARGIN => THRESHOLD,
        THRESHOLD if fact == UNDEFINED => TRACK_VISIBILITY,
        THRESHOLD if object => METHOD,
        THRESHOLD => SCALAR,
        METHOD if matches!(fact, UNDEFINED | NULL) => SCALAR,
        METHOD if fact == CALLABLE => OPEN,
        OPEN if object => NEXT_METHOD,
        NEXT_METHOD if fact == CALLABLE => NEXT,
        NEXT if object => DONE,
        DONE if fact == TRUE => TRACK_VISIBILITY,
        DONE => VALUE,
        VALUE => ITEM,
        // Reject a non-double immediately. A finite but out-of-range
        // threshold is checked only after the entire dictionary and margins.
        ITEM if number.is_finite() => NEXT,
        SCALAR if number.is_finite() => TRACK_VISIBILITY,
        TRACK_VISIBILITY => INITIALIZE,
        _ => TYPE_ERROR,
    }
}

// Web IDL long truncates and wraps modulo 2^32. Non-finite input maps to zero.
fn delay(number: f64, track_visibility: bool) -> i32 {
    let delay = (number.trunc() % 4_294_967_296.) as i64 as i32;
    if track_visibility {
        delay.max(100)
    } else {
        delay
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Component {
    value: f64,
    percent: bool,
}

type Margin = [Component; 4];

// Only numeric tokens can succeed. Recognize the complete CSS token before
// deciding whether it is a percentage or an absolute length. In particular,
// the '-' in "1px-2px" belongs to the unit, while "1%-2px" is two
// tokens. Comments separate tokens, never parts of one token.
// https://drafts.csswg.org/css-syntax-3/#consume-numeric-token
struct Tokens<'a>(&'a [u8]);

fn whitespace(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

impl Tokens<'_> {
    fn skip_trivia(&mut self) {
        loop {
            self.0 = self.0.trim_ascii_start();
            let Some(comment) = self.0.strip_prefix(b"/*") else {
                return;
            };
            // CSS Syntax consumes an unterminated comment through EOF.
            self.0 = comment
                .windows(2)
                .position(|s| s == b"*/")
                .map_or(&[], |i| &comment[i + 2..]);
        }
    }

    fn digits(&mut self) -> usize {
        let length = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        self.0 = &self.0[length..];
        length
    }

    fn sign(&mut self) {
        if matches!(self.0.first(), Some(b'+' | b'-')) {
            self.0 = &self.0[1..];
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.0;
        self.sign();
        let integer = self.digits();
        if self.0.first() == Some(&b'.') {
            self.0 = &self.0[1..];
            if self.digits() == 0 {
                return None;
            }
        } else if integer == 0 {
            return None;
        }
        if matches!(self.0.first(), Some(b'e' | b'E')) {
            self.0 = &self.0[1..];
            self.sign();
            if self.digits() == 0 {
                // No accepted unit starts with e.
                return None;
            }
        }
        std::str::from_utf8(&start[..start.len() - self.0.len()])
            .ok()?
            .parse()
            .ok()
    }

    // Consume up to six hex digits and at most one CSS whitespace code
    // point after preprocessing (CRLF counts once). Only ASCII letters can
    // belong to a supported unit, including when written as escapes.
    fn escaped(&mut self) -> Option<u8> {
        let length = self
            .0
            .iter()
            .take(6)
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        if length == 0 {
            let (&first, rest) = self.0.split_first()?;
            self.0 = rest;
            return Some(first);
        }
        let digits = std::str::from_utf8(&self.0[..length]).ok()?;
        self.0 = &self.0[length..];
        if self.0.first().is_some_and(whitespace) {
            self.0 = self.0.strip_prefix(b"\r\n").unwrap_or(&self.0[1..]);
        }
        u8::from_str_radix(digits, 16).ok()
    }

    fn unit(&mut self) -> Option<[u8; 2]> {
        let mut result = [0; 2];
        let mut index = 0;
        while let Some((&first, rest)) = self.0.split_first() {
            let letter = match first {
                b'\\' => {
                    self.0 = rest;
                    self.escaped()?
                }
                b'a'..=b'z' | b'A'..=b'Z' => {
                    self.0 = rest;
                    first
                }
                // These continue an ident sequence. They cannot be part
                // of an absolute unit or start another numeric token here.
                b'-' | b'_' | b'0'..=b'9' | 0x80.. => return None,
                _ => break,
            };
            if !letter.is_ascii_alphabetic() {
                return None;
            }
            *result.get_mut(index)? = letter.to_ascii_lowercase();
            index += 1;
        }
        Some(result)
    }

    fn component(&mut self) -> Option<Component> {
        let n = self.number()?;
        let percent = self.0.first() == Some(&b'%');
        let value = if percent {
            self.0 = &self.0[1..];
            n
        } else {
            // https://drafts.csswg.org/css-values-4/#absolute-lengths
            match &self.unit()? {
                b"px" => n,
                b"in" => n * 96.,
                b"cm" => n / 2.54 * 96.,
                b"mm" => n / 25.4 * 96.,
                b"q\0" => n / 101.6 * 96.,
                b"pc" => n * 16.,
                b"pt" => n / 72. * 96.,
                _ => return None,
            }
        };
        // CSS Values allows context-specific precision. Use whole CSS pixels
        // for lengths, as in WPT root-margin-scroll-margin-units.html.
        // Engines differ for negative fractions. Floor once, after unit
        // conversion, so the getter and measured rectangle always agree.
        // Percentages remain doubles until the undilated width is known.
        // https://drafts.csswg.org/css-values-4/#numeric-types
        let value = if percent { value } else { value.floor() };
        Some(Component {
            value: value.clamp(f64::MIN, f64::MAX),
            percent,
        })
    }
}

fn parse(input: &[u8]) -> Option<Margin> {
    let mut tokens = Tokens(input);
    let mut sides = Margin::default();
    let mut count = 0;
    loop {
        tokens.skip_trivia();
        if tokens.0.is_empty() {
            break;
        }
        *sides.get_mut(count)? = tokens.component()?;
        count += 1;
    }
    let [t, r, b, l] = sides;
    Some(match count {
        0 | 1 => [t; 4],
        2 => [t, r, t, r],
        3 => [t, r, b, r],
        _ => [t, r, b, l],
    })
}

// CSSOM "serialize a number" uses at most six fractional digits.
fn serialize(margin: Margin) -> String {
    let mut result = String::new();
    for side in margin {
        if !result.is_empty() {
            result.push(' ');
        }
        let number = format!("{:.6}", side.value);
        let trimmed = number.trim_end_matches('0').trim_end_matches('.');
        result.push_str(if trimmed == "-0" { "0" } else { trimmed });
        result.push_str(if side.percent { "%" } else { "px" });
    }
    result
}

// The general worker scratch space is fixed-size. A comment or an iterable
// can exceed it without being invalid. These two private buffers grow on
// demand, only after conversion has stopped calling into application code.
thread_local! {
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static NUMBERS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

fn buffer<T: Default + Copy>(storage: &mut Vec<T>, count: usize) -> *mut T {
    if storage
        .try_reserve(count.saturating_sub(storage.len()))
        .is_err()
    {
        return std::ptr::null_mut();
    }
    storage.resize(count, T::default());
    storage.as_mut_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_text(length: usize) -> *mut u8 {
    TEXT.with_borrow_mut(|data| buffer(data, length))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_numbers(count: usize) -> *mut f64 {
    NUMBERS.with_borrow_mut(|data| buffer(data, count))
}

// The first twelve words hold initialization results, later replaced with
// target, root and client boxes. Next are two margins as four [px, percent] pairs
// each, followed by the sorted thresholds. Keep numeric values separate
// from public strings so serialization never affects measured geometry.
fn initialize(
    text: &mut Vec<u8>,
    values: &mut Vec<f64>,
    split: usize,
    ms: f64,
    track: bool,
) -> u32 {
    let Some((root, scroll)) = text.split_at_checked(split) else {
        return INVALID_ROOT_MARGIN;
    };
    let Some(root) = parse(root) else {
        return INVALID_ROOT_MARGIN;
    };
    let Some(scroll) = parse(scroll) else {
        return INVALID_SCROLL_MARGIN;
    };
    if !values.iter().all(|v| (0.0..=1.0).contains(v)) {
        return INVALID_RANGE;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if values.is_empty() {
        values.push(0.);
    }
    let count = values.len();
    values.resize(HEADER as usize + count, 0.);
    values.copy_within(..count, HEADER as usize);
    values[..12].fill(0.);
    *text = serialize(root).into_bytes();
    values[0] = text.len() as f64;
    text.extend_from_slice(serialize(scroll).as_bytes());
    values[1] = text.len() as f64;
    let ms = delay(ms, track);
    values[2] = f64::from(ms);
    values[3] = f64::from(root.iter().chain(&scroll).any(|side| side.value != 0.));
    // An occlusion proof or a timed observation needs more than measured
    // boxes. Return the corresponding member to the evidence collector.
    values[4] = f64::from(if track {
        TRACK_VISIBILITY
    } else if ms > 0 {
        DELAY
    } else {
        0
    });
    for (pair, side) in values[12..HEADER as usize]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(root.into_iter().chain(scroll))
    {
        *pair = if side.percent {
            [0., side.value]
        } else {
            [side.value, 0.]
        };
    }
    values.len() as u32
}

// On success the result is the number of output words (strictly above
// HEADER). Smaller codes select the exception in the constructor's Window.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_init(split: usize, ms: f64, track: bool) -> u32 {
    TEXT.with_borrow_mut(|text| {
        NUMBERS.with_borrow_mut(|values| initialize(text, values, split, ms, track))
    })
}

// Computed CSSOM facts only. A clip-path or a transformed scrollport
// requires geometry the measured box cannot supply. A clip on just one
// axis also needs a separate clipping rectangle.
// https://drafts.csswg.org/css-overflow-3/#overflow-properties
fn clip(css: &[u8]) -> u32 {
    let mut facts = css.split(|b| *b == 0);
    let (Some(x), Some(y), Some(b"none"), Some(transform), None) = (
        facts.next(),
        facts.next(),
        facts.next(),
        facts.next(),
        facts.next(),
    ) else {
        return UNRESOLVED;
    };
    let known = |v: &[u8]| matches!(v, b"visible" | b"clip" | b"auto" | b"scroll" | b"hidden");
    if !known(x) || !known(y) {
        UNRESOLVED
    } else if x == b"visible" && y == b"visible" {
        NO_CLIP
    } else if transform != b"none" {
        UNRESOLVED
    } else if x == b"clip" && y == b"clip" {
        CLIPPED
    } else if matches!(x, b"clip" | b"visible") && matches!(y, b"clip" | b"visible") {
        UNRESOLVED
    } else {
        // With a scrollable axis, visible/clip on the other axis compute
        // to auto/hidden respectively.
        SCROLLPORT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_clip() -> u32 {
    TEXT.with_borrow(|text| clip(text))
}

// https://w3c.github.io/IntersectionObserver/#intersectionobserver-root-intersection-rectangle
// Resolve both sets of percentages against the *same undilated width*,
// including the vertical sides. A scrollable root receives both margins.
fn expand(root: [f64; 4], margins: &[f64], scrollable: bool) -> Option<[f64; 4]> {
    let [x, y, width, height] = root;
    let mut offsets = [0.; 4];
    let (sets, _) = margins.as_chunks::<8>();
    for sides in sets.iter().take(if scrollable { 2 } else { 1 }) {
        for (offset, &[pixels, percent]) in offsets.iter_mut().zip(sides.as_chunks::<2>().0) {
            *offset += pixels + percent / 100. * width;
        }
    }
    let [top, right, bottom, left] = offsets;
    let bounds = [
        x - left,
        y - top,
        width + left + right,
        height + top + bottom,
    ];
    (bounds.iter().all(|v| v.is_finite()) && bounds[2] >= 0. && bounds[3] >= 0.).then_some(bounds)
}

// Input is target, root and client [x, y, width, height], two margins, then the
// sorted thresholds. Replace the first ten numbers with expanded root,
// intersection, ratio and threshold index. A missing result withholds the
// entry instead of passing non-finite or inverted geometry to the client.
fn measure(data: &mut [f64], hidden: bool, kind: u32) -> Option<bool> {
    let (header, thresholds) = data.split_at_mut_checked(HEADER as usize)?;
    if thresholds.is_empty() {
        return None;
    }
    let (boxes, margins) = header.split_at_mut(12);
    let &[x, y, w, h, rx, ry, rw, rh, dx, dy, cw, ch] = &*boxes else {
        return None;
    };
    if !boxes[..8].iter().all(|v| v.is_finite()) || [w, h, rw, rh].iter().any(|&v| v < 0.) {
        return None;
    }
    let bounds = match kind {
        NO_CLIP | VIEWPORT => [rx, ry, rw, rh],
        SCROLLPORT | CLIPPED if boxes[8..].iter().all(|v| v.is_finite() && *v >= 0.) => {
            [rx + dx, ry + dy, cw, ch]
        }
        _ => return None,
    };
    let root = expand(bounds, margins, matches!(kind, SCROLLPORT | VIEWPORT))?;
    let [left, top, width, height] = root;
    let x1 = left.max(x);
    let y1 = top.max(y);
    let x2 = (left + width).min(x + w);
    let y2 = (top + height).min(y + h);
    if ![left + width, top + height, x + w, y + h]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    // Edge contact counts, also when the target itself has zero area.
    let touching = !hidden && x1 <= x2 && y1 <= y2;
    let intersection = if touching {
        [x1, y1, x2 - x1, y2 - y1]
    } else {
        [0.; 4]
    };
    let ratio = if !touching {
        0.
    } else if w == 0. || h == 0. {
        1.
    } else {
        // Use the specified area ratio. Multiplying ratios of sides can
        // land on the wrong side of an exact threshold (e.g. 1/10 * 7/10).
        let area = w * h;
        let overlap = intersection[2] * intersection[3];
        if !area.is_finite() || area == 0. || !overlap.is_finite() {
            return None;
        }
        (overlap / area).min(1.)
    };
    boxes[..4].copy_from_slice(&root);
    boxes[4..8].copy_from_slice(&intersection);
    boxes[8] = ratio;
    boxes[9] = thresholds.partition_point(|value| *value <= ratio) as f64;
    Some(touching)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_measure(hidden: bool, kind: u32) -> i32 {
    NUMBERS.with_borrow_mut(|data| measure(data, hidden, kind).map_or(-1, i32::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canonical(input: &str) -> String {
        serialize(parse(input.as_bytes()).unwrap_or_else(|| panic!("rejected {input:?}")))
    }

    #[test]
    fn generated_codes_and_wasm_buffers_carry_one_complete_initialization() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        let mut step = codes["CALLBACK"];
        for (fact, next) in [
            ("CALLABLE", "DICTIONARY"),
            ("OBJECT", "DELAY"),
            ("UNDEFINED", "ROOT"),
            ("ELEMENT", "ROOT_MARGIN"),
            ("UNDEFINED", "SCROLL_MARGIN"),
            ("UNDEFINED", "THRESHOLD"),
            ("OBJECT", "METHOD"),
            ("CALLABLE", "OPEN"),
            ("OBJECT", "NEXT_METHOD"),
            ("CALLABLE", "NEXT"),
            ("OBJECT", "DONE"),
            ("TRUE", "TRACK_VISIBILITY"),
            ("UNDEFINED", "INITIALIZE"),
        ] {
            step = dui_intersection_step(step, codes[fact], 0.);
            assert_eq!(step, codes[next]);
        }
        let input = b"1in2%";
        assert!(!dui_intersection_text(input.len()).is_null());
        TEXT.with_borrow_mut(|buf| buf.copy_from_slice(input));
        assert!(!dui_intersection_numbers(0).is_null());
        let words = dui_intersection_init(3, 0., false);
        assert_eq!(words, codes["HEADER"] + 1);
        let root = "96px 96px 96px 96px";
        let output = format!("{root}2% 2% 2% 2%");
        TEXT.with_borrow(|buf| assert_eq!(*buf, output.as_bytes()));
        NUMBERS.with_borrow_mut(|buf| {
            assert_eq!(buf[0], root.len() as f64);
            assert_eq!(buf[1], output.len() as f64);
            buf[..12].fill(0.);
        });
        assert_eq!(dui_intersection_measure(false, codes["VIEWPORT"]), 1);
        NUMBERS.with_borrow(|buf| assert_eq!(buf[..4], [-96., -96., 192., 192.]));
    }

    #[test]
    fn css_numeric_tokens_expand_and_serialize_in_side_order() {
        for input in ["", " \t\r\n\x0c", "/* only */", "/* EOF", "-0PX", "+0e1px"] {
            assert_eq!(canonical(input), "0px 0px 0px 0px");
        }
        for (input, expected) in [
            ("-0%", "0% 0% 0% 0%"),
            ("+.5Px", "0px 0px 0px 0px"),
            ("-1e+1px \x0c .25e2%", "-10px 25% -10px 25%"),
            ("12% -1.5px 2px", "12% -2px 2px -2px"),
            ("1%2px+.5%-.25px", "1% 2px 0.5% -1px"),
            ("1px/**/2px/*x*/3%4%/*", "1px 2px 3% 4%"),
            ("1px.5px", "1px 0px 1px 0px"),
            ("1IN 2.54cm 25.4MM 101.6Q", "96px 96px 96px 96px"),
            ("1pc 3pt 72PT 1q", "16px 4px 96px 0px"),
            ("10cm 10mm 10Q 10pt", "377px 37px 9px 13px"),
            ("1cm -1pt 10mm 0.12345678%", "37px -2px 37px 0.123457%"),
            ("1\\70\r\nx 2p\\78  3P\\000058", "1px 2px 3px 2px"),
            (r"1\p\x 2\000050\58  3\51", "1px 2px 2px 2px"),
            (r"1\000069n/**/4\50 t", "96px 5px 96px 5px"),
        ] {
            assert_eq!(canonical(input), expected, "{input:?}");
        }
    }

    #[test]
    fn unsupported_components_never_become_a_valid_prefix() {
        for input in [
            "0",
            "+0",
            "-0",
            "0 0 0 0",
            "1",
            "1.",
            "1.px",
            ".",
            ".px",
            "++1px",
            "-.%",
            "1.e2px",
            "1e+px",
            "1e- px",
            "-1em",
            "1rem",
            "0vw",
            "1fr",
            "1dppx",
            "1px-2px",
            "1px2%",
            "1px_never",
            "2PX😀",
            "2px\0",
            "\u{00a0}1px",
            "1px\u{000b}2px",
            "1px, 2px",
            "1px;",
            "1px !important",
            "1px 2px 3px 4px 5px",
            "calc(1px)",
            "var(--m)",
            "1/*gap*/px",
            "1p/**/x",
            "1 %",
            "1%%",
            "1%px",
            "1px%",
            "NaNpx",
            "infinity%",
            r"1\%",
            r"1p\0",
            r"1p\D800",
            r"1p\110000",
            "1p\\\nx",
            "1p\\",
            r"1p\78 2px",
        ] {
            assert!(parse(input.as_bytes()).is_none(), "accepted {input:?}");
        }
    }

    #[test]
    fn a_failed_conversion_stops_at_the_right_web_idl_step() {
        let step = |action, fact| dui_intersection_step(action, fact, 0.);
        assert_eq!(step(CALLBACK, OBJECT), TYPE_ERROR);
        assert_eq!(step(CALLBACK, CALLABLE), DICTIONARY);
        assert_eq!(step(DICTIONARY, NULL), INITIALIZE);
        assert_eq!(step(DICTIONARY, OTHER), TYPE_ERROR);
        assert_eq!(step(DICTIONARY, CALLABLE), DELAY);
        assert_eq!(step(ROOT, OBJECT), TYPE_ERROR);
        for kind in [NULL, UNDEFINED, ELEMENT, DOCUMENT] {
            assert_eq!(step(ROOT, kind), ROOT_MARGIN);
        }
        assert_eq!(step(THRESHOLD, UNDEFINED), TRACK_VISIBILITY);
        assert_eq!(step(THRESHOLD, OBJECT), METHOD);
        assert_eq!(step(METHOD, NULL), SCALAR);
        for (action, fact) in [
            (METHOD, OTHER),
            (OPEN, NULL),
            (NEXT_METHOD, OBJECT),
            (NEXT, TRUE),
        ] {
            assert_eq!(step(action, fact), TYPE_ERROR);
        }
        assert_eq!(step(DONE, TRUE), TRACK_VISIBILITY);
        assert_eq!(step(DONE, OTHER), VALUE);
        assert_eq!(dui_intersection_step(ITEM, OTHER, -1.), NEXT);
        assert_eq!(dui_intersection_step(SCALAR, OTHER, 2.), TRACK_VISIBILITY);
        for number in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            for action in [ITEM, SCALAR] {
                assert_eq!(dui_intersection_step(action, OTHER, number), TYPE_ERROR);
            }
        }
    }

    #[test]
    fn initialize_parses_both_margins_before_range_check_and_preserves_doubles() {
        let mut values = vec![1f64.next_up()];
        let init = |root: &str, scroll: &str, values: &mut Vec<f64>| {
            let mut text = format!("{root}{scroll}").into_bytes();
            initialize(&mut text, values, root.len(), 0., false)
        };
        assert_eq!(init("em", "em", &mut values), INVALID_ROOT_MARGIN);
        assert_eq!(init("", "em", &mut values), INVALID_SCROLL_MARGIN);
        assert_eq!(init("", "", &mut values), INVALID_RANGE);
        assert_eq!(init("", "", &mut vec![0f64.next_down()]), INVALID_RANGE);
        values.clear();
        assert_eq!(init("", "", &mut values), HEADER + 1);
        assert_eq!(&values[HEADER as usize..], &[0.]);
        let low = 0f64.next_up();
        let high = 1f64.next_down();
        let mut values = vec![1., 0.5, low, high, 0.5, -0.];
        assert_eq!(init("", "", &mut values), HEADER + 6);
        assert_eq!(&values[HEADER as usize..], &[-0., low, 0.5, 0.5, high, 1.]);
        assert!(values[HEADER as usize].is_sign_negative());
    }

    #[test]
    fn long_conversion_and_visibility_floor() {
        for value in [f64::NAN, f64::INFINITY, -0., 4_294_967_296.] {
            assert_eq!(delay(value, false), 0);
        }
        assert_eq!(delay(4_294_967_297.75, false), 1);
        assert_eq!(delay(-4_294_967_297.75, false), -1);
        assert_eq!(delay(2_147_483_648., false), i32::MIN);
        assert_eq!(delay(-2_147_483_649., false), i32::MAX);
        assert_eq!(delay(-1., true), 100);
        assert_eq!(delay(99.99, true), 100);
        assert_eq!(delay(101.75, true), 101);
    }

    fn layout(root: &str, scroll: &str, mut values: Vec<f64>) -> Vec<f64> {
        let mut text = format!("{root}{scroll}").into_bytes();
        assert!(initialize(&mut text, &mut values, root.len(), 0., false) > HEADER);
        values[..12].copy_from_slice(&[
            2., 1., 10., 10., // target
            0., 0., 200., 80., // border
            2., 4., 180., 70., // client
        ]);
        values
    }

    #[test]
    fn only_scrollable_roots_receive_both_margins() {
        let values = layout("10% 1pc 5% -0.25px", "5% 2px", vec![]);
        for (kind, expected) in [
            (NO_CLIP, [1., -20., 215., 110.]),
            (CLIPPED, [3., -14., 195., 97.]),
            (SCROLLPORT, [1., -23., 199., 115.]),
            (VIEWPORT, [-1., -30., 219., 130.]),
        ] {
            let mut data = values.clone();
            assert_eq!(measure(&mut data, false, kind), Some(true));
            assert_eq!(data[..4], expected);
        }
    }

    #[test]
    fn area_ratio_and_threshold_index_include_exact_duplicate_crossings() {
        let values = layout("", "", vec![1., 0.07, 0., 0.07]);
        let mut data = values.clone();
        data[4..8].copy_from_slice(&[11., 4., 100., 100.]);
        assert_eq!(measure(&mut data, false, NO_CLIP), Some(true));
        assert_eq!(data[4..10], [11., 4., 1., 7., 0.07, 3.]);

        for (width, hidden, hit, ratio, index) in [
            (10., false, true, 0., 1.),
            (9., false, false, 0., 1.),
            (0., true, false, 0., 1.),
            (0., false, true, 1., 4.),
        ] {
            let mut data = values.clone();
            data[2] = width;
            if width > 0. {
                data[4] = 12.;
            }
            assert_eq!(measure(&mut data, hidden, NO_CLIP), Some(hit));
            assert_eq!(data[8..10], [ratio, index]);
        }
    }

    #[test]
    fn unproven_clips_missing_client_metrics_and_invalid_boxes_stay_unknown() {
        assert_eq!(clip(b"visible\0visible\0none\0none"), NO_CLIP);
        assert_eq!(clip(b"clip\0clip\0none\0none"), CLIPPED);
        assert_eq!(clip(b"auto\0visible\0none\0none"), SCROLLPORT);
        assert_eq!(clip(b"hidden\0scroll\0none\0none"), SCROLLPORT);
        for facts in [
            "visible\0clip\0none\0none",
            "scroll\0\0none\0none",
            "auto\0auto\0none\0scale(2)",
            "visible\0visible\0circle(50%)\0none",
        ] {
            assert_eq!(clip(facts.as_bytes()), UNRESOLVED);
        }
        let mut data = layout("", "", vec![]);
        for kind in [UNRESOLVED, u32::MAX] {
            assert_eq!(measure(&mut data, false, kind), None);
        }
        for i in 0..12 {
            let mut missing = data.clone();
            missing[i] = f64::NAN;
            assert_eq!(measure(&mut missing, false, SCROLLPORT), None);
        }
        for invalid in ["-60%", "1e400px", "1e400%"] {
            assert_eq!(
                measure(&mut layout(invalid, "", vec![]), false, VIEWPORT),
                None
            );
        }
        assert_eq!(measure(&mut data[..HEADER as usize], false, NO_CLIP), None);
    }
}
