//! Recorded calls in the order of DrawnBitmaps.kt.
#[path = "../look/flat.rs"]
mod flat;
#[expect(dead_code, reason = "only the one-space JSON writer is needed here")]
#[path = "../look/indented.rs"]
mod indented;

use dui_native_map::{
    FactValue as F,
    drawing::calls::{Size, convert},
};

pub const SIZE: Size = Size {
    width: 48.,
    height: 32.,
};

fn call(name: &str, value: F) -> F {
    F::object([
        ("platform", F::Text("Compose".into())),
        (
            "path",
            F::Text(format!("androidx.compose.ui.graphics.{name}")),
        ),
        ("value", value),
    ])
}

fn point(x: f64, y: f64) -> F {
    F::object([("x", F::numeric(x)), ("y", F::numeric(y))])
}

fn rect(left: f64, top: f64, right: f64, bottom: f64) -> F {
    F::object([
        ("left", F::numeric(left)),
        ("top", F::numeric(top)),
        ("right", F::numeric(right)),
        ("bottom", F::numeric(bottom)),
    ])
}

fn drawing(facts: Vec<F>, width: f64, height: f64) -> F {
    F::object([
        ("facts", F::List(facts)),
        ("width", F::numeric(width)),
        ("height", F::numeric(height)),
        ("pixelsPerUnit", F::numeric(1.)),
    ])
}

fn cases() -> [(&'static str, F); 4] {
    let paint = |color: &str| F::object([("color", F::Text(color.into()))]);
    let blue = paint("#0000ffff");
    let bitmap = drawing(
        vec![
            call(
                "Canvas.drawRect",
                F::object([
                    ("rect", rect(0., 0., 40., 20.)),
                    ("paint", paint("#ff0000ff")),
                ]),
            ),
            call(
                "Canvas.drawCircle",
                F::object([
                    ("center", point(30., 10.)),
                    ("radius", F::numeric(8.)),
                    ("paint", blue.clone()),
                ]),
            ),
        ],
        40.,
        20.,
    );
    let layer = drawing(
        vec![call(
            "drawscope.DrawScope.drawRect",
            F::object([("rect", rect(2., 2., 28., 14.)), ("paint", blue)]),
        )],
        30.,
        16.,
    );
    let image = |key, source, at| {
        call(
            "Canvas.drawImage",
            F::object([(key, source), ("point", at), ("paint", F::object([]))]),
        )
    };
    [
        ("bitmap", image("drawing", bitmap.clone(), point(4., 6.))),
        (
            "bitmap-scaled",
            call(
                "Canvas.drawImageRect",
                F::object([
                    ("drawing", bitmap),
                    ("rect", rect(0., 0., 48., 32.)),
                    ("sourceRect", rect(0., 0., 40., 20.)),
                    ("paint", F::object([])),
                ]),
            ),
        ),
        ("layer-bitmap", image("drawing", layer, point(8., 4.))),
        (
            "decoded",
            image("asset", F::Text("decoded.png".into()), point(2., 3.)),
        ),
    ]
}

pub fn converted() -> Result<Vec<(String, F)>, String> {
    let mut rows = Vec::new();
    for (name, fact) in cases() {
        let facts = vec![fact];
        let drawing = convert(&facts, SIZE, None)?;
        // Keep the model's field order through serialization.
        let bytes = serde_json::to_vec(&drawing.commands).map_err(|e| e.to_string())?;
        let commands = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        rows.push((
            name.into(),
            F::object([("facts", F::List(facts)), ("commands", commands)]),
        ));
    }
    Ok(rows)
}

pub fn document(source: &str, cases: Vec<(String, F)>) -> Result<String, String> {
    let size = F::object([
        ("width", F::numeric(SIZE.width)),
        ("height", F::numeric(SIZE.height)),
    ]);
    let record = F::object([
        ("source", F::Text(source.into())),
        ("size", size),
        ("cases", F::Record(cases)),
    ]);
    Ok(indented::json(&record, 1, |_| false)? + "\n")
}
