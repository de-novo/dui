//! Resolved Apple SDK fields against the whole declarations of the same value.
use super::*;

fn source(file: &str) -> V {
    json!({"syntax":"inline","text":"style","location":place(file, 5)})
}
fn from() -> V {
    source("View.swift")
}
fn fact(input: &str, value: V) -> V {
    let (platform, path) = input.split_once('/').expect("platform");
    json!({"platform":platform,"path":path,"value":value,"from":from()})
}
fn with_value(fields: &[V], index: usize, value: V) -> Vec<V> {
    let mut next = fields.to_vec();
    next[index]["value"] = value;
    next
}
/// Nothing is drawn, and the gap is reported.
fn only_gaps(row: &V) {
    assert_eq!(row["style"], json!([]), "{row}");
    assert!(!items(row, "unresolvedStyle").is_empty(), "{row}");
}

/// The fields together equal the whole. Any broken set of fields draws nothing.
fn parity(checks: &mut Checks, fields: &[V], whole: V, count: usize) {
    let reversed: Vec<V> = fields.iter().rev().cloned().collect();
    checks.then(
        vec![convert(vec![vec![whole]]), convert(vec![reversed])],
        move |r| {
            let expected = &r[0][0];
            assert_eq!(expected["unresolvedStyle"], json!([]));
            let writes = items(expected, "style");
            assert_eq!(writes.len(), count);
            for style in writes {
                assert_eq!(style["from"], from());
            }
            assert_eq!(&r[1][0], expected);
        },
    );
    let changed = |key: &str, value: V| {
        let mut next = fields.to_vec();
        next[0] = with(&next[0], key, value);
        next
    };
    let mut failures: Vec<Vec<V>> = (0..fields.len())
        .map(|i| {
            let mut fewer = fields.to_vec();
            fewer.remove(i);
            fewer
        })
        .collect();
    failures.extend((0..fields.len()).map(|i| with_value(fields, i, json!(false))));
    failures.push(changed("from", source("Other.swift")));
    failures.push(changed("unit", json!("px")));
    failures.push([fields, &fields[..1]].concat());
    let total = failures.len();
    checks.then(vec![convert(failures)], move |r| {
        let rows = r[0].as_array().expect("rows");
        assert_eq!(rows.len(), total);
        rows.iter().for_each(only_gaps);
    });
    checks.then(
        vec![convert(vec![changed("state", json!("selected"))])],
        |r| {
            let split = &r[0][0];
            only_gaps(split);
            let part = items(split, "parts").first().expect("part");
            assert_eq!(part["style"], json!([]));
            assert_eq!(part["unresolvedStyle"][0]["location"], from()["location"]);
        },
    );
}

/// One fact for each cell of a matrix. Each row letter names one row.
fn cells(name: &str, rows: &str, values: &[f64]) -> Vec<V> {
    let width = values.len() / rows.len();
    let prefix = if rows == "rgba" { "" } else { "m" };
    values
        .iter()
        .enumerate()
        .map(|(i, &value)| {
            let row = &rows[i / width..=i / width];
            let column = i % width + 1;
            fact(&format!("iOS/{name}.{prefix}{row}{column}"), num(value))
        })
        .collect()
}
fn member(fact: &V) -> &str {
    let path = fact["path"].as_str().expect("path");
    path.rsplit('.').next().expect("member")
}

#[test]
fn transforms_preserve_perspective_translation_and_origin() {
    let matrix = [
        1.0, 0.0, 0.0, 0.125, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -4.0, 7.0, 0.0, 1.0,
    ];
    let layer = cells("QuartzCore.CATransform3D", "1234", &matrix);
    let mut checks = Checks::default();
    let whole: Vec<V> = matrix.iter().map(|&n| num(n)).collect();
    parity(
        &mut checks,
        &layer,
        fact("iOS/QuartzCore.CALayer.transform", json!(whole)),
        1,
    );
    let labels: String = layer.iter().map(|f| format!("{}:", member(f))).collect();
    let args = layer
        .iter()
        .map(|f| (member(f), plain(f["value"].clone())))
        .collect();
    let transform =
        json!({"api":format!("QuartzCore.CATransform3D.init({labels})"),"args":object(args)});
    let projection =
        json!({"api":"SwiftUICore.ProjectionTransform.init(_:)","args":{"m":{"value":transform}}});
    parity(
        &mut checks,
        &cells(
            "SwiftUICore.ProjectionTransform",
            "123",
            &[1.0, 0.0, 0.125, 0.0, 1.0, 0.0, -4.0, 7.0, 1.0],
        ),
        fact(
            "iOS/SwiftUI.View.projectionEffect(_:)",
            json!({"transform":{"value":projection}}),
        ),
        3,
    );
    checks.finish();
}

#[test]
fn color_matrix_fields_include_all_four_biases_and_the_alpha_row() {
    let fields = cells(
        "SwiftUICore.ColorMatrix",
        "rgba",
        &[
            0.5, 0.0, 0.0, 0.0, 0.1, 0.0, 0.75, 0.0, 0.0, 0.2, 0.0, 0.0, 1.0, 0.0, -0.1, 0.0, 0.0,
            0.0, 1.0, 0.25,
        ],
    );
    let matrix = fields
        .iter()
        .map(|f| (member(f), f["value"].clone()))
        .collect();
    let mut checks = Checks::default();
    parity(
        &mut checks,
        &fields,
        fact(
            "iOS/SwiftUICore.GraphicsContext.Filter.colorMatrix(_:)",
            object(matrix),
        ),
        1,
    );
    checks.then(
        vec![convert(vec![with_value(&fields, 0, json!(0.75))])],
        |r| {
            let operations = items(&r[0][0]["style"][0]["value"], "operations");
            assert_eq!(operations[0]["values"][0], 0.75);
        },
    );
    checks.finish();
}

#[test]
fn a_shadow_needs_the_offset_blur_and_color_from_one_toolkit_and_declaration() {
    let offset = || json!({"width":-2,"height":4});
    let color = || json!([32, 64, 128, 255]);
    let fields = |name: &str| {
        vec![
            fact(&format!("{name}.shadowColor"), color()),
            with(
                &fact(&format!("{name}.shadowBlurRadius"), json!(3)),
                "unit",
                "dp",
            ),
            with(
                &fact(&format!("{name}.shadowOffset"), offset()),
                "unit",
                "dp",
            ),
        ]
    };
    let shadow = ordered! {
        "shadowOffset": offset(),
        "shadowBlurRadius": 3,
        "shadowColor": color(),
    };
    let whole = with(
        &fact("iOS/UIKit.NSAttributedString.Key.shadow", shadow),
        "unit",
        "dp",
    );
    let ui = fields("iOS/UIKit.NSShadow");
    let app = fields("macOS/AppKit.NSShadow");
    let mut checks = Checks::default();
    for group in [&ui, &app] {
        parity(&mut checks, group, whole.clone(), 1);
        checks.then(vec![convert(vec![with_value(group, 1, json!(0))])], |r| {
            let layers = items(&r[0][0]["style"][0]["value"], "layers");
            assert_eq!(layers[0]["blur"]["value"], 0);
        });
    }
    checks.then(
        vec![convert(vec![vec![
            ui[0].clone(),
            app[1].clone(),
            app[2].clone(),
        ]])],
        |r| only_gaps(&r[0][0]),
    );
    checks.finish();
}
