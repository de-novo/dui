use super::*;
use crate::inputs::{INPUTS, declarations::Action};
use dui_core::source_model::StyleValue;
use serde_json::{Value, json};

fn expand(id: &str, value: Value, options: Value) -> F {
    let (platform, path) = id.split_once('/').expect("qualified name");
    let mut request = json!({"platform":platform,"path":path,"value":value,
        "from":{"text":path},"on":"body","state":"hover"});
    for (k, v) in options.as_object().expect("observations") {
        request[k] = v.clone();
    }
    let fact = serde_json::from_value(request).expect("fact");
    let plan = INPUTS.as_ref().expect("registry").expand(&[fact]);
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].at("from").string("text"), Some(path));
    assert_eq!(plan[0].string("state"), Some("hover"));
    assert_eq!(plan[0].string("on"), Some("body"));
    plan[0].clone()
}

// Use the actual index of the field in its declaring type. Validate the
// output with the same model type used by the portable renderer.
fn write(id: &str, fact: &F, key: &str) -> Option<F> {
    let arg = fact.at("value").field(key)?;
    let writes = defining_rule(id)?.writes.as_ref()?;
    let index = writes.iter().position(|w| w.string("field") == Some(key))?;
    let mut call = arg.clone();
    call.put("input", F::Text(id.into()));
    call.put("index", F::numeric(index as f64));
    call.put("direction", F::Text("ltr".into()));
    let reply = Action::Write.read(&call)?;
    let style = reply.field("style")?;
    assert_eq!(style.string("property"), writes[index].string("property"));
    serde_json::from_value::<StyleValue>(style.at("value").to_json()).expect("typed style");
    style.field("value").cloned()
}

fn rejected(id: &str, value: Value, options: Value) {
    let result = expand(id, value, options);
    assert!(result.has("problem") && !result.has("value"), "{result:?}");
}

#[test]
fn point_measurement_depends_on_the_screen_and_the_field() {
    let id = "Qt/QtQuick.Text";
    let font = json!({"font":{"pointSize":12,"weight":"Font.DemiBold","kerning":false}});
    for (dpi, size) in [(96, 16.), (144, 24.)] {
        let fact = expand(
            id,
            font.clone(),
            json!({"owner":"Text","environment":{"logicalDotsPerInchY":dpi}}),
        );
        let result = write(id, &fact, "font.pointSize").expect("font size");
        assert_eq!(result.string("unit"), Some("dp"));
        assert_eq!(result.at("value").number(), Some(size));
        assert_eq!(
            write(id, &fact, "font.weight")
                .expect("weight")
                .at("value")
                .number(),
            Some(600.)
        );
        assert_eq!(
            fact.at("value")
                .at("font.features")
                .at("value")
                .at("kern")
                .number(),
            Some(0.)
        );
        assert!(write(id, &fact, "font.pixelSize").is_none());
    }
    rejected(id, font, json!({}));
    rejected(
        id,
        json!({"font.pointSize":12}),
        json!({"environment":{"logicalDotsPerInchY":0}}),
    );
    let absent = expand(id, json!({}), json!({}));
    assert!(!absent.has("problem"));
    assert!(write(id, &absent, "font.pointSize").is_none());
}

#[test]
fn receiver_revision_and_group_evidence_are_required() {
    let id = "Qt/QtQuick.TextInput";
    for value in [
        json!({"font":{"weight":"Other.Bold"}}),
        json!({"font":{"pixelSize":2.25}}),
        json!({"font":{"bold":false,"weight":700}}),
        json!({"font":{"family":"Inter"},"font.family":"Other"}),
        json!({"font":{"italic":"true"}}),
        json!({"font":{"pointSize":10,"pixelSize":12}}),
        json!({"wrapMode":"Text.Wrap"}),
        json!({"horizontalAlignment":"TextInput.AlignJustify"}),
        json!({"maximumLineCount":2}),
        json!({"color":"#12345g"}),
        json!({"color":"#+12345"}),
    ] {
        rejected(id, value, json!({}));
    }
    rejected(id, json!({"width":12}), json!({"owner":"QtQuick.Text"}));
    rejected(
        id,
        json!({"font.features":{"kern":1}}),
        json!({"environment":{"qtVersion":"6.5"}}),
    );
    rejected(
        id,
        json!({"font.variableAxes":{"wght":500}}),
        json!({"environment":{"qtVersion":"6.6"}}),
    );
    let valid = expand(
        id,
        json!({"font":{"features":{"kern":0},"kerning":true,"variableAxes":{"wght":500}}}),
        json!({"environment":{"qtVersion":"6.7.0"}}),
    );
    assert_eq!(
        valid
            .at("value")
            .at("font.features")
            .at("value")
            .at("kern")
            .number(),
        Some(0.)
    );
    assert!(write(id, &valid, "font.variableAxes").is_some());
}

#[test]
fn border_alignment_is_a_device_measurement_not_a_font_measurement() {
    let id = "Qt/QtQuick.Rectangle";
    let value = json!({"border":{"width":1,"pixelAligned":true,"color":"#80112233"}});
    rejected(
        id,
        value.clone(),
        json!({"environment":{"logicalDotsPerInchY":96}}),
    );
    let measured = expand(id, value, json!({"environment":{"devicePixelRatio":1.5}}));
    assert_eq!(
        measured.at("value").at("border.width").at("value").number(),
        Some(2. / 1.5)
    );
    assert_eq!(
        write(id, &measured, "border.color")
            .expect("color")
            .string("value"),
        Some("#11223380")
    );
    rejected(
        id,
        json!({"topLeftRadius":5}),
        json!({"environment":{"qtVersion":"6.6"}}),
    );
    let flat = expand(
        id,
        json!({"border.width":1,"border.pixelAligned":false}),
        json!({}),
    );
    assert_eq!(
        write(id, &flat, "border.width")
            .expect("border")
            .at("value")
            .number(),
        Some(1.)
    );
}

