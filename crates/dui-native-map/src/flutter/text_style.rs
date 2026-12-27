//! Flutter 3.50.4, packages/flutter/lib/src/painting/text_style.dart
//! (constructor, fontFamilyFallback and getTextStyle), and engine/src/flutter/
//! lib/ui/{text,painting}.dart (TextDecoration.combine, Shadow).
//! Resolve related arguments before the ordinary style readers validate the
//! individual model values. Keep the enclosing widget, state and source intact.
use super::{Change, F, Result, Scope, V, bare, dp, font_settings, json, six_decimals, text};
use crate::inputs::declarations::Action;
use std::collections::{BTreeMap, BTreeSet};

fn only(v: &V, keys: &[&str]) -> Option<()> {
    v.as_object()?
        .keys()
        .all(|k| keys.contains(&k.as_str()))
        .then_some(())
}

fn constructor<'a>(v: &'a V, api: &str, keys: &[&str]) -> Option<&'a V> {
    only(v, &["api", "args"])?;
    (v["api"] == api).then_some(())?;
    only(&v["args"], keys)?;
    Some(&v["args"])
}

fn line(item: &V) -> Option<&str> {
    if let Some(api) = item.get("api") {
        only(item, &["api"])?;
        api.as_str()?.strip_prefix("dart:ui.TextDecoration.")
    } else {
        item.as_str()
    }
}

// combine unions masks, so repetitions and none do not add extra lines.
// A plain, already resolved list still uses the stricter keyword-set reader.
fn decoration(value: &mut V) -> Option<()> {
    let Some(api) = value.get("api") else {
        return Some(());
    };
    const COMBINE: &str = "dart:ui.TextDecoration.TextDecoration.combine";
    if api != COMBINE {
        *value = json!(line(value)?);
        return Some(());
    }
    let args = constructor(value, COMBINE, &["decorations"])?;
    let mut lines = BTreeSet::new();
    for item in bare(&args["decorations"]).as_array()? {
        let name = line(bare(item))?;
        if name != "none" {
            lines.insert(name);
        }
    }
    *value = if lines.is_empty() {
        json!("none")
    } else {
        json!(lines)
    };
    Some(())
}

// The outer shadow list already carries logical pixels. Preserve evaluated
// sigma records. Only a constructor call can supply the SDK defaults.
fn shadows(value: &mut V) -> Option<()> {
    for shadow in value.as_array_mut()? {
        if shadow.get("api").is_none() {
            continue;
        }
        if shadow.get("args").is_none() {
            shadow["args"] = json!({});
        }
        let args = constructor(
            shadow,
            "dart:ui.Shadow.Shadow.new",
            &["color", "offset", "blurRadius"],
        )?;
        let color = args
            .get("color")
            .map(bare)
            .cloned()
            .unwrap_or_else(|| json!([0, 0, 0, 255]));
        let offset = args
            .get("offset")
            .map(bare)
            .cloned()
            .unwrap_or_else(|| json!({"dx":0,"dy":0}));
        let radius = match args.get("blurRadius") {
            None => 0.,
            Some(v) if v.get("unit").is_some() => {
                only(v, &["value", "unit"])?;
                (v["unit"] == "dp").then_some(v["value"].as_f64()?)?
            }
            Some(v) => bare(v).as_f64()?,
        };
        // Reuse the Flutter blur reader. It returns model diameter, whereas
        // the resolved shadow record carries sigma.
        let input = F::object([
            ("kind", F::Text("flutterBlurRadius".into())),
            ("value", F::numeric(radius)),
            ("unit", F::Text("dp".into())),
        ]);
        let sigma = Action::Value.read(&input)?.at("value").number()? / 2.;
        *shadow = json!({"color":color, "offset":offset, "blurSigma":sigma});
    }
    Some(())
}

fn paint(style: &mut V, key: &str, shorthand: &str) -> Option<()> {
    let Some(arg) = style.as_object_mut()?.remove(key) else {
        return Some(());
    };
    only(&arg, &["value"])?;
    let paint = arg.get("value")?;
    if paint.is_null() {
        return Some(());
    }
    if style
        .get(shorthand)
        .is_some_and(|arg| *arg != json!({"value":null}))
    {
        return None;
    }
    only(paint, &["style", "color"])?;
    if bare(&paint["style"]) != "fill" && (key == "foreground" || paint.get("style").is_some()) {
        return None;
    }
    let color = bare(paint.get("color")?);
    color.as_array()?;
    style[shorthand] = json!({"value":color});
    Some(())
}

