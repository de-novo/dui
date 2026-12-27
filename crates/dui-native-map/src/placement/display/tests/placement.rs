use super::*;

#[test]
fn primary_anchor_uses_the_exact_bar_threshold_and_secondary_is_lazy() {
    let mut v = json!({"rule":{"margin":8,"at":"anchor","bar":44,"distance":{"above":8,"below":20},"gives":"at"},
        "area":{"width":200,"height":300},"own":{"width":80,"height":40},"top":12,"bottom":0,
        "first":{"x":10,"y":80}});
    let primary = run("selectionToolbar", v.clone());
    assert_eq!(
        primary,
        json!([{"path":"at.left","value":8,"unit":"dp"},{"path":"at.top","value":32,"unit":"dp"}])
    );
    v["first"]["y"] = json!(79);
    assert_eq!(run("selectionToolbar", v.clone())["needSecond"], true);
    v["second"] = Value::Null;
    assert_eq!(
        run("selectionToolbar", v.clone())["error"],
        "The facts do not include the point below the selection"
    );
    v["second"] = json!({"x":198,"y":96});
    let below = run("selectionToolbar", v);
    assert_eq!(below[0]["value"], 112);
    assert_eq!(below[1]["value"], 116);
}

#[test]
fn desktop_anchor_and_mobile_arrow_use_different_horizontal_limits() {
    let mut v = json!({"rule":{"at":"corner","margin":8,"gives":"pos"},"area":{"width":200,"height":300},
        "own":{"width":60,"height":30},"top":20,"bottom":70,"first":{"x":180,"y":280}});
    let desktop = run("selectionToolbar", v.clone());
    assert_eq!(desktop[0]["value"], 132);
    assert_eq!(desktop[1]["value"], 192);
    v["rule"]["at"] = json!("below");
    v["rule"]["arrow"] = json!(26);
    v["left"] = json!(2);
    v["right"] = json!(40);
    assert_eq!(run("selectionToolbar", v)[0]["value"], 104);
}

#[test]
fn page_fill_does_not_reset_shrink_but_a_fixed_zero_does() {
    let mut v =
        json!({"path":"pager","gives":{"size":"height","fill":"fillHeight","shrink":"shrink"}});
    let fill = run("pages", v.clone());
    assert_eq!(
        fill,
        json!([{"path":"pager","original":true},{"path":"fillHeight","on":"page","value":{"fraction":{"value":1}}}])
    );
    v["page"] = json!({"value":"Fill"});
    assert_eq!(run("pages", v.clone()), fill);
    v["page"] = json!({"value":{"pageSize":{"value":0}}});
    let fixed = run("pages", v.clone());
    assert_eq!(
        fixed[1],
        json!({"path":"height","value":0,"unit":"dp","on":"page"})
    );
    assert_eq!(fixed[2], json!({"path":"shrink","value":0,"on":"page"}));
    v["page"] = Value::Null;
    assert_eq!(run("pages", v)["error"], "pageSize is not one number");
}

#[test]
fn tab_and_layout_bind_both_results_or_report_the_missing_value() {
    let mut v =
        json!({"gives":{"width":"w","offset":"move"},"index":2,"name":"tab","matchContent":true});
    assert_eq!(run("tabPlace", v.clone())["measure"], "tab@tab-3");
    v["tab"] = json!({"left":8,"width":50});
    assert_eq!(
        run("tabPlace", v.clone())["error"],
        "contentWidth is not one number"
    );
    v["tab"]["contentWidth"] = json!(21);
    let mark = run("tabPlace", v);
    assert_eq!(mark[0]["value"], 21);
    assert_eq!(mark[1]["value"]["x"]["value"], 22.5);
    let mut input = json!({"path":"app","on":"part","gives":{"size":"box","offset":"move"},"result":{"width":8,"height":6,"x":3}});
    assert!(run("layoutResult", input.clone())["error"].is_string());
    input["result"]["y"] = json!(-1);
    let rows = run("layoutResult", input);
    assert_eq!(rows[0]["path"], "box");
    assert_eq!(rows[1]["on"], "part");
    assert_eq!(rows[1]["value"]["y"]["value"], -1);
}