#[test]
fn brushes_require_the_requested_dictionary_and_matching_receiver() {
    let id = "WinUI/Controls.Border";
    let v = json!({"Background":{"ThemeResource":"brush"}});
    let dictionaries = json!({"Light":{"brush":"#ff112233"},"Dark":{"brush":{"type":"SolidColorBrush",
        "Color":{"R":4,"G":5,"B":6,"A":128},"Opacity":0.5}}});
    for (scheme, hex) in [("Light", "#112233ff"), ("Dark", "#04050640")] {
        let f = expand(
            id,
            v.clone(),
            json!({"environment":{"requestedTheme":scheme,"themeDictionaries":dictionaries}}),
        );
        assert_eq!(
            write(id, &f, "Background")
                .expect("background")
                .string("value"),
            Some(hex)
        );
    }
    rejected(
        id,
        v.clone(),
        json!({"environment":{"themeDictionaries":dictionaries}}),
    );
    rejected(
        id,
        v,
        json!({"environment":{"requestedTheme":"Dark","themeDictionaries":{"Light":{"brush":"#000000"}}}}),
    );
    rejected(id, json!({"Width":20}), json!({"owner":"QtQuick.Border"}));
    rejected(
        id,
        json!({"Width":20}),
        json!({"environment":{"windowsAppSdkVersion":"1.7"}}),
    );
    rejected(
        id,
        json!({"Background":{"type":"Other.Brush","Color":"#abcdef"}}),
        json!({}),
    );
}

#[test]
fn xaml_edges_and_font_measurements_do_not_cross_types() {
    let id = "WinUI/Controls.Grid";
    let f = expand(
        id,
        json!({"Padding":{"Top":1,"Bottom":2,"Left":0,"Right":4},
        "CornerRadius":3,"RowSpacing":0}),
        json!({}),
    );
    assert_eq!(
        write(id, &f, "Padding.Left")
            .expect("zero")
            .at("value")
            .number(),
        Some(0.)
    );
    assert_eq!(
        write(id, &f, "CornerRadius.BottomRight")
            .expect("corner")
            .at("value")
            .number(),
        Some(3.)
    );
    assert!(write(id, &f, "Margin.Top").is_none());
    rejected(id, json!({"Padding":{"Top":1}}), json!({}));
    rejected(
        id,
        json!({"CornerRadius":4,"CornerRadius.BottomRight":1}),
        json!({}),
    );
    rejected(id, json!({"Padding":1,"FontWeight":800}), json!({}));
    rejected(id, json!({"Height":{"value":6,"unit":"pt"}}), json!({}));
    let id = "WinUI/Controls.TextBlock";
    let text = expand(
        id,
        json!({"CharacterSpacing":-35,"FontWeight":{"Weight":700}}),
        json!({}),
    );
    let spacing = write(id, &text, "CharacterSpacing").expect("spacing");
    assert_eq!(spacing.string("unit"), Some("em"));
    assert_eq!(spacing.at("value").number(), Some(-0.035));
    rejected(id, json!({"CharacterSpacing":0.5}), json!({}));
    rejected(id, json!({"FontStyle":"Other.Italic"}), json!({}));
}

#[test]
fn gradient_stops_share_one_model_and_require_colors() {
    let qt = "Qt/QtQuick.Rectangle";
    let win = "WinUI/Controls.Grid";
    let a = expand(
        qt,
        json!({"color":"#113344","gradient":{"orientation":"Gradient.Horizontal",
        "stops":[{"position":0,"color":"#001122"},{"position":1,"color":"#ffffff"}]}}),
        json!({}),
    );
    assert!(!a.at("value").has("color"));
    let fill = write(qt, &a, "gradient").expect("opaque Qt gradient");
    let brush = json!({"type":"LinearGradientBrush","StartPoint":{"X":0,"Y":0.5},
        "EndPoint":{"X":1,"Y":0.5},"GradientStops":[
        {"Offset":0,"Color":"#001122"},{"Offset":1,"Color":"#ffffff"}]});
    let b = expand(win, json!({"Background":brush}), json!({}));
    assert_eq!(
        write(win, &b, "Background.GradientStops"),
        Some(fill.clone())
    );
    let mut changed = brush.clone();
    changed["GradientStops"][1]["Offset"] = json!(0.75);
    let c = expand(win, json!({"Background":changed}), json!({}));
    let updated = write(win, &c, "Background.GradientStops").expect("changed stop");
    assert_ne!(updated, fill);
    for invalid in [
        json!("#80808080"),
        json!({"type":"SolidColorBrush","Color":"#ffffff"}),
    ] {
        let mut other = brush.clone();
        other["GradientStops"][1]["Color"] = invalid;
        rejected(win, json!({"Background":other}), json!({}));
    }
    let plain = expand(win, json!({"Background":"#001122"}), json!({}));
    assert!(write(win, &plain, "Background.GradientStops").is_none());
    assert!(write(win, &plain, "Background").is_some());
}
