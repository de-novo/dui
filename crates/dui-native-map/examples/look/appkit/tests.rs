use super::*;

fn measured() -> F {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../rules/controls/measured/appkit.v1.json"
    );
    let source = std::fs::read(path).expect("measured file");
    serde_json::from_slice(&source).expect("measured facts")
}
/// The measured file with another value at a path of names.
fn with(measured: &F, path: &[&str], value: Option<F>) -> F {
    let mut out = measured.clone();
    match path {
        [last] => match value {
            Some(value) => out.put(last, value),
            None => out = without(&out, &[*last]),
        },
        [first, rest @ ..] => out.put(first, with(measured.at(first), rest, value)),
        [] => {}
    }
    out
}

#[test]
fn a_size_names_only_what_it_changes() {
    let own = sized(|size| {
        let height = if size == "mini" { 16 } else { 24 };
        let gap = (size == "extraLarge").then_some(4);
        Ok(obj! { height: height, width: 8, gap: gap })
    })
    .expect("sizes");
    assert_eq!(own.regular, obj! { height: 24, width: 8 });
    let mini = rule(["size:mini"], obj! { height: 16 });
    let largest = rule(["size:extra-large"], obj! { gap: 4 });
    assert_eq!(own.entries, [mini, largest]);
    assert_eq!(plain(&own.entries), ["small", "regular", "large"]);
    assert_eq!(
        own.under(&["pressed", "checked"])[0].at("if"),
        &arr!["pressed", "checked", "size:mini"]
    );
    assert_eq!(only("regular"), "!size:mini|small|large|extra-large");
}

#[test]
fn a_mark_at_the_end_is_placed_from_the_end() {
    let f = &Facts::new(&obj! {}, None);
    let m = obj! { x: 10.25, y: 3.5, width: 4.5, height: 5 };
    let shape = || obj! { viewBox: "", d: "M0 0" };
    let start = placed(f, "start", &m, shape(), At::Start(Rect::ZERO)).expect("place");
    assert_eq!(
        start,
        obj! { position: "absolute", left: 10, top: 3, width: 5, height: 6 }
    );
    let end = placed(f, "end", &m, shape(), At::End(20.)).expect("place");
    assert_eq!(
        end,
        obj! { position: "absolute", right: 5, top: 3, width: 5, height: 6 }
    );
    let view = |name: &str| f.glyphs().at(name).string("viewBox").map(str::to_owned);
    assert_eq!(view("start").as_deref(), Some("-0.25 -0.5 5 6"));
    assert_eq!(view("end").as_deref(), Some("-0.25 -0.5 5 6"));
}

#[test]
fn what_the_host_did_not_measure_is_named() {
    let measured = measured();
    let error = |path: &[&str], value: Option<F>| {
        table(&with(&measured, path, value)).expect_err("a damaged file")
    };
    assert_eq!(
        error(&["cases", "checkbox-regular"], None),
        "checkbox: no measured case checkbox-regular"
    );
    assert_eq!(
        error(&["colors", "linkColor"], None),
        "linkColor: missing text field light"
    );
    assert_eq!(
        error(&["fonts", "systemFontSize", "regular"], None),
        "missing numeric field regular"
    );
    let points = error(&["cases", "navigation-bar-swiftui-wide", "points"], None);
    assert!(
        points.ends_with("navigation-bar-swiftui-wide shows no shadow over and under 8 to 44"),
        "{points}"
    );
    let shadows = ["cases", "switch-regular", "scenes", "light", "shadows"];
    let error = error(&shadows, Some(arr![]));
    assert!(error.starts_with("switch: switch-regular casts"), "{error}");
}

#[test]
fn the_fill_of_a_button_is_proved_in_an_alert() {
    let measured = measured();
    let path = [
        "cases",
        "alert-dialog",
        "scenes",
        "light-inactive",
        "measured",
        "action",
    ];
    let error = table(&with(&measured, &path, Some(text("#ff0000")))).expect_err("another fill");
    assert!(
        error.starts_with("buttonFill is not #000000") && error.ends_with("which shows #ff0000"),
        "{error}"
    );
}

#[test]
fn a_color_that_is_like_another_follows_it() {
    let colors = obj! { linkColor: obj! { light: "#0000ff", dark: "#8888ff" } };
    let f = &Facts::new(&obj! { colors: colors }, None);
    f.add_pair("fill", &["#eeeeee".into(), "#333333".into()], "measured")
        .expect("token");
    assert_eq!(like(f, "ownFill", "$fill").as_deref(), Ok("$ownFill"));
    let fill = f.token("fill").expect("token");
    fill.borrow_mut().put("light", text("#00000011"));
    let own = f.token("ownFill").expect("token");
    assert_eq!(own.borrow().string("light"), Some("#00000011"));
    assert_eq!(like(f, "ownLink", "$link").as_deref(), Ok("$ownLink"));
    let own = f.token("ownLink").expect("token");
    assert_eq!(own.borrow().string("source"), Some("colors"));
    assert!(like(f, "other", "$nothing").is_err());
}