#[test]
fn fit_uses_absolute_edges_and_popup_clipping_depends_on_the_screen() {
    let input = json!({"width":100,"height":80,"rulers":{"left":20,"top":12},"gives":{"fill":"full","padding":"pad"}});
    let inside = run("fitInside", input.clone());
    assert_eq!(inside[0]["path"], "full");
    assert_eq!(inside[1]["direction"], "ltr");
    assert_eq!(inside[1]["value"]["left"]["value"], 20);
    assert_eq!(run("fitOutside", input)[1]["value"]["right"]["value"], 80);
    let mut v = json!({"gives":"move","x":105,"y":-3});
    assert_eq!(run("popupPlace", v.clone())[0]["value"]["y"]["value"], -3);
    v["screen"] = json!({"width":100,"height":80});
    v["popup"] = json!({"width":30,"height":12});
    assert_eq!(run("popupPlace", v)[0]["value"]["x"]["value"], 70);
    assert!(run("windowWidth", json!({"enabled":false})).is_null());
    assert_eq!(
        run("windowWidth", json!({"enabled":true,"name":"preferred"}))["error"],
        "preferred is not one number"
    );
    let aligned = run(
        "alignPlace",
        json!({"path":"align","gives":"move","input":{"result":{"x":2,"y":6}}}),
    );
    assert_eq!(aligned[0]["on"], "content");
}

#[test]
fn insets_and_density_distinguish_absence_zero_and_sign() {
    let v = json!({"edges":["vertical","start"],"direction":"rtl","values":{"right":[8,2],"top":[0,20],"bottom":[1,0]}});
    let sides = run("insets", v);
    assert_eq!(sides["right"]["value"], 8);
    assert!(sides.get("left").is_none());
    let line = |density| {
        run(
            "hairline",
            json!({"lines":["width"],"path":"width","density":density}),
        )
    };
    assert_eq!(line(json!(2))["value"], 0.5);
    assert_eq!(line(json!("-0"))["value"]["$dimension"], "-Infinity");
    assert_eq!(
        run("hairline", json!({"lines":["width"],"path":"other"}))["value"],
        0
    );
    assert_eq!(
        run(
            "shiftOfAscent",
            json!({"share":0.5,"density":2,"ascent":7.5})
        )["value"],
        3.5
    );
    assert_eq!(
        run("shiftOfAscent", json!({"share":1,"density":0,"ascent":7}))["value"]["$dimension"],
        "NaN"
    );
    assert_eq!(
        run(
            "screenPoints",
            json!({"scale":3,"pixels":{"top":72,"nested":{"left":6}}})
        ),
        json!({"top":24,"nested":{"left":2}})
    );
}

#[test]
fn grid_axis_selects_padding_before_rounding_the_count() {
    let axis = run(
        "gridAxis",
        json!({"rule":{"name":"GridCells","room":{"width":"w","height":"h"}},"columns":"GridCells.Adaptive"}),
    );
    assert_eq!(axis["room"], "w");
    assert_eq!(
        axis["ends"],
        json!(["contentPadding.start", "contentPadding.end"])
    );
    let cells = |room, name| {
        run(
            "cells",
            json!({"name":name,"room":room,"ends":[20,0],"size":100,"gap":10}),
        )
    };
    assert_eq!(cells(339, "Adaptive")["count"], 2);
    assert_eq!(cells(340, "Adaptive")["count"], 3);
    assert_eq!(cells(80, "FixedSize")["item"]["value"], 60);
}

#[test]
fn missing_geometry_cannot_supply_an_implicit_zero() {
    for (kind, input, name) in [
        (
            "fitInside",
            json!({"gives":{"fill":"f","padding":"p"},"width":1,"rulers":{}}),
            "height",
        ),
        (
            "popupPlace",
            json!({"x":1,"y":2,"gives":"p","screen":{"width":9,"height":4}}),
            "width",
        ),
        (
            "alignPlace",
            json!({"width":{"room":50},"gives":"p","input":{"bias":1}}),
            "width",
        ),
        (
            "screenPoints",
            json!({"scale":2,"pixels":{"left":null}}),
            "measurement",
        ),
        ("cells", json!({"room":12,"size":4}), "an inset"),
    ] {
        assert_eq!(
            run(kind, input)["error"],
            format!("{name} is not one number")
        );
    }
}

#[test]
fn invalid_observations_and_overflowing_arithmetic_have_distinct_results() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let input = obj([("display", obj([("width", n(value)), ("height", n(4.))]))]);
        assert_eq!(
            read(Kind::LeastWidth, &input).expect_err("invalid width"),
            "width is not one number"
        );
    }
    let v = json!({"gives":{"width":"w","offset":"p"},"matchContent":true,
        "tab":{"left":1e308,"width":1e308,"contentWidth":-1e308}});
    assert_eq!(
        run("tabPlace", v)[1]["value"]["x"]["value"]["$dimension"],
        "Infinity"
    );
}