// Compose the preferred family with the fallback list *within this style*.
// Retain the primary write for validation. The full list wins by precedence.
fn families(style: &mut V) -> Option<()> {
    if style.get("fontFamilyFallback").is_none() {
        return Some(());
    }
    let family = bare(&style["fontFamily"]).clone();
    let fallback = &mut style["fontFamilyFallback"];
    only(fallback, &["value"])?;
    let list = fallback.get_mut("value")?;
    if list.is_null() {
        return Some(());
    }
    let names = list.as_array_mut()?;
    if names.is_empty() && !family.is_null() {
        *list = V::Null;
    } else if !family.is_null() {
        names.insert(0, family);
    }
    Some(())
}

fn thickness(style: &mut V, s: &Scope) -> Result<()> {
    let Some(arg) = style.get("decorationThickness") else {
        return Ok(());
    };
    if arg.get("unit").is_some() || bare(arg).is_null() {
        // A caller-resolved length remains subject to the dp reader.
        return Ok(());
    }
    only(arg, &["value"]).ok_or("Invalid Flutter decoration thickness argument")?;
    let scale = bare(arg)
        .as_f64()
        .filter(|n| *n >= 0.)
        .ok_or("Invalid Flutter decoration thickness")?;
    if scale == 1. {
        // As with painting.TextStyle.decorationThickness, the native
        // thickness is unchanged by an explicit multiplier of one.
        style["decorationThickness"] = json!({"value":null});
        return Ok(());
    }
    let size = &style["fontSize"];
    let size = size["value"]
        .as_f64()
        .filter(|n| *n > 0. && size["unit"] == "dp")
        .ok_or("A decoration multiplier needs the text style's font size in dp")?;
    // A metric is a ratio for this font, not a length. Never borrow one
    // recorded for a named part, another platform, or an unresolved fact.
    let metric = s
        .around
        .iter()
        .rev()
        .find(|fact| {
            fact["platform"] == s.own()["platform"]
                && fact["path"] == "font.underlineThickness"
                && fact.get("on").is_none()
                && fact.get("state").is_none()
        })
        .ok_or("A decoration multiplier needs font.underlineThickness")?;
    let metric = bare(&metric["value"])
        .as_f64()
        .filter(|n| *n > 0. && metric.get("unit").is_none() && metric.get("problem").is_none())
        .ok_or("Invalid Flutter underline metric")?;
    let length = scale * metric * size;
    if !length.is_finite() {
        return Err("Invalid Flutter decoration thickness".into());
    }
    style["decorationThickness"] = dp(six_decimals(length));
    Ok(())
}

fn prepare(v: &mut V, s: &Scope) -> Result<()> {
    let field = text(&s.rule["field"]);
    match field {
        "decoration" => {
            return decoration(v).ok_or_else(|| "Invalid Flutter text decoration".into());
        }
        "shadows" => return shadows(v).ok_or_else(|| "Invalid Flutter text shadows".into()),
        _ => font_settings::prepare(v, field).ok_or("Invalid Flutter font feature or variation")?,
    }
    if !field.is_empty() || !v.is_object() {
        return Ok(());
    }
    paint(v, "foreground", "color").ok_or("Invalid or unsupported Flutter foreground paint")?;
    paint(v, "background", "backgroundColor")
        .ok_or("Invalid or unsupported Flutter background paint")?;
    if !bare(&v["height"]).is_null() && !bare(&v["backgroundColor"]).is_null() {
        return Err(
            "Flutter paints the background over the line height, the model over the font height"
                .into(),
        );
    }
    families(v).ok_or("Invalid Flutter font fallback list")?;
    if let Some(arg) = v.get_mut("decoration").and_then(|a| a.get_mut("value")) {
        decoration(arg).ok_or("Invalid Flutter text decoration")?;
    }
    if let Some(arg) = v.get_mut("shadows").and_then(|a| a.get_mut("value"))
        && !arg.is_null()
    {
        shadows(arg).ok_or("Invalid Flutter text shadows")?;
    }
    thickness(v, s)
}

