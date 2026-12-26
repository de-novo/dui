//! Flutter 3.50.4, dart:ui FontFeature and FontVariation in
//! engine/src/flutter/lib/ui/text.dart. The engine decodes each list in
//! paragraph_builder.cc and assigns by tag in txt/src/txt/font_features.cc.
use super::{Change, Result, Scope, V, bare, json, text};
use std::collections::BTreeMap;

fn tag(value: &V) -> Option<&str> {
    value
        .as_str()
        .filter(|s| s.len() == 4 && s.bytes().all(|b| (32..=126).contains(&b)))
}

fn integer(value: &V) -> Option<i32> {
    let n = value.as_f64()?;
    (n.fract() == 0. && (0.0..=f64::from(i32::MAX)).contains(&n)).then_some(n as i32)
}

// Constructor arguments carry their SDK parameter names. A dimensioned
// argument is never a feature value or an OpenType axis coordinate.
fn args<'a>(v: &'a V, allowed: &[&str]) -> Option<&'a V> {
    v.as_object()?
        .keys()
        .all(|k| allowed.contains(&k.as_str()))
        .then_some(v)
}

fn feature(name: &str, a: &V) -> Option<(String, V)> {
    let number = || integer(bare(&args(a, &["value"])?["value"]));
    let (key, n) = match name {
        "new" | "enable" | "disable" => {
            args(
                a,
                if name == "new" {
                    &["feature", "value"]
                } else {
                    &["feature"]
                },
            )?;
            let n = match (name, a.get("value")) {
                ("disable", _) => 0,
                (_, Some(v)) => integer(bare(v))?,
                (_, None) => 1,
            };
            (tag(bare(&a["feature"]))?, n)
        }
        "characterVariant" | "stylisticSet" => {
            let (prefix, max) = if name == "characterVariant" {
                ("cv", 99)
            } else {
                ("ss", 20)
            };
            let n = number()?;
            return (1..=max)
                .contains(&n)
                .then(|| (format!("{prefix}{n:02}"), json!(1)));
        }
        "alternative" => ("aalt", number()?),
        "notationalForms" | "swash" => {
            args(a, &["value"])?;
            let n = if a.get("value").is_some() {
                number()?
            } else {
                1
            };
            (if name == "swash" { "swsh" } else { "nalt" }, n)
        }
        "localeAware" => {
            args(a, &["enable"])?;
            let enabled = match a.get("enable") {
                Some(v) => bare(v).as_bool()?,
                None => true,
            };
            ("locl", i32::from(enabled))
        }
        _ => {
            args(a, &[])?;
            let key = match name {
                "alternativeFractions" => "afrc",
                "caseSensitiveForms" => "case",
                "contextualAlternates" => "calt",
                "denominator" => "dnom",
                "fractions" => "frac",
                "historicalForms" => "hist",
                "historicalLigatures" => "hlig",
                "liningFigures" => "lnum",
                "numerators" => "numr",
                "oldstyleFigures" => "onum",
                "ordinalForms" => "ordn",
                "proportionalFigures" => "pnum",
                "randomize" => "rand",
                "scientificInferiors" => "sinf",
                "slashedZero" => "zero",
                "stylisticAlternates" => "salt",
                "subscripts" => "subs",
                "superscripts" => "sups",
                "tabularFigures" => "tnum",
                _ => return None,
            };
            (key, 1)
        }
    };
    Some((key.to_owned(), json!(n)))
}

fn variation(name: &str, a: &V) -> Option<(String, V)> {
    args(
        a,
        if name == "new" {
            &["axis", "value"]
        } else {
            &["value"]
        },
    )?;
    let n = bare(&a["value"]).as_f64()?;
    let axis = match name {
        "new" if (-32768.0..32768.0).contains(&n) => tag(bare(&a["axis"]))?,
        "italic" if (0.0..=1.0).contains(&n) => "ital",
        "opticalSize" if n > 0. => "opsz",
        "slant" if n > -90. && n < 90. => "slnt",
        "weight" if (1.0..=1000.0).contains(&n) => "wght",
        "width" if n >= 0. => "wdth",
        _ => return None,
    };
    Some((axis.to_owned(), json!(n)))
}

fn member(item: &V, features: bool) -> Option<(String, V)> {
    let object = bare(item);
    let (name, arguments);
    let empty = json!({});
    if let Some(api) = object.get("api") {
        args(object, &["api", "args"])?;
        // The pinned Dartdoc index repeats the class in constructor paths.
        let prefix = if features {
            "dart:ui.FontFeature.FontFeature."
        } else {
            "dart:ui.FontVariation.FontVariation."
        };
        name = api.as_str()?.strip_prefix(prefix)?;
        arguments = object.get("args").unwrap_or(&empty);
    } else {
        // A resolved SDK instance supplies both public fields, even when the
        // constructor originally supplied a default.
        object.get("value")?;
        name = "new";
        arguments = object;
    }
    if features {
        feature(name, arguments)
    } else {
        variation(name, arguments)
    }
}

fn normalize(value: &mut V, features: bool) -> Option<()> {
    let Some(items) = value.as_array() else {
        // Already resolved tag maps use the existing native style reader.
        return Some(());
    };
    let mut tags = BTreeMap::new();
    for item in items {
        let (key, value) = member(item, features)?;
        tags.insert(key, value);
    }
    *value = json!(tags);
    Some(())
}

