//! The same evidence feeds the live card and a reopened model.
use crate::expanded::read_expanded;
use crate::fixture::{run_static_expand, write_static_fixture};

#[test]
fn only_an_unsupported_call_marks_the_saved_card() {
    for (script, expected) in [
        (
            "window.scrollTo(0,0); window.scrollBy(0,0); window.scroll(0,0); window.focus(); window.blur(); window.moveTo(0,0); window.moveBy(0,0); window.resizeTo(720,480); window.resizeBy(0,0);",
            vec![],
        ),
        (
            "void ('EyeDropper' in window); void window.EyeDropper; void document.createElement('form').submit;",
            vec![],
        ),
        (
            "window.scrollTo(0,0); const form = document.body.appendChild(document.createElement('form')); form.submit(); form.submit();",
            vec!["Not supported here: HTMLFormElement.submit"],
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let model = dui_core::source_model::SourceModel::from_document(&read_expanded(&out))
            .expect("executed model");
        assert_eq!(model.undrawn_content(), expected);
        if !expected.is_empty() {
            assert_eq!(
                response["execution"]["verification"]["reason"],
                "unsupported-browser-api"
            );
        }
    }
}
