//! The records of the Flutter reference host: the facts it writes become the same text as the
//! recorded files. The facts are the recorded ones with what the record leaves out.
use super::*;
use dui_native_map::foundation::fact::FactValue as F;
#[path = "../flutter-records/physics.rs"]
mod physics;
#[path = "../flutter-records/record.rs"]
mod record;
use record::Part;

fn recorded(name: &str) -> (String, F) {
    let text = crate::android_proofs::text(name);
    let value = serde_json::from_str(&text).expect("a record");
    (text, value)
}
fn object(fields: Vec<(String, F)>) -> F {
    F::Record(fields)
}
fn source(record: &F) -> &str {
    let source = record.field("source").and_then(F::text);
    source.expect("what measured")
}

/// A case as the host writes it: each scene has its ink, its pictures and a frame without a size.
fn measured(case: &F) -> F {
    let mut case = case.pairs().to_vec();
    let scenes = record::taken(&mut case, "scenes").expect("scenes");
    let light = scenes.field("light").and_then(|light| light.field("ink"));
    let scenes = scenes.pairs().iter().map(|(name, scene)| {
        let mut scene = scene.pairs().to_vec();
        let ink = record::taken(&mut scene, "ink").or_else(|| light.cloned());
        let none = [("x", 3.), ("width", 0.), ("height", 0.)];
        let none = F::object(none.map(|(side, number)| (side, F::numeric(number))));
        scene.insert(0, ("picture@1".to_owned(), F::Text("a.png".to_owned())));
        scene.push(("hidden".to_owned(), none));
        scene.push(("nothing".to_owned(), object(vec![])));
        scene.extend(ink.map(|ink| ("ink".to_owned(), ink)));
        (name.clone(), object(scene))
    });
    // The host writes the scenes of a case last.
    let scenes = object(scenes.collect());
    case.push(("scenes".to_owned(), scenes));
    object(case)
}

#[test]
fn the_facts_of_flutters_controls_and_styles_become_the_recorded_text() {
    for name in ["flutter", "flutter-styles"] {
        let (text, known) = recorded(&format!("rules/controls/measured/{name}.v1.json"));
        let cases = known.field("cases").expect("cases").pairs();
        let cases = cases.iter().map(|(id, case)| (id.clone(), measured(case)));
        let mut facts = known.pairs().to_vec();
        record::put(&mut facts, "cases", object(cases.collect()));
        let facts = object(facts);
        let cases = facts.field("cases").expect("cases");
        let cases = record::compact(cases).expect("compact cases");
        let made = record::document(source(&known), &facts, &["colors"], cases);
        let made = record::text(made.expect("a document"));
        assert!(made == text, "{name} differs from the record");
    }
}

#[test]
fn a_part_of_the_cases_takes_the_place_of_the_recorded_ones() {
    let case = |kind: &str, look: &str, drawn: f64| {
        let text = |text: &str| F::Text(text.to_owned());
        F::object([
            ("kind", text(kind)),
            ("look", text(look)),
            ("drawn", F::numeric(drawn)),
        ])
    };
    let cases = F::object([
        ("a", case("slider", "material3", 0.)),
        ("b", case("slider", "cupertino", 0.)),
        ("c", case("avatar", "material3", 0.)),
        ("gone", case("slider", "material3", 0.)),
    ]);
    let known = F::object([("cases", cases)]);
    let drawn = |ids: &[&str]| {
        let case = |id: &&str| ((*id).to_owned(), case("slider", "material3", 1.));
        ids.iter().map(case).collect::<record::Fields>()
    };
    let merged = |part: Part, ids: &[&str]| {
        let cases = part.merged(&known, drawn(ids)).into_iter();
        let mark = |case: F| case.field("drawn").and_then(F::number) == Some(1.);
        let cases = cases.map(|(id, case)| format!("{id}{}", if mark(case) { "*" } else { "" }));
        cases.collect::<Vec<_>>().join(" ")
    };
    let kinds = |kind: &str| Some(vec![kind.to_owned()]);
    let whole = Part::default();
    assert_eq!(merged(whole, &["new", "a"]), "new* a*");
    let look = Part {
        kinds: None,
        look: Some("material3"),
    };
    assert_eq!(merged(look, &["new", "a"]), "a* b new*");
    let kind = Part {
        kinds: kinds("slider"),
        look: None,
    };
    assert_eq!(merged(kind, &["a"]), "a* c");
    let both = Part {
        kinds: kinds("slider"),
        look: Some("material3"),
    };
    assert_eq!(merged(both, &["a"]), "a* b c");
}

#[test]
fn a_case_without_a_light_scene_is_named() {
    let cases = F::object([("a", F::object([]))]);
    assert_eq!(record::compact(&cases), Err("a: no light scene".to_owned()));
}

#[test]
fn the_sampled_scroll_physics_of_flutter_become_the_recorded_rows() {
    let name = "fixtures/native-motion/flutter-physics.json";
    let (text, known) = recorded(name);
    let rows = known.field("rows").expect("rows").items();
    assert!(physics::text(source(&known), rows) == text, "{name}");
    let sampled = read(name)["rows"].as_array().expect("rows").iter();
    let sampled = sampled.map(|row| {
        let places: Vec<_> = (list(&row["at"]).iter())
            .map(|at| at[1]["top"].clone())
            .collect();
        let name = word(&row["name"]).to_owned();
        (name, json!({"moves": row["moves"], "places": places}))
    });
    let mut taken = json!({"stepMs": 16, "cases": sampled.collect::<Map<_, _>>()});
    let animations = |fact: &V| {
        let from = json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}});
        let fact = with(json!({"from": from, "platform": "Flutter"}), fact.clone());
        let result = convert_motion(json!([fact]), json!({"target": "card"}));
        serde_json::from_value(result).map_err(|error| error.to_string())
    };
    let made = physics::rows(&taken, animations).expect("rows");
    let made: Vec<_> = made.iter().map(F::to_json).collect();
    same!(made, read(name)["rows"]);
    taken["cases"]["PageScrollPhysics"] = NULL;
    assert_eq!(
        physics::rows(&taken, animations),
        Err("the host did not sample PageScrollPhysics".to_owned())
    );
}
