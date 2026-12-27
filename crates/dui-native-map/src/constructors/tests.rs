use super::*;

fn read(action: Action, src: &str) -> Option<F> {
    action.read(&serde_json::from_str(src).expect("constructor request"))
}

#[test]
fn binding_keeps_the_order_of_remaining_arguments_before_renames_and_defaults() {
    let plan=read(Action::Bind,r#"{"given":["width","x","height"],"names":{"size":"width"},"defaults":{"size":22,"top":0},"points":["size","top"],"scalars":["width"]}"#).expect("bindings");
    let names: Vec<_> = plan.pairs().iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["x", "height", "size", "top"]);
    assert_eq!(plan.at("size").string("source"), Some("width"));
    assert!(flag(plan.at("size"), "points"));
    assert!(flag(plan.at("top"), "points"));
}
#[test]
fn a_named_system_face_needs_an_observed_size() {
    let f = r#"{"make":"textStyle","platform":"iOS","args":{"style":{"value":"body"}}}"#;
    assert_eq!(
        read(Action::Font, f).expect("reason").string("reason"),
        Some("The text style depends on the environment: contentSize")
    );
    let unknown = f.replace("body", "not-a-style");
    assert!(read(Action::Font, &unknown).is_none());
}
#[test]
fn malformed_meshes_do_not_acquire_missing_colors() {
    let f = r#"{"make":"meshGradient","args":{"width":{"value":2},"height":{"value":2},"points":{"value":[[0,0],[1,0],[0,1],[1,1]]},"colors":{"value":[]}}}"#;
    assert_eq!(read(Action::Make, f), None);
}
#[test]
fn an_unavailable_face_is_not_selected_from_an_empty_list() {
    assert!(read(Action::Picker, r#"{"name":"Sans 12","fonts":[]}"#).is_none());
    assert_eq!(
        read(Action::Picker, r#"{"name":"Sans 12"}"#)
            .expect("size")
            .at("size"),
        &num(12.)
    );
}
#[test]
fn style_overload_keeps_problem_members_in_place() {
    let plan=read(Action::Fit,r#"{"known":["style.color"],"root":{"id":0,"record":true,"members":{"style":{"id":1,"problem":true}}}}"#).expect("fit");
    assert_eq!(plan.at("fields").at("style"), &num(1.));
}

#[test]
fn gtk_separators_match_the_source_reader() {
    let name = text("Gothic\u{85}Heavy\u{85}0");
    let fonts = F::List(vec![text("Gothic Heavy")]);
    let picker =
        |name: F| Action::Picker.read(&F::object([("name", name), ("fonts", fonts.clone())]));
    let font = Action::Description.read(&name).expect("family");
    assert_eq!(font.at("family"), &name);
    assert_eq!(font.string("style"), Some(""));
    assert!(!font.has("size"));
    assert!(picker(name).is_none());
    for space in ['\u{feff}', '\u{a0}'] {
        let name = text(&format!("{space}Gothic{space}Heavy{space}0{space}"));
        let font = Action::Description.read(&name).expect("description");
        assert_eq!(font.string("family"), Some("Gothic"));
        assert_eq!(font.string("style"), Some("Heavy"));
        assert_eq!(picker(name).expect("matching row").at("size"), &num(0.));
    }
}

#[test]
fn desktop_font_parsing_keeps_named_values_scoped_to_their_sdk() {
    let api = "AppKit.NSBezierPath.LineCapStyle.round";
    let resolve = |platform: &str| {
        Action::Named
            .read(&F::object([
                ("platform", text(platform)),
                ("api", text(api)),
            ]))
            .expect("SDK lookup")
    };
    assert_eq!(resolve("macOS").string("value"), Some("round"));
    assert_eq!(
        resolve("GTK").string("reason"),
        Some("Unknown SDK value AppKit.NSBezierPath.LineCapStyle.round")
    );
    let font = read(Action::Picker, r#"{"name":"Sans Bold 12"}"#).expect("GTK font");
    assert_eq!(font.at("size").number(), Some(12.));
}
