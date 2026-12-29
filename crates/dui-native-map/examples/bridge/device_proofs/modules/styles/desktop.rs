//! Public Qt Quick 6.12.1 and Microsoft.UI.Xaml.Controls 1.8 receivers. The
//! cases go through the Wasm host with the original SDK values.
use super::*;

pub(super) const QT: &str = "Qt/QtQuick.";
pub(super) const WIN: &str = "WinUI/Controls.";
pub(super) const INK: &str = "#804080ff";
pub(super) const BLUE: &str = "#1020ff";
pub(super) fn length(value: f64) -> V {
    json!({"kind":"length","value":num(value),"unit":"dp"})
}
fn fact(input: &str, value: V, options: &V) -> V {
    let (platform, path) = input.split_once('/').expect("platform");
    let file = if platform == "Qt" {
        "view.qml"
    } else {
        "View.xaml"
    };
    let mut fact = json!({
        "platform":platform,"path":path,"value":value,"direction":"ltr",
        "from":{"syntax":"inline","text":input,"location":
            {"file":file,"line":1,"column":2,"start":1,"end":1 + input.len()}}
    });
    for (key, option) in options.as_object().expect("options") {
        fact[key] = option.clone();
    }
    fact
}
/// The written values by property. Nothing may be unresolved.
fn style(row: &V) -> V {
    assert_eq!(row["unresolvedStyle"], json!([]), "{row}");
    items(row, "style")
        .iter()
        .map(|d| {
            let property = d["property"].as_str().expect("property");
            (property.to_owned(), d["value"].clone())
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}
fn gap(row: &V) {
    assert!(!items(row, "unresolvedStyle").is_empty(), "{row}");
    assert!(
        items(row, "style")
            .iter()
            .all(|d| d["value"]["kind"] == "unresolved"),
        "{row}"
    );
}
/// The conversion of one SDK value.
pub(super) fn read(input: impl AsRef<str>, value: V, options: V) -> V {
    convert(vec![vec![fact(input.as_ref(), value, &options)]])
}
/// The styles of conversions that must all succeed.
pub(super) fn styles<const N: usize>(rows: &[V]) -> [V; N] {
    let styles: Vec<V> = rows.iter().map(|row| style(&row[0])).collect();
    styles.try_into().expect("one style for each step")
}
pub(super) fn gaps(checks: &mut Checks, steps: Vec<V>) {
    checks.then(steps, |r| r.iter().for_each(|row| gap(&row[0])));
}

fn qt_gradient(color: &str) -> V {
    ordered! {
        "orientation": "Gradient.Horizontal",
        "stops": json!([{"position":0,"color":color},{"position":1,"color":"#ffffff"}]),
    }
}
fn win_gradient(color: &str, end_y: f64, more: Option<(&str, &str)>) -> V {
    let mut members = vec![
        ("type", json!("LinearGradientBrush")),
        ("StartPoint", json!({"X":0,"Y":0.5})),
        ("EndPoint", json!({"X":1,"Y":num(end_y)})),
        (
            "GradientStops",
            json!([{"Offset":0,"Color":color},{"Offset":1,"Color":"#ffffff"}]),
        ),
    ];
    members.extend(more.map(|(key, value)| (key, json!(value))));
    object(members)
}

/// Two real values of one field. No type earns credit for an unrelated member
/// left behind when the field under test is removed.
fn pair(input: &str, key: &str) -> [V; 2] {
    let owner = input.rsplit('.').next().expect("owner");
    let words = |a: &str, b: &str| [json!(a), json!(b)];
    match key {
        "color" | "border.color" | "Foreground" | "Background" | "BorderBrush" => words(INK, BLUE),
        "gradient" => [qt_gradient(BLUE), qt_gradient("#00ff00")],
        "Background.GradientStops" => [
            win_gradient(BLUE, 0.5, None),
            win_gradient("#00ff00", 0.5, None),
        ],
        "horizontalAlignment" => {
            ["AlignLeft", "AlignRight"].map(|name| json!(format!("{owner}.{name}")))
        }
        "wrapMode" => ["NoWrap", "WrapAnywhere"].map(|name| json!(format!("{owner}.{name}"))),
        "TextAlignment" => words("TextAlignment.Center", "TextAlignment.Right"),
        "TextWrapping" => words("TextWrapping.NoWrap", "TextWrapping.Wrap"),
        "Orientation" => words("Orientation.Horizontal", "Orientation.Vertical"),
        "fillMode" => words("Image.PreserveAspectCrop", "Image.PreserveAspectFit"),
        "Stretch" => words("Stretch.UniformToFill", "Stretch.Uniform"),
        "font.family" | "FontFamily" => words("Inter", "Noto Sans"),
        "FontWeight" => [json!({"Weight":500}), json!({"Weight":700})],
        "font.weight" => words("Font.Medium", "Font.Bold"),
        "font.capitalization" => words("Font.AllLowercase", "Font.AllUppercase"),
        "font.features" => [json!({"kern":1}), json!({"kern":0})],
        "font.variableAxes" => [json!({"wght":410}), json!({"wght":640})],
        "FontStyle" => words("Normal", "Italic"),
        "smooth" | "font.bold" | "font.italic" | "font.underline" | "font.strikeout" => {
            [json!(true), json!(false)]
        }
        _ => [json!(2), json!(4)],
    }
}
/// The input fields that one write reads.
fn keys_of(write: &V) -> Vec<&str> {
    match write["field"].as_str().filter(|field| !field.is_empty()) {
        Some(field) => vec![field],
        None => write["fields"]
            .as_object()
            .into_iter()
            .flat_map(|fields| fields.values())
            .map(|field| field.as_str().expect("field"))
            .collect(),
    }
}
/// The properties that one input field may write.
fn properties_of(writes: &[V], key: &str) -> Vec<String> {
    let mut names: Vec<String> = writes
        .iter()
        .filter(|write| {
            let grouped = write["fields"].as_object();
            write["field"] == key
                || grouped.is_some_and(|fields| fields.values().any(|field| field == key))
        })
        .map(|write| write["property"].as_str().expect("property").to_owned())
        .collect();
    names.sort_unstable();
    names
}

#[test]
fn each_desktop_field_changes_its_own_output_and_disappears_on_removal() {
    let registry: V = serde_json::from_str(include_str!(
        "../../../../../../../rules/input/native.v1.json"
    ))
    .expect("registry");
    let of = |library: &str| {
        items(&registry, "entries")
            .iter()
            .filter(|e| e["input"].as_str().expect("input").starts_with(library))
            .count()
    };
    assert!(of(QT) > 0);
    assert!(of(WIN) > 0);
    let mut checks = Checks::default();
    for entry in items(&registry, "entries") {
        let input = entry["input"].as_str().expect("input");
        if !input.starts_with(QT) && !input.starts_with(WIN) {
            continue;
        }
        let writes = entry["writes"].as_array().expect("writes");
        let keys: std::collections::BTreeSet<&str> = writes.iter().flat_map(keys_of).collect();
        assert!(!keys.is_empty(), "{input}");
        let owner = input.rsplit('.').next().expect("owner");
        for key in keys {
            let [a, b] = pair(input, key);
            let options = json!({"environment":{"devicePixelRatio":2,"logicalDotsPerInchY":96}});
            let arg = |item: V| fact(input, json!({ key: item }), &options);
            let original = arg(a.clone());
            let from = original["from"].clone();
            let elements = [
                original,
                arg(b),
                fact(input, json!({}), &json!({})),
                arg(json!({"value":a,"unit":"not-a-unit"})),
                arg(json!({"invalid":"wrong type"})),
                fact(
                    input,
                    json!({ key: a }),
                    &with(&options, "owner", format!("Other.{owner}")),
                ),
            ];
            let label = format!("{input} {key}");
            let properties = properties_of(writes, key);
            checks.then(
                vec![convert(elements.map(|fact| vec![fact]).into())],
                move |r| {
                    let rows = r[0].as_array().expect("rows");
                    assert_eq!(rows.len(), 6);
                    assert_eq!(style(&rows[2]), json!({}), "{label}");
                    assert_ne!(style(&rows[0]), style(&rows[1]), "{label}");
                    for row in &rows[..2] {
                        let mut written: Vec<_> = items(row, "style")
                            .iter()
                            .map(|d| d["property"].as_str().expect("property"))
                            .collect();
                        written.sort_unstable();
                        assert_eq!(written, properties, "{label}");
                        for item in items(row, "style") {
                            assert_eq!(item["from"], from, "{label}");
                        }
                    }
                    rows[3..].iter().for_each(gap);
                },
            );
        }
    }
    checks.finish();
}

#[test]
fn qt_and_win_ui_solids_gradients_and_image_scaling_share_model_values() {
    let rectangle = format!("{QT}Rectangle");
    let border = format!("{WIN}Border");
    let mut checks = Checks::default();
    checks.then(
        vec![
            read(
                &rectangle,
                ordered! {
                    "color": INK,
                    "radius": 7,
                    "topLeftRadius": 3,
                    "border": json!({"color":BLUE}),
                },
                json!({}),
            ),
            read(
                &border,
                ordered! {
                    "Background": json!({"type":"SolidColorBrush","Color":{"A":128,"R":64,"G":128,"B":255}}),
                    "BorderBrush": BLUE,
                    "CornerRadius": json!({"TopLeft":3,"TopRight":7,"BottomRight":7,"BottomLeft":7}),
                },
                json!({}),
            ),
        ],
        |r| {
            let [a, b] = styles(r);
            assert_eq!(a, b);
            assert_eq!(a["background"], json!({"kind":"color","value":"#4080ff80"}));
            assert_eq!(a["borderTopLeftRadius"], length(3.0));
            assert_eq!(a["borderTopRightRadius"], length(7.0));
        },
    );
    checks.then(
        vec![
            read(
                &rectangle,
                ordered! {"gradient": qt_gradient(BLUE), "color": INK},
                json!({}),
            ),
            read(
                &border,
                json!({ "Background": win_gradient(BLUE, 0.5, None) }),
                json!({}),
            ),
        ],
        |r| {
            let [fills, other] = styles(r);
            let keys: Vec<_> = fills.as_object().expect("styles").keys().collect();
            assert_eq!(keys, ["fillLayers"]);
            assert_eq!(fills, other);
        },
    );
    checks.then(
        vec![
            read(
                format!("{QT}Image"),
                json!({"fillMode":"Image.PreserveAspectCrop"}),
                json!({}),
            ),
            read(
                format!("{WIN}Image"),
                json!({"Stretch":"UniformToFill"}),
                json!({}),
            ),
        ],
        |r| {
            let [qt, win] = styles(r);
            assert_eq!(qt, win);
        },
    );
    gaps(
        &mut checks,
        [
            win_gradient(BLUE, 0.5, Some(("SpreadMethod", "Repeat"))),
            win_gradient(INK, 0.5, None),
            win_gradient(BLUE, 1.0, None),
        ]
        .map(|brush| read(&border, json!({ "Background": brush }), json!({})))
        .into(),
    );
    checks.finish();
}

/// One text style on a named part in one state, with its own source.
#[test]
fn a_font_effect_stays_on_its_part_and_state() {
    let input = fact(
        &format!("{QT}Text"),
        json!({"font":{"underline":true,"strikeout":true}}),
        &json!({"on":"caption","state":"hover"}),
    );
    let mut checks = Checks::default();
    checks.then(vec![convert(vec![vec![input.clone()]])], move |r| {
        assert_eq!(r[0][0]["style"], json!([]));
        let part = items(&r[0][0], "parts").first().expect("part");
        assert_eq!(part["on"], "caption");
        assert_eq!(part["state"], "hover");
        assert_eq!(
            part["style"],
            json!([{"property":"textDecorationLine",
                "value":{"kind":"keyword","value":"underline line-through"},
                "from":input["from"]}])
        );
    });
    checks.finish();
}
