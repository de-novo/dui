use super::{F, Value, entry, json, read};

const BOX: &str = "foundation.layout.BoxKt.Box";
const CLIP: &str = "ui.draw.ClipKt.clip";
const SIZE: &str = "foundation.layout.SizeKt.size";

fn field(class: &str, part: &str, value: Value, owner: &str) -> Value {
    json!({
        "platform":"Compose","path":format!("androidx.compose.{class}.{part}"),
        "owner":format!("androidx.compose.{owner}"),"value":value,
        "from":{"text":"resolved call"}
    })
}

fn member(fact: Value) -> F {
    let (_, part) = fact["path"]
        .as_str()
        .expect("path")
        .rsplit_once('.')
        .expect("member");
    entry(part, fact.clone())
}

fn outcome(rows: &[Value], key: &str) -> Value {
    rows.iter()
        .find(|row| row["property"] == key)
        .expect("property")["value"]
        .clone()
}

#[test]
fn a_resolved_alignment_follows_the_consuming_scope_and_axis() {
    let kind = "composeBias";
    let class = "ui.BiasAlignment";
    for (owner, x, y) in [
        (BOX, "justifyItems", "alignItems"),
        (
            "foundation.layout.BoxScope.align",
            "justifySelf",
            "alignSelf",
        ),
    ] {
        let horizontal = member(field(class, "horizontalBias", json!(-1), owner));
        let vertical = member(field(class, "verticalBias", json!(1), owner));
        let rows = read(kind, &[vertical.clone(), horizontal.clone()]).expect("both axes");
        assert_eq!(rows.len(), 2);
        assert_eq!(outcome(&rows, x)["value"], "start");
        assert_eq!(outcome(&rows, y)["value"], "end");
        assert!(read(kind, std::slice::from_ref(&horizontal)).is_none());
        assert!(read(kind, &[horizontal.clone(), horizontal]).is_none());
        let half = member(field(class, "horizontalBias", json!(0.5), owner));
        assert!(read(kind, &[half, vertical]).is_none());
    }
    let vertical = "ui.BiasAlignment.Vertical";
    let center = |owner| member(field(vertical, "bias", json!(0), owner));
    let selected = read(kind, &[center("foundation.layout.RowKt.Row")]).expect("vertical");
    assert_eq!(outcome(&selected, "alignItems")["value"], "center");
    for owner in [
        BOX,
        "foundation.layout.ColumnKt.Column",
        "app.RowKt.Row",
        SIZE,
    ] {
        assert!(read(kind, &[center(owner)]).is_none(), "{owner}");
    }
}

#[test]
fn absolute_alignment_needs_direction_only_on_a_horizontal_nonzero_bias() {
    let mut v = field(
        "ui.BiasAbsoluteAlignment.Horizontal",
        "bias",
        json!(-1),
        "foundation.layout.ColumnScope.align",
    );
    assert!(read("composeBias", &[member(v.clone())]).is_none());
    for (direction, result) in [("ltr", "start"), ("rtl", "end")] {
        v["direction"] = json!(direction);
        let rows = read("composeBias", &[member(v.clone())]).expect("directed");
        assert_eq!(outcome(&rows, "alignSelf")["value"], result);
    }
    v.as_object_mut().expect("record").remove("direction");
    v["value"] = json!(0);
    let center = read("composeBias", &[member(v)]).expect("undirected center");
    assert_eq!(outcome(&center, "alignSelf")["value"], "center");
}

#[test]
fn a_dp_size_is_atomic_across_owners_units_and_source_ranges() {
    let kind = "composeDpSize";
    for owner in [SIZE, "foundation.layout.SizeKt.requiredSize"] {
        let dp = |key, n: i32| {
            let mut f = field("ui.unit.DpSize", key, json!(n), owner);
            f["unit"] = json!("dp");
            f
        };
        let w = dp("width", 0);
        let h = dp("height", 12);
        let row = |f| read(kind, &[member(h.clone()), member(f)]);
        let result = row(w.clone()).expect("complete pair");
        assert_eq!(outcome(&result, "width")["value"].as_f64(), Some(0.));
        assert_eq!(outcome(&result, "height")["value"].as_f64(), Some(12.));
        assert!(read(kind, &[member(h.clone())]).is_none());
        for (key, bad) in [
            ("value", json!(-1)),
            ("unit", json!("sp")),
            ("owner", json!("app.Widget")),
            ("path", json!("app.DpSize.width")),
            ("from", json!({"text":"other"})),
            ("problem", json!("unresolved")),
            ("platform", json!("Android")),
        ] {
            let mut f = w.clone();
            f[key] = bad;
            assert!(row(f).is_none(), "{key}");
        }
    }
}

#[test]
fn a_physical_outline_has_one_target_and_does_not_mirror_with_direction() {
    let kind = "composeShapeResult";
    let rect = json!({"left":1,"top":2,"right":14,"bottom":8});
    let shape =
        json!({"shape":"Outline","outline":{"roundRect":{"rect":rect,"radii":[{"x":1,"y":2}]}}});
    for (owner, prop) in [
        (CLIP, "clipShape"),
        ("foundation.BackgroundKt.background", "boxShape"),
    ] {
        let mut f = field(
            "foundation.shape.RoundedCornerShape",
            "createOutline",
            shape.clone(),
            owner,
        );
        let sample = |v| read(kind, &[member(v)]);
        let expected = sample(f.clone()).expect("resolved outline");
        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0]["property"], prop);
        f["direction"] = json!("rtl");
        assert_eq!(sample(f.clone()), Some(expected));
        for (key, bad) in [
            (
                "owner",
                json!("androidx.compose.foundation.layout.BoxKt.Box"),
            ),
            (
                "path",
                json!("androidx.compose.foundation.shape.CutCornerShape.createOutline"),
            ),
            ("unit", json!("dp")),
        ] {
            let mut v = f.clone();
            v[key] = bad;
            assert!(sample(v).is_none(), "{key}");
        }
        let mut v = f.clone();
        v["value"]["outline"]["roundRect"]["rect"]["width"] = json!(13);
        assert!(sample(v).is_none());
        f["value"]["outline"]["roundRect"]["radii"][0]["x"] = json!(-1);
        assert!(sample(f).is_none());
    }
}
