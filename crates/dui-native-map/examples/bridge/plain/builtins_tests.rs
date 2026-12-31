//! The answers that Node 24 gives to the same questions.
use super::*;

fn shown(made: Outcome) -> String {
    made.map_or_else(|error| string_value(js_string(error)), string_value)
}

#[test]
fn a_middle_goes_to_the_larger_number() {
    let cases = [
        (1.005, 2., "1.00"),
        (2.5, 0., "3"),
        (-1.45, 1., "-1.4"),
        (9.995, 2., "9.99"),
        (99.5, 0., "100"),
        (-0.001, 2., "-0.00"),
        (-0., 1., "0.0"),
        (1e21, 2., "1e+21"),
        (0.5, 0., "1"),
        (1234.5678, 3., "1234.568"),
        (f64::NAN, 2., "NaN"),
    ];
    for (number, digits, wanted) in cases {
        let made = builtins::fixed(numeric(number), numeric(digits));
        assert_eq!(shown(made), wanted, "{number} with {digits}");
    }
    let refused = shown(builtins::fixed(numeric(1.), numeric(101.)));
    assert!(refused.contains("between 0 and 100"), "{refused}");
}
#[test]
fn a_number_ends_where_its_text_goes_on() {
    let cases = [
        ("12px", 12.),
        (" -3.5e2x", -350.),
        (".5", 0.5),
        ("5.", 5.),
        ("1e", 1.),
        ("1e+", 1.),
        ("-.5", -0.5),
        ("+7", 7.),
        ("-Infinityx", f64::NEG_INFINITY),
        ("\u{a0}8", 8.),
        ("1_0", 1.),
        ("0x10", 0.),
    ];
    for (given, wanted) in cases {
        let made = builtins::parse_float(text(given)).map(as_number);
        assert!(made.is_ok_and(|made| made == wanted), "{given:?}");
    }
    let none = builtins::parse_float(text("abc")).map(as_number);
    assert!(none.is_ok_and(f64::is_nan));
}
#[test]
fn a_cut_counts_from_either_end() {
    let three = list(&[numeric(1.), numeric(2.), numeric(3.)]);
    let four = text("abcd");
    let nil = builtins::nil();
    let cases = [
        (three, numeric(-2.), NONE, "2,3"),
        (three, numeric(1.), numeric(-1.), "2"),
        (three, numeric(2.), numeric(1.), ""),
        (four, numeric(-9.), numeric(2.), "ab"),
        (four, numeric(1.9), NONE, "bcd"),
        (four, numeric(f64::NAN), nil, ""),
    ];
    for (place, (source, start, end, wanted)) in cases.into_iter().enumerate() {
        let made = builtins::cut(source, start, end).map(js_string);
        assert_eq!(shown(made), wanted, "case {place}");
    }
}
#[test]
fn a_host_keeps_only_a_port_that_is_not_the_usual_one() {
    let cases = [
        ("https://a.example:8080/x", "a.example:8080"),
        ("https://a.example:443/x", "a.example"),
        ("HTTP://B.Example/", "b.example"),
        ("no link", ""),
        ("mailto:a@b.example", ""),
        ("https://[::1]:3/", "[::1]:3"),
    ];
    for (link, wanted) in cases {
        assert_eq!(shown(builtins::url_host(text(link))), wanted, "{link}");
    }
}
#[test]
fn a_sign_of_several_code_points_counts_once() {
    for (given, wanted) in [
        ("", 0.),
        ("ab", 2.),
        ("e\u{301}\u{1f468}\u{200d}\u{1f469}", 2.),
    ] {
        let made = builtins::graphemes(text(given)).map(as_number);
        assert!(made.is_ok_and(|made| made == wanted), "{given:?}");
    }
}