pub(super) fn settings(s: &Scope, c: &mut Change) -> Result<()> {
    let mut replacements = BTreeMap::new();
    for &i in &s.ids {
        let original = &s.facts[i];
        if original.get("problem").is_some() || original.get("value").is_none() {
            continue;
        }
        let mut fact = original.clone();
        if let Err(problem) = prepare(&mut fact["value"], s) {
            fact["problem"] = json!(problem);
            fact["value"] = V::Null;
        }
        if fact != *original {
            replacements.insert(i, fact);
        }
    }
    c.instead = Some(replacements);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Scope, V, decoration, json, prepare, shadows};

    fn scope() -> Scope {
        Scope {
            rule: json!({"by":"flutterTextStyle"}),
            facts: vec![json!({"platform":"Flutter","path":"widgets.Text.style"})],
            ids: vec![0],
            around: vec![],
        }
    }

    #[test]
    fn only_the_constructor_unions_the_decorations() {
        let mut single = json!({"api":"dart:ui.TextDecoration.overline"});
        assert!(decoration(&mut single).is_some());
        assert_eq!(single, "overline");
        let mut plain = json!(["underline", "none", "underline"]);
        assert!(decoration(&mut plain).is_some());
        assert_eq!(plain, json!(["underline", "none", "underline"]));
        let combine = |lines: V| {
            json!({"api":"dart:ui.TextDecoration.TextDecoration.combine",
            "args":{"decorations":{"value": lines}}})
        };
        let mut combined = combine(plain);
        assert!(decoration(&mut combined).is_some());
        assert_eq!(combined, json!(["underline"]));
        let mut empty = combine(json!([]));
        assert!(decoration(&mut empty).is_some());
        assert_eq!(empty, "none");
        assert!(
            decoration(&mut combine(
                json!([{"api":"other.TextDecoration.underline"}])
            ))
            .is_none()
        );
    }

    #[test]
    fn resolved_and_constructed_shadows_keep_their_positions_and_blur_units() {
        let first = json!({"offset":{"dx":2,"dy":-1},"color":[1,2,3,40],"blurSigma":1.5});
        let new = |args: V| json!({"api":"dart:ui.Shadow.Shadow.new","args":args});
        let mut layers = json!([
            first,
            new(json!({})),
            new(json!({"blurRadius":{"value":2,"unit":"dp"}}))
        ]);
        assert!(shadows(&mut layers).is_some());
        assert_eq!(layers[0], first);
        assert_eq!(
            layers[1],
            json!({"offset":{"dx":0,"dy":0},"color":[0,0,0,255],"blurSigma":0.0})
        );
        assert_eq!(layers[2]["blurSigma"], json!(1.6547));
        for args in [
            json!({"blurRadius":-1}),
            json!({"blurRadius":{"value":2,"unit":"px"}}),
            json!({"blurRadius":0,"blurSigma":0}),
        ] {
            assert!(shadows(&mut json!([first, new(args)])).is_none());
        }
    }

    #[test]
    fn fill_paint_and_fallbacks_are_local_to_their_style() {
        let ink = json!({"value":{"style":{"value":"fill"},"color":{"value":[1,2,3,255]}}});
        let mut v = json!({"foreground":ink,"backgroundColor":{"value":[4,5,6,0]},
            "fontFamily":{"value":"A"},"fontFamilyFallback":{"value":["B","C","B"]},
            "fontFeatures":{"value":[{"api":"dart:ui.FontFeature.FontFeature.fractions"}]}});
        assert!(prepare(&mut v, &scope()).is_ok());
        assert_eq!(
            v,
            json!({"color":{"value":[1,2,3,255]},"backgroundColor":{"value":[4,5,6,0]},
            "fontFamily":{"value":"A"},"fontFamilyFallback":{"value":["A","B","C","B"]},
            "fontFeatures":{"value":{"frac":1}}})
        );
        for mut bad in [
            json!({"background":ink,"backgroundColor":{"value":[0,0,0,0]}}),
            json!({"foreground":ink,"color":{"value":[1,2,3,255]}}),
            json!({"background":ink,"height":{"value":1.2}}),
            json!({"foreground":{"value":{"color":{"value":[1,2,3,255]},"shader":"invalid"}}}),
            json!({"fontFamilyFallback":{"value":["A"],"unit":"sp"}}),
        ] {
            assert!(prepare(&mut bad, &scope()).is_err());
        }
    }

    #[test]
    fn only_a_multiplier_needs_the_nearest_valid_font_metric() {
        let mut s = scope();
        let mut length = json!({"decorationThickness":{"value":1,"unit":"dp"}});
        let before = length.clone();
        assert!(prepare(&mut length, &s).is_ok());
        assert_eq!(length, before);
        let style = json!({"fontSize":{"value":20,"unit":"dp"},"decorationThickness":{"value":2}});
        assert!(prepare(&mut style.clone(), &s).is_err());
        let metric =
            |v: f64| json!({"platform":"Flutter","path":"font.underlineThickness","value":v});
        s.around = vec![metric(0.05), metric(0.075)];
        let mut v = style.clone();
        assert!(prepare(&mut v, &s).is_ok());
        assert_eq!(v["decorationThickness"], json!({"value":3.0,"unit":"dp"}));
        s.around[1]["unit"] = json!("dp");
        assert!(prepare(&mut style.clone(), &s).is_err());
        s.around[1] = metric(-0.1);
        assert!(prepare(&mut style.clone(), &s).is_err());
    }
}
