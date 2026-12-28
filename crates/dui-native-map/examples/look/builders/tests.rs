use super::*;
use std::{cell::RefCell, collections::BTreeMap};

struct Recorded {
    cases: F,
    tokens: RefCell<BTreeMap<String, F>>,
}

impl Measurements for Recorded {
    fn glyph(&self, _: &str, _: F) -> Read<()> {
        Ok(())
    }
    fn system_tint(&self) -> Read<(F, String)> {
        Ok((F::object([("light", text("#007aff"))]), "#ffffff".into()))
    }
    fn decoration_color(&self) -> Read<String> {
        Ok("$calendarDecoration".into())
    }
    fn case(&self, id: &str, _paths: &[&str]) -> Read<F> {
        self.cases
            .field(id)
            .cloned()
            .ok_or_else(|| format!("no measured case {id}"))
    }
    fn labeled_case(&self, id: &str, paths: &[&str], _: &[&str]) -> Read<F> {
        self.case(id, paths)
    }
    fn color(&self, token: &str, _: &str, _: &str) -> Read<String> {
        Ok(format!("${token}"))
    }
    fn ink_of_mac(&self) -> Read<String> {
        Ok("#000000".to_owned())
    }
    fn system_background(&self) -> Read<String> {
        Ok("#ffffff".to_owned())
    }
    fn color_field(&self, token: &str, id: &str, name: &str, _: &str) -> Read<String> {
        self.color(token, id, name)
    }
    fn tint(&self, token: &str, id: &str, probe: &str) -> Read<String> {
        self.color(token, id, probe)
    }
    fn add(&self, token: &str, entry: F) -> Read<()> {
        self.tokens.borrow_mut().insert(token.to_owned(), entry);
        Ok(())
    }
    fn ink(&self, token: &str, _: &F) -> Read<String> {
        Ok(format!("${token}"))
    }
}

#[test]
fn measured_catalyst_geometry_colors_and_text() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/uikit.v1.json");
    let measured: F =
        serde_json::from_slice(&std::fs::read(file).expect("read Catalyst measurements"))
            .expect("decode measurements");
    let f = Recorded {
        cases: measured.at("cases").clone(),
        tokens: RefCell::default(),
    };
    let root = |kind: &str| build(&f, kind).expect("build control").at("root").clone();
    assert_eq!(
        root("text-label").at("style").string("color"),
        Some("$label")
    );
    assert_eq!(
        root("link").at("parts").items()[1].string("slot"),
        Some("label")
    );
    assert_eq!(root("divider").at("style").at("height").number(), Some(1.));
    assert_eq!(
        f.tokens.borrow()["dividerLine"].string("light"),
        Some("#3b3b414a")
    );
    assert_eq!(
        f.tokens.borrow()["dividerLine"].string("dark"),
        Some("#53535899")
    );
    let group = root("group-box");
    assert_eq!(group.at("style").at("borderRadius").number(), Some(8.1));
    assert_eq!(
        group.at("parts").items()[0]
            .at("style")
            .at("marginBottom")
            .number(),
        Some(11.)
    );
    let page = root("page");
    assert_eq!(
        page.at("parts").items()[3]
            .at("style")
            .at("bottom")
            .number(),
        Some(12.)
    );
    assert_eq!(
        page.at("when").items()[0]
            .at("style")
            .at("paddingStart")
            .number(),
        Some(286.)
    );
    assert_eq!(
        root("text-area").at("when").items()[0]
            .at("style")
            .string("letterSpacing"),
        Some("0.0181em")
    );
    assert_eq!(
        f.tokens.borrow()["selectedText"].string("dark"),
        Some("$selectionTint/0.35")
    );
    let field = root("text-field");
    assert_eq!(field.at("style").at("borderRadius").number(), Some(6.83));
    let secret = root("password-field");
    let mask = secret.at("parts").items()[3].at("parts").items()[0].at("style");
    for (key, v) in [
        ("fontSize", 38.76),
        ("letterSpacing", -6.48),
        ("marginStart", -3.07),
        ("top", -3.82),
    ] {
        assert_eq!(mask.at(key).number(), Some(v));
    }
    assert_eq!(mask.string("textMask"), Some("disc"));
    let picker = root("picker-wheel");
    let rows = &picker.at("parts").items()[1].at("parts").items()[0];
    assert_eq!(rows.at("when").items().len(), 14);
    let date = root("date-picker");
    let columns = &date.at("parts").items()[3];
    assert_eq!(root("calendar").at("parts").items().len(), 3);
    assert_eq!(root("calendar-decoration").at("parts").items().len(), 3);
    assert_eq!(columns.at("parts").items().len(), 8);
    assert_eq!(columns.at("parts").items()[4].at("parts").items().len(), 5);
    let state = root("empty-state");
    for (i, n) in [(0, 15.), (1, 8.), (5, -7.)] {
        assert_eq!(
            state.at("parts").items()[i]
                .at("style")
                .at("marginBottom")
                .number(),
            Some(n)
        );
    }
}

#[test]
fn missing_measurements_are_not_empty_controls() {
    let f = Recorded {
        cases: F::object([]),
        tokens: RefCell::default(),
    };
    for (kind, id) in [
        ("text-field", "text-field"),
        ("password-field", "text-field"),
        ("page", "tab-sidebar"),
        ("group-box", "group-box"),
        ("text-area", "text-area"),
        ("empty-state", "empty-state"),
        ("divider", "divider"),
    ] {
        assert_eq!(build(&f, kind), Err(format!("no measured case {id}")));
    }
    assert!(f.tokens.borrow().is_empty());
}