fn prepare(value: &mut V, field: &str) -> Option<()> {
    if !field.is_empty() {
        return normalize(value, field == "fontFeatures");
    }
    for key in ["fontFeatures", "fontVariations"] {
        if let Some(arg) = value.get_mut(key)
            && let Some(list) = arg.get_mut("value")
        {
            normalize(list, key == "fontFeatures")?;
        }
    }
    Some(())
}

pub(super) fn settings(s: &Scope, c: &mut Change) -> Result<()> {
    let mut replacements = BTreeMap::new();
    for &i in &s.ids {
        let original = &s.facts[i];
        if original.get("problem").is_some() || original.get("value").is_none() {
            continue;
        }
        let mut fact = original.clone();
        if prepare(&mut fact["value"], text(&s.rule["field"])).is_none() {
            fact["problem"] = json!("Invalid Flutter font feature or variation");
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
    use super::{feature, json, normalize, variation};

    #[test]
    fn standard_features_use_the_pinned_sdk_tags() {
        for (name, key) in [
            ("alternativeFractions", "afrc"),
            ("caseSensitiveForms", "case"),
            ("contextualAlternates", "calt"),
            ("denominator", "dnom"),
            ("fractions", "frac"),
            ("historicalForms", "hist"),
            ("historicalLigatures", "hlig"),
            ("liningFigures", "lnum"),
            ("localeAware", "locl"),
            ("notationalForms", "nalt"),
            ("numerators", "numr"),
            ("oldstyleFigures", "onum"),
            ("ordinalForms", "ordn"),
            ("proportionalFigures", "pnum"),
            ("randomize", "rand"),
            ("scientificInferiors", "sinf"),
            ("slashedZero", "zero"),
            ("stylisticAlternates", "salt"),
            ("subscripts", "subs"),
            ("superscripts", "sups"),
            ("swash", "swsh"),
            ("tabularFigures", "tnum"),
        ] {
            assert_eq!(feature(name, &json!({})), Some((key.into(), json!(1))));
            assert_eq!(feature(name, &json!({"other":1})), None);
        }
        assert_eq!(
            feature("localeAware", &json!({"enable":false})),
            Some(("locl".into(), json!(0)))
        );
        for (name, key) in [
            ("alternative", "aalt"),
            ("swash", "swsh"),
            ("notationalForms", "nalt"),
        ] {
            for n in [0, 12] {
                assert_eq!(
                    feature(name, &json!({"value":n})),
                    Some((key.into(), json!(n)))
                );
            }
        }
    }

    #[test]
    fn numbered_features_have_different_bounds_and_padded_tags() {
        for (name, prefix, end) in [("stylisticSet", "ss", 20), ("characterVariant", "cv", 99)] {
            for n in [1, 9, end] {
                assert_eq!(
                    feature(name, &json!({"value":{"value":n}})),
                    Some((format!("{prefix}{n:02}"), json!(1)))
                );
            }
            for n in [
                json!(0),
                json!(end + 1),
                json!(2.5),
                json!({"value":1,"unit":"dp"}),
            ] {
                assert_eq!(feature(name, &json!({"value":n})), None);
            }
        }
    }

    #[test]
    fn axis_coordinates_obey_the_individual_constructor_bounds() {
        for (name, key, valid, bad) in [
            ("weight", "wght", [1., 1000.], [0., 1001.]),
            ("width", "wdth", [0., 112.5], [-1., -0.1]),
            ("italic", "ital", [0., 1.], [-0.01, 1.1]),
            ("slant", "slnt", [-89.9, 89.9], [-90., 90.]),
            ("opticalSize", "opsz", [0.5, 12.], [-1., 0.]),
        ] {
            for value in valid {
                assert_eq!(
                    variation(name, &json!({"value":value})),
                    Some((key.into(), json!(value)))
                );
            }
            for value in bad {
                assert_eq!(variation(name, &json!({"value":value})), None);
            }
            assert_eq!(
                variation(name, &json!({"value":{"value":1,"unit":"px"}})),
                None
            );
        }
        for (n, valid) in [
            (-32768., true),
            (-32769., false),
            (32767.5, true),
            (32768., false),
        ] {
            assert_eq!(
                variation("new", &json!({"axis":"GRAD","value":n})).is_some(),
                valid
            );
        }
    }

    #[test]
    fn invalid_members_do_not_leave_a_partial_setting() {
        for item in [
            json!({"feature":"abc","value":1}),
            json!({"feature":"abc\n","value":1}),
            json!({"feature":"abcd","value":-1}),
            json!({"feature":"abcd","value":2147483648_u64}),
            json!({"api":"dart:ui.FontFeature.FontFeature.unknown"}),
            json!({"api":"app.FontFeature.FontFeature.fractions"}),
            json!({"api":"dart:ui.FontFeature.FontFeature.enable","args":{"feature":"liga","unit":"em"}}),
            json!({"axis":"abcd","value":2}),
        ] {
            let mut list = json!([{"feature":"smcp","value":1},item]);
            let original = list.clone();
            assert!(normalize(&mut list, true).is_none());
            assert_eq!(list, original);
        }
    }
}
