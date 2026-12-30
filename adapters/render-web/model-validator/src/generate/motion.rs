//! Motion cells use the empty-text box of src/fixture/scenes.ts. The HTML reference
//! follows src/fixture/reference-html.ts, including both original width declarations
//! in the baseline and just the sampled width in the reference.
use super::fixture::{color, decl, location, model, px, region_equal, standard_spec};
use crate::Result;
use dui_core::source_model::{MotionEasing, StyleValue, animation::Easing};
use serde_json::{Value, json};

fn keyword(value: &str) -> StyleValue {
    StyleValue::Keyword {
        value: value.into(),
    }
}

fn scene(scroll: bool) -> Value {
    let root = [
        decl("width", px(160.)),
        decl("height", px(100.)),
        decl("background", color("#ffffff")),
        decl("fontSize", px(20.)),
        decl("color", color("#111111")),
        decl("position", keyword("relative")),
    ];
    let mut style = vec![
        decl("width", px(80.)),
        decl("height", px(50.)),
        decl("background", color("#dddddd")),
        decl("borderWidth", px(2.)),
        decl("borderStyle", keyword("solid")),
        decl("borderColor", color("#111111")),
        decl("width", px(20.)),
        decl("height", px(30.)),
        decl("background", color("#0000ff")),
    ];
    let mut children = vec![
        json!({"kind":"text","id":"target/text","parts":[{"kind":"literal","value":""}],"location":location()}),
    ];
    if scroll {
        style.push(decl("overflowY", keyword("scroll")));
        children.push(json!({"kind":"element","id":"tall","tag":"div","location":location(),"style":[decl("height",px(120.))]}));
    }
    let target = json!({"kind":"element","id":"target","tag":"div","location":location(),"style":style,"children":children});
    model(
        json!({"kind":"element","id":"root","tag":"div","location":location(),"style":root,"children":[target]}),
    )
}

fn html(scroll: bool, width: Option<f64>) -> String {
    let mut styles = Vec::new();
    if width.is_none() {
        styles.push("width: 80px".to_owned())
    }
    styles.push("height: 50px; background-color: #dddddd; border-width: 2px; border-style: solid; border-color: #111111".into());
    if width.is_none() {
        styles.push("width: 20px".into())
    }
    styles.push("height: 30px; background-color: #0000ff".into());
    let child = if scroll {
        styles.push("overflow-y: scroll".into());
        r#"<div style="height: 120px; color: #111111; font-size: 20px"></div>"#
    } else {
        ""
    };
    if let Some(value) = width {
        styles.push(format!("width: {value}px"))
    }
    styles.push("color: #111111; font-size: 20px".into());
    format!(
        r#"<div style="width: 160px; height: 100px; background-color: #ffffff; font-size: 20px; color: #111111; position: relative"><div style="{}">{child}</div></div>"#,
        styles.join("; ")
    )
}

fn trigger(kind: &str) -> Result<(Value, Vec<Value>)> {
    let mut actions = vec![];
    let trigger = match kind {
        "state" => {
            actions.push(json!({"type":"mouseMove","x":10,"y":15}));
            json!({"kind":"state","condition":{"interaction":"hover"}})
        }
        "presence" => json!({"kind":"presence","phase":"enter"}),
        "gesture" => {
            for event in ["mouseDown", "mouseUp"] {
                actions.push(json!({"type":event,"x":10,"y":15}));
            }
            json!({"kind":kind})
        }
        "scroll" => {
            actions.push(json!({"type":"evaluate","expression":r#"document.querySelector('[data-dui-node=\"target\"]').scrollTop = 20"#}));
            actions.push(json!({"type":"waitFrame"}));
            json!({"kind":kind})
        }
        _ => return Err(format!("unknown trigger {kind}").into()),
    };
    actions.push(json!({"type":"setMotionTime","id":"motion-cell","time":500}));
    Ok((trigger, actions))
}

/// The reference text records the last of 40 bisections. Runtime sampling uses
/// 60 and therefore produces slightly different decimal widths.
fn halfway(easing: &Value) -> Result<f64> {
    let curve: MotionEasing = serde_json::from_value(easing.clone())?;
    if curve == MotionEasing::Linear {
        return Ok(0.5);
    }
    let Easing::CubicBezier {
        points: [x1, y1, x2, y2],
    } = Easing::from(&curve)
    else {
        return Err("expected a cubic motion curve".into());
    };
    let sample = |t: f64, a: f64, b: f64| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    let (mut low, mut high, mut t) = (0., 1., 0.);
    for _ in 0..40 {
        t = (low + high) / 2.;
        if sample(t, x1, x2) < 0.5 {
            low = t
        } else {
            high = t
        }
    }
    Ok(sample(t, y1, y2))
}

pub(super) fn draw(id: &str) -> Result<Value> {
    let kind = id.strip_prefix("motion.trigger.").unwrap_or("presence");
    let easing = match id.strip_prefix("motion.easing.").unwrap_or("linear") {
        "cubicBezier" => json!({"kind":"cubicBezier","points":[0.2,0,0,1]}),
        name => json!({"kind":name}),
    };
    let width = 20. + 80. * halfway(&easing)?;
    let (trigger, actions) = trigger(kind)?;
    let scroll = kind == "scroll";
    let mut model = scene(scroll);
    model["motion"] = json!([{
    "id":"motion-cell","target":"target","property":"width","trigger":trigger,
    "from":px(20.),"to":px(100.),"durationMs":1000,"easing":easing,"location":location()
    }]);
    let spec = standard_spec(
        id,
        &html(scroll, Some(width)),
        &html(scroll, None),
        &[region_equal()],
        &actions,
    );
    Ok(
        json!({"cell":id,"model":model,"spec":spec,"mapping":"adapter implements the motion trigger with Web Animations and fixture-controlled animation time"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(id: &str) -> Result<()> {
        let row = draw(id)?;
        for (field, dir) in [("model", "cells"), ("spec", "specs")] {
            let file = crate::adapter_root().join(format!("fixtures/{dir}/{id}.json"));
            assert_eq!(
                format!("{}\n", serde_json::to_string_pretty(&row[field])?),
                std::fs::read_to_string(file)?,
                "{id}"
            );
        }
        Ok(())
    }
    #[test]
    fn easing_fixtures() -> Result<()> {
        for name in [
            "linear",
            "ease",
            "ease-in",
            "ease-out",
            "ease-in-out",
            "cubicBezier",
        ] {
            check(&format!("motion.easing.{name}"))?;
        }
        Ok(())
    }

    #[test]
    fn trigger_fixtures() -> Result<()> {
        for kind in ["presence", "state", "gesture", "scroll"] {
            check(&format!("motion.trigger.{kind}"))?;
        }
        Ok(())
    }
}
