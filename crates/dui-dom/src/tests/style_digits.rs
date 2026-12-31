use super::*;

#[test]
fn a_transform_and_an_opacity_read_with_six_digits() {
    start("<p></p>");
    let paragraph = query("p");
    let style = get(paragraph, "style").object().expect("style");
    // The first five are the values that Chrome 159 gave in #3276.
    for (name, given, read) in [
        (
            "transform",
            "translateY(19.93812345px)",
            "translateY(19.9381px)",
        ),
        (
            "transform",
            "translateX(123.456789px)",
            "translateX(123.457px)",
        ),
        ("transform", "scale(0.123456789)", "scale(0.123457)"),
        ("transform", "rotate(12.3456789deg)", "rotate(12.3457deg)"),
        ("opacity", "0.123456789", "0.123457"),
        // Several numbers and several functions.
        (
            "transform",
            "translateX(123.456789px) rotate(12.3456789deg)",
            "translateX(123.457px) rotate(12.3457deg)",
        ),
        (
            "transform",
            "matrix(0.123456789, 0, 0, 1, 12.3456789, 3)",
            "matrix(0.123457, 0, 0, 1, 12.3457, 3)",
        ),
        (
            "transform",
            "translate(12.3456789%, 1.23456789rem)",
            "translate(12.3457%, 1.23457rem)",
        ),
        // Nothing to round.
        (
            "transform",
            "translateX(10px) scale(1.5)",
            "translateX(10px) scale(1.5)",
        ),
        ("transform", "none", "none"),
        ("opacity", "0.5", "0.5"),
        // A variable keeps the whole value as it was written.
        (
            "transform",
            "translateX(var(--a)) scale(0.123456789)",
            "translateX(var(--a)) scale(0.123456789)",
        ),
    ] {
        set(style, "cssText", "".into());
        set(style, name, given.into());
        assert_eq!(get(style, name), read.into(), "{given}");
        assert_eq!(get(style, "cssText"), format!("{name}: {read};").into());
        let value = call(style, "getPropertyValue", &[name.into()]);
        assert_eq!(value, Ok(read.into()));
        let removed = call(style, "removeProperty", &[name.into()]);
        assert_eq!(removed, Ok(read.into()));
    }
}

/// With the numbers of the text that is read, the fifth would be 28.9591.
#[test]
fn a_computed_matrix_multiplies_every_digit() {
    start("<p style='transform:scale(0.123456789) translateX(234.567891px)'></p>");
    let style = call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(query("p")), Value::Undefined],
    );
    let style = style.expect("an answer").object().expect("style");
    let matrix = "matrix(0.123457, 0, 0, 0.123457, 28.959, 0)";
    assert_eq!(get(style, "transform"), matrix.into());
}
