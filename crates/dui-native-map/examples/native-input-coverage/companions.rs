//! A removal can change a sibling's output. Check the actual values in isolation
//! and in combination, without letting any of these probes earn coverage.
use super::{CONVERT, Result, inputs::fact, node};
use serde_json::{Value, json};

struct Probe {
    facts: Vec<Value>,
    expected: Value,
    gaps: &'static [&'static str],
}

// Only the named properties are under test. A null expectation requires absence.
fn probe(facts: &[&Value], expected: Value) -> Probe {
    Probe {
        facts: facts
            .iter()
            .map(|v| {
                let mut fact = (*v).clone();
                fact["from"]["text"] = fact["path"].clone();
                fact
            })
            .collect(),
        expected,
        gaps: &[],
    }
}

fn grid(out: &mut Vec<Probe>) -> Result<()> {
    let width = fact(
        "Android/R.attr.columnWidth",
        json!({"value":80,"unit":"dp"}),
    )?;
    let fixed = fact("Android/R.attr.stretchMode", json!({"value":"none"}))?;
    let count = fact("Android/R.attr.numColumns", json!({"value":2}))?;
    // GridView.NO_STRETCH needs a fixed size. It is numColumns that
    // establishes the grid, even without a width in the default stretch mode.
    let track = json!({"value":80,"unit":"dp"});
    let grid = json!({"display":{"kind":"keyword","value":"grid"}});
    let mut sized = grid.clone();
    sized["gridTemplateColumns"] = json!({"kind":"tracks","tracks":[track,track]});
    let absent = json!({"display":null,"gridTemplateColumns":null});
    out.push(probe(&[&width, &fixed, &count], sized));
    out.push(probe(&[&count], grid));
    out.push(probe(&[&width], absent.clone()));
    out.push(Probe {
        gaps: &["R.attr.numColumns"],
        ..probe(&[&fixed, &count], absent)
    });
    Ok(())
}

fn facade(out: &mut Vec<Probe>) -> Result<()> {
    let shadow = fact("WinUI/UIElement.Shadow", json!({"value":"ThemeShadow"}))?;
    let by = fact(
        "WinUI/UIElement.Translation",
        json!({"value":{"x":0,"y":0,"z":32}}),
    )?;
    let matrix = json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 4, 7, 0, 1]);
    let transform = fact("WinUI/UIElement.TransformMatrix", json!({"value":matrix}))?;
    let dp = |n| json!({"kind":"length","unit":"dp","value":n});
    let zero = json!({"kind":"length","unit":"px","value":0});
    // The local origin is a group convention. Only a ThemeShadow reads
    // Translation.Z as depth. A transform alone does not cast a shadow.
    let mut expected = json!({"transformOriginX":zero,"transformOriginY":zero,"elevation":null,
        "transform":{"kind":"transforms","operations":[{"matrix3d":matrix}]}});
    out.push(probe(&[&transform], expected.clone()));
    let xy = json!({"unit":"dp","value":0});
    expected["transform"]["operations"] =
        json!([{"translate":{"x":xy,"y":xy,"z":{"unit":"dp","value":32}}}]);
    out.push(probe(&[&by], expected.clone()));
    expected["elevation"] = dp(32);
    out.push(probe(&[&shadow, &by], expected.clone()));
    out.push(probe(&[&by, &shadow], expected));
    out.push(probe(
        &[&shadow],
        json!({"elevation":dp(0),"transform":null,
        "transformOriginX":null,"transformOriginY":null}),
    ));
    let absent = json!({"transform":null,"transformOriginX":null,"transformOriginY":null});
    out.push(probe(&[], absent.clone()));
    out.push(Probe {
        gaps: &["UIElement.TransformMatrix", "UIElement.Translation"],
        ..probe(&[&transform, &by], absent)
    });
    Ok(())
}

fn backgrounds(out: &mut Vec<Probe>) -> Result<()> {
    let clip = fact(
        "GTK/Gtk.background-clip",
        json!({"value":["padding-box","content-box"]}),
    )?;
    let repeat = fact("GTK/Gtk.background-repeat", json!({"value":["no-repeat"]}))?;
    // GTK 4 follows CSS Backgrounds 3. The color takes the clip of the
    // bottom layer after repeating or truncating the list of boxes.
    let color_box = |name: &str| json!({"backgroundClip":{"kind":"keyword","value":name}});
    out.push(probe(&[&clip], color_box("padding-box")));
    out.push(probe(&[&repeat, &clip], color_box("padding-box")));
    for (count, name) in [(1, "padding-box"), (2, "content-box"), (3, "padding-box")] {
        let paints = vec![json!({"color":[255,0,0,255]}); count];
        let images = fact("GTK/Gtk.background-image", json!({"value":paints}))?;
        out.push(probe(&[&images, &repeat, &clip], color_box(name)));
        out.push(probe(&[&images, &repeat], json!({"backgroundClip":null})));
    }
    Ok(())
}

