//! The document worker passes its OS argument vector as NUL-separated
//! UTF-16. The host owns the strings, path resolution and Number conversion.
//! Return indices into argv so a path never needs a Unicode round trip.
use super::utf16;

#[derive(Clone, Copy)]
enum Kind {
    Value,
    Flag,
    LocalModule,
    ShellScripts,
    Positive(f64),
    Caller,
    Input,
}

use Kind::{Caller, Flag, Input, LocalModule, Positive, ShellScripts, Value};
const SERVED: &str = "--served";
const FIELDS: &[(&str, &str, Kind)] = &[
    ("html", "--html", Value),
    ("root", "--root", Value),
    ("out", "--out", Value),
    ("project", "--project-root", Value),
    ("url", "--base-url", Value),
    ("width", "--width", Positive(1440.)),
    ("height", "--height", Positive(920.)),
    ("now", "--fixed-now", Input),
    ("seed", "--seed", Input),
    ("state", "--state-json", Value),
    ("module", "--module", LocalModule),
    ("bootstrap", "--bootstrap-js", Value),
    ("measurements", "--measurements", Value),
    ("probe", "--probe-global", Value),
    ("cap", "--heap-cap-bytes", Positive(0.)),
    ("document", "--document-scripts", Flag),
    ("served", SERVED, Flag),
    ("address", "--served-address", Value),
    ("caller", "--caller", Caller),
    ("follow", "--follow", Flag),
    ("opened", "--opened-with", Value),
    ("classic", "--shell-classic-scripts", ShellScripts),
    ("resize", "--resize-measurement", Flag),
];

/// The binding names and indices come from the same table as the parser.
pub fn keys() -> std::collections::BTreeMap<&'static str, usize> {
    FIELDS
        .iter()
        .enumerate()
        .map(|(i, &(key, _, _))| (key, i))
        .collect()
}

/// Keep the first exact match, even if it was also the preceding option's
/// value. A flag in the final position is present but has no following value.
fn find(args: &[u16], name: &str) -> Option<(usize, bool)> {
    let mut words = args.split(|c| *c == 0).enumerate();
    let (i, _) = words.find(|(_, item)| item.iter().copied().eq(name.encode_utf16()))?;
    Some((i, words.next().is_some()))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_document_argument(key: usize) -> i32 {
    let Some(&(.., name, kind)) = FIELDS.get(key) else {
        return -1;
    };
    utf16::read(|args| {
        let found = find(args, name);
        let served = || find(args, SERVED).is_some();
        match kind {
            Flag => i32::from(found.is_some()),
            ShellScripts => i32::from(found.is_some() || served()),
            LocalModule if served() => -1,
            Value | LocalModule | Positive(_) | Caller | Input => match found {
                Some((i, true)) => (i + 1) as i32,
                _ => -1,
            },
        }
    })
}

/// JS accepts radix prefixes, fractional inputs, NaN and infinity. Apply
/// the positive finite restriction only to limits, dimensions and parent PID.
#[unsafe(no_mangle)]
pub extern "C" fn dui_document_number(key: usize, number: f64, fallback: f64) -> f64 {
    let valid = number.is_finite() && number > 0.;
    match FIELDS.get(key).map(|f| f.2) {
        Some(Positive(limit)) if !valid => limit,
        Some(Caller) if !valid => fallback,
        Some(Input) if dui_document_argument(key) < 0 => fallback,
        Some(Input | Positive(_) | Caller) => number,
        Some(Value | Flag | LocalModule | ShellScripts) | None => f64::NAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_keys_are_unique_and_exact() {
        let keys = keys();
        assert_eq!(keys.len(), FIELDS.len());
        for &(key, name, kind) in FIELDS {
            utf16::write(&format!("node\0worker\0{name}x\0x\0{name}\0\0{name}\0last"));
            let first = dui_document_argument(keys[key]);
            assert_eq!(
                first,
                if matches!(kind, Flag | ShellScripts) {
                    1
                } else {
                    5
                }
            );
        }
        assert_eq!(dui_document_argument(usize::MAX), -1);
    }

    #[test]
    fn the_served_switch_changes_only_the_expected_modes() {
        let id = keys();
        utf16::write("--module\0app.js\0--served-address\0localhost\0--opened-with\0open.json");
        assert_eq!(dui_document_argument(id["module"]), 1);
        assert_eq!(dui_document_argument(id["classic"]), 0);
        assert_eq!(dui_document_argument(id["opened"]), 5);
        utf16::write("--module\0app.js\0--follow\0--served");
        assert_eq!(dui_document_argument(id["module"]), -1);
        assert_eq!(dui_document_argument(id["classic"]), 1);
        assert_eq!(dui_document_argument(id["follow"]), 1);
        assert_eq!(dui_document_argument(id["document"]), 0);
        assert_eq!(dui_document_argument(id["opened"]), -1);
    }

    #[test]
    fn limit_fallbacks_are_distinct_from_absent_seed_and_epoch() {
        let id = keys();
        utf16::write("--seed\0invalid\0--fixed-now");
        for n in [0., -0.5, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert_eq!(dui_document_number(id["width"], n, 7.), 1440.);
            assert_eq!(dui_document_number(id["height"], n, 7.), 920.);
            assert_eq!(dui_document_number(id["cap"], n, 7.), 0.);
            assert_eq!(dui_document_number(id["caller"], n, 7.), 7.);
        }
        assert_eq!(dui_document_number(id["width"], 1.25, 0.), 1.25);
        assert_eq!(dui_document_number(id["now"], f64::NAN, 200.), 200.);
        assert!(dui_document_number(id["seed"], f64::NAN, 9.).is_nan());
    }
}
