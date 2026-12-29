//! The settings of a symbol configuration, joined and taken away again. What is left was read
//! from UIKit on Mac Catalyst 26.5 by printing each configuration.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "symbol", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const NAME: &str = "UIKit.UIImage.SymbolConfiguration";
fn wrapped(args: impl Js) -> V {
    let args = json!(args);
    object(&each_of(&pairs(&args), |row| {
        json!([
            row[0],
            (if row[0] == "pointSize" {
                json!({"value": row[1], "unit": "dp"})
            } else {
                json!({"value": row[1]})
            })
        ])
    }))
}
fn call(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    let args = preset(args, json!({}));
    json!({"api": format!("{NAME}.{}", say(&name)), "args": wrapped(&args)})
}
fn convert(value: impl Js, environment: impl Js) -> V {
    let environment = preset(environment, json!({"contentSize": "large"}));
    convert_element(
        json!([{"platform": "iOS", "path": "UIKit.UIImageView.preferredSymbolConfiguration", "value": value, "environment": environment, "from": from()}]),
    )
}
fn drawn(value: impl Js) -> V {
    let made2 = convert(&value, undef());
    same!(made2["unresolvedStyle"], []);
    let of = |name: V| {
        find(&made2["style"], |row3| equal(&row3["property"], &name))["value"]["value"].clone()
    };
    json!([of(json!("fontSize")), of(json!("fontWeight"))])
}
fn headline() -> V {
    call("init(textStyle:)", json!({"textStyle": "headline"}))
}
fn black() -> V {
    call("init(weight:)", json!({"weight": "black"}))
}
fn point() -> V {
    call(
        "init(pointSize:weight:)",
        json!({"pointSize": 30, "weight": "black"}),
    )
}
fn applying(self_: impl Js, other_configuration: impl Js) -> V {
    call(
        "applying(_:)",
        json!({"self": self_, "otherConfiguration": other_configuration}),
    )
}
fn without(self_: impl Js, what: impl Js) -> V {
    let what = json!(what);
    call(
        format!("configurationWithout{}()", say(&what)),
        json!({"self": self_}),
    )
}
#[test]
fn a_text_style_gives_a_symbol_its_size_and_weight() {
    same!(drawn(headline()), [17, 600]);
    same!(
        drawn(call(
            "init(textStyle:scale:)",
            json!({"textStyle": "body", "scale": "medium"})
        )),
        [17, 400]
    );
    says(
        &convert(headline(), json!({}))["unresolvedStyle"][0]["reason"],
        &["contentSize"],
    );
}

#[test]
fn a_weight_of_its_own_stays_over_a_text_style_and_a_size_replaces() {
    same!(drawn(applying(headline(), black())), [17, 900]);
    same!(drawn(applying(black(), headline())), [17, 900]);
    same!(drawn(applying(headline(), point())), [30, 900]);
    same!(drawn(applying(point(), headline())), [17, 900]);
}

#[test]
fn each_setting_goes_away_by_itself() {
    same!(drawn(without(headline(), "TextStyle")), [17, undef()]);
    same!(drawn(without(headline(), "Weight")), [17, 600]);
    same!(drawn(without(headline(), "PointSizeAndWeight")), [17, 600]);
    same!(
        drawn(without(applying(headline(), black()), "Weight")),
        [17, 600]
    );
    same!(
        drawn(without(applying(headline(), black()), "TextStyle")),
        [17, 900]
    );
    same!(drawn(without(point(), "Weight")), [30, undef()]);
    same!(
        drawn(without(point(), "PointSizeAndWeight")),
        [undef(), undef()]
    );
    let large = call(
        "init(pointSize:weight:scale:)",
        json!({"pointSize": 30, "weight": "black", "scale": "large"}),
    );
    same!(size(&convert(&large, undef())["unresolvedStyle"]), 1);
    same!(drawn(without(&large, "Scale")), [30, 900]);
}
