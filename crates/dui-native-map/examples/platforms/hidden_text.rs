//! A password field shows signs in place of its text, in every look.
use super::*;

fn parts_of(part: impl Js) -> V {
    let part = json!(part);
    cat(&[
        json!([part]),
        flat(&each_of(&or(&part["parts"], &json!([])).clone(), |v| {
            parts_of(v)
        })),
    ])
}
#[test]
fn the_text_of_a_password_field_is_hidden_in_every_look_that_draws() {
    let mut found = Map::new();
    let folder = "rules/controls";
    for file in std::fs::read_dir(root().join(folder)).expect("looks") {
        let name = file.expect("look").file_name();
        let name = name.to_str().expect("file name");
        let Some(look) = name.strip_suffix(".v1.json") else {
            continue;
        };
        if look.starts_with("bindings") {
            continue;
        }
        let field = &read(&format!("{folder}/{name}"))["controls"]["password-field"];
        if !known(field) {
            continue;
        }
        let texts = keep(&parts_of(&field["root"]), |part| part["slot"] == "text");
        let mask = |part: &V| {
            let plain = find(&part["when"], |state| state["if"][0] == "!styled:textMask");
            or(&part["style"]["textMask"], &plain["style"]["textMask"]).clone()
        };
        found.insert(look.to_owned(), each_of(&texts, mask));
    }
    assert!(found.len() > 5);
    for (look, masks) in &found {
        for mask in list(masks) {
            assert!(mask == "disc" || mask == "\"●\"", "{look}: {mask}");
        }
    }
}

#[test]
fn a_gtk_password_field_has_its_eye_only_when_the_app_asks_for_it() {
    fn plain(given: impl Js) -> V {
        let given = json!(given);
        control_tree(json!({"platform": "gtk", "type": "GtkPasswordEntry", "location": {"file": "app", "line": 1, "column": 1}, "arguments": with(json!({"text": "abc"}), given.clone())}))["control"]["numbers"].clone()
    }
    same!(json!([plain(json!({})), plain(json!({"show-peek-icon": false})), plain(json!({"show-peek-icon": true}))]), [{"plain": 1}, {"plain": 1}, undef()]);
}

fn shown(platform: impl Js, type_: impl Js, given: impl Js, environment: impl Js) -> V {
    let made2 = control_tree(
        json!({"platform": platform, "type": type_, "location": {"file": "app", "line": 1, "column": 1}, "arguments": given, "environment": environment}),
    );
    let children = or(&made2["children"], &json!([])).clone();
    let style = or(&made2["style"], &json!([])).clone();
    json!([
        children[0]["parts"][0]["value"],
        find_last(&style, |row3| row3["property"] == "textMask")["value"]["value"]
    ])
}
#[test]
fn the_last_letter_shows_for_a_moment_where_the_system_or_the_app() {
    fn compose(given: impl Js, environment: impl Js) -> V {
        let given = json!(given);
        shown(
            "compose",
            "SecureTextField",
            with(json!({"text": "abc"}), given.clone()),
            &environment,
        )
    }
    let just = json!({"millisecondsSinceLastKey": 200});
    same!(compose(json!({}), &just), ["••c", "none"]);
    same!(
        compose(json!({}), json!({"millisecondsSinceLastKey": 1500})),
        ["abc", undef()]
    );
    same!(
        compose(
            json!({}),
            with(just.clone(), json!({"TEXT_SHOW_PASSWORD": 0}))
        ),
        ["abc", undef()]
    );
    same!(
        compose(
            json!({"textObfuscationMode": "TextObfuscationMode.RevealLastTyped"}),
            with(just.clone(), json!({"TEXT_SHOW_PASSWORD": 0}))
        ),
        ["••c", "none"]
    );
    same!(
        compose(
            json!({"textObfuscationMode": "TextObfuscationMode.Hidden"}),
            &just
        ),
        ["abc", undef()]
    );
    let gtk = |timeout: V| {
        shown(
            "gtk",
            "GtkPasswordEntry",
            json!({"text": "abc"}),
            with(
                just.clone(),
                json!({"gtk-entry-password-hint-timeout": timeout}),
            ),
        )
    };
    same!(
        json!([gtk(json!(600)), gtk(json!(0))]),
        [["●●c", "none"], ["abc", undef()]]
    );
}

#[test]
fn the_app_chooses_the_sign_or_shows_the_password() {
    fn compose(type_: impl Js, given: impl Js) -> V {
        let given = json!(given);
        shown(
            "compose",
            &type_,
            with(json!({"text": "abc"}), given.clone()),
            undef(),
        )
    }
    let made4 = json!([{"textObfuscationCharacter": "*"}, {"textObfuscationMode": "TextObfuscationMode.Visible"}]);
    same!(compose("SecureTextField", &made4[0]), ["abc", r#""*""#]);
    same!(
        compose("SecureTextField", with(made4[0].clone(), made4[1].clone())),
        ["abc", "none"]
    );
    fn flutter(given: impl Js) -> V {
        let given = json!(given);
        shown("flutter", "material.TextField", with(json!({"controller": {"type": "TextEditingController", "arguments": {"text": "abc"}}}), given.clone()), undef())[1].clone()
    }
    same!(
        json!([
            flutter(json!({"obscureText": true})),
            flutter(json!({"obscureText": true, "obscuringCharacter": "*"})),
            flutter(json!({"obscuringCharacter": "*"}))
        ]),
        ["disc", r#""*""#, undef()]
    );
    same!(
        json!([
            compose("BasicSecureTextField", &made4[0])[0],
            compose("BasicSecureTextField", &made4[1])[0]
        ]),
        ["***", "abc"]
    );
}