fn layers(out: &mut Vec<Probe>) -> Result<()> {
    let layer = |value| {
        fact(
            "Compose/androidx.compose.ui.graphics.GraphicsLayerModifierKt.graphicsLayer",
            json!({"value":value,"direction":"ltr"}),
        )
    };
    let mut args = json!({"alpha":{"value":0.5},"shadowElevation":{"value":6,"unit":"dp"},
        "shape":{"value":"CircleShape"}});
    let whole = json!({"kind":"keyword","value":"whole"});
    let off = json!({"elevationUnderBox":null,"overflowClipRadius":null});
    let shadow = json!({"elevationUnderBox":whole,"overflowClipRadius":null});
    // graphicsLayer clips the intermediate picture to the rectangular layer
    // bounds, independently of the rounded outline used to cast its shadow.
    let mut faded = shadow.clone();
    faded["overflowClipRadius"] = json!({"kind":"length","unit":"px","value":0});
    out.push(probe(&[&layer(args.clone())?], faded.clone()));
    out.push(probe(&[], off.clone()));
    for (field, value, expected) in [
        ("alpha", json!({"value":1}), &off),
        ("shadowElevation", json!({"value":0,"unit":"dp"}), &off),
        ("shape", json!({"value":"RectangleShape"}), &shadow),
        ("clip", json!({"value":true}), &shadow),
        (
            "compositingStrategy",
            json!({"value":"ModulateAlpha"}),
            &shadow,
        ),
    ] {
        let mut control = args.clone();
        control[field] = value;
        out.push(probe(&[&layer(control)?], expected.clone()));
    }
    for (shape, unit, values) in [
        ("RoundedCornerShape", "percent", [30; 4]),
        ("RoundedCornerShape", "percent", [50; 4]),
        ("RoundedCornerShape", "dp", [1, 2, 3, 4]),
        ("CutCornerShape", "dp", [1, 2, 3, 4]),
    ] {
        let [a, b, c, d] = values.map(|value| json!({"value":value,"unit":unit}));
        args["shape"] = json!({"value":{"shape":shape,"corners":{
            "topStart":a,"topEnd":b,"bottomStart":c,"bottomEnd":d}}});
        out.push(probe(&[&layer(args.clone())?], faded.clone()));
    }
    // A path outline has no corner radii to override, even at a known size.
    args["shape"] = json!({"api":"androidx.compose.material3.MaterialShapesKt.toShape",
        "args":{"receiver":{"api":"androidx.compose.material3.MaterialShapes.Companion.Heart"}}});
    let mut heart = layer(args)?;
    out.push(probe(&[&heart], shadow.clone()));
    heart["size"] = json!({"width":{"value":148,"unit":"dp"},"height":{"value":74,"unit":"dp"}});
    out.push(probe(&[&heart], shadow));
    Ok(())
}

pub fn check() -> Result<()> {
    let mut probes = Vec::new();
    grid(&mut probes)?;
    facade(&mut probes)?;
    backgrounds(&mut probes)?;
    layers(&mut probes)?;
    let batch: Vec<_> = probes.iter().map(|p| &p.facts).collect();
    let results: Vec<Value> = node(CONVERT, &serde_json::to_vec(&batch)?)?;
    assert_eq!(results.len(), probes.len());
    for (probe, result) in probes.iter().zip(results) {
        let style = result["style"].as_array().ok_or("missing root style")?;
        let gaps = result["unresolvedStyle"]
            .as_array()
            .ok_or("missing diagnostics")?;
        let paths: Vec<_> = gaps.iter().map(|g| &g["text"]).collect();
        assert_eq!(paths, probe.gaps, "{:?}: {gaps:?}", probe.facts);
        for (name, expected) in probe.expected.as_object().ok_or("expected properties")? {
            let actual = style
                .iter()
                .rfind(|d| d["property"] == *name)
                .map(|d| &d["value"]);
            assert_eq!(
                actual,
                (!expected.is_null()).then_some(expected),
                "{name}: {:?}",
                probe.facts
            );
        }
    }
    Ok(())
}
