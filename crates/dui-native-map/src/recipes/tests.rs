use super::*;

fn read(recipe: Recipe, json: &str) -> Option<Answer> {
    recipe.read(&serde_json::from_str(json).expect("recipe input"))
}

#[test]
fn contrast_precedes_level_and_all_missing_facts_are_reported() {
    let variants =
        r#""variants":{"light":[1,1,1,255],"dark/high":[2,2,2,255],"dark/elevated":[3,3,3,255]}"#;
    let pick = |env| {
        read(
            Recipe::Variant,
            &format!(r#"{{{variants},"follows":true,"environment":{env}}}"#),
        )
    };
    let Some(Answer::Typed { value, .. }) = pick(
        r#"{"colorScheme":"dark","contrast":"high","level":"elevated","accentColor":"multicolor"}"#,
    ) else {
        panic!("expected the contrast variant")
    };
    assert_eq!(bytes(&value), Some([2, 2, 2, 255]));
    let Some(Answer::Problem { reason }) = pick(r#"{"contrast":"__proto__"}"#) else {
        panic!("missing appearance")
    };
    assert_eq!(
        reason,
        r#"The color depends on the environment: colorScheme and accentColor "multicolor" and a known contrast and level"#
    );
}

#[test]
fn only_byte_colors_and_tagged_stops_are_accepted() {
    assert!(
        read(
            Recipe::GradientColors,
            r#"{"args":{"colors":{"value":[[0,1,2,255],[0.5,1,2,255]]}}}"#
        )
        .is_none()
    );
    assert!(read(Recipe::GradientStops,r#"{"args":{"stops":{"value":[{"type":"stop","location":{"value":1},"color":{"value":[1,2,3,4]}}]}}}"#).is_none());
}

#[test]
fn matrix_steps_apply_before_the_receiver_and_require_a_tag() {
    let args = r#""args":{"x":{"value":2},"self":{"value":[3,0,0,1,1,0]}}"#;
    let run = |tag| {
        read(
            Recipe::MatrixTranslate,
            &format!(r#"{{{args},"types":{{"self":"{tag}"}}}}"#),
        )
    };
    assert!(run("矩阵").is_none());
    let Some(Answer::Typed { value, .. }) = run("matrix") else {
        panic!("expected a matrix")
    };
    assert_eq!(value.items()[12].number(), Some(7.));
}
