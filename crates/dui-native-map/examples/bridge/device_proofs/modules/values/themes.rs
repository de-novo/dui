//! The colors that a Material or Compose theme gives to the controls in it.
use super::*;
use std::collections::BTreeSet;

pub(super) fn widget(kind: &str, given: V) -> V {
    json!({"type":format!("material.{kind}"),"arguments":given})
}
pub(super) fn data(given: V) -> V {
    widget("ThemeData", given)
}
fn switch() -> V {
    widget("Switch", json!({"value":true}))
}
pub(super) fn app(more: V, home: V) -> V {
    widget("MaterialApp", merged(more, json!({ "home": home })))
}
fn themed(theme: V) -> V {
    app(json!({ "theme": theme }), switch())
}
fn seeded(color: &str, more: V) -> V {
    widget(
        "ColorScheme.fromSeed",
        merged(json!({ "seedColor": color }), more),
    )
}
fn on(platform: &str, root: V) -> V {
    let place = json!({"platform":platform,"location":{"file":"app","line":1,"column":1}});
    tree(merged(place, root), returns("convert", json!({})))
}
/// Every control in the order of its tree, and every reason that is open.
pub(super) struct Shown {
    pub controls: Vec<V>,
    pub open: Vec<String>,
}
impl Shown {
    pub fn first(&self) -> &V {
        self.controls.first().expect("a control")
    }
}
fn read(reply: &V) -> Shown {
    let nodes = nodes(value(reply));
    let open = nodes
        .iter()
        .filter_map(|node| node["unresolvedStyle"].as_array())
        .flatten()
        .map(|row| said(&row["reason"]).to_owned())
        .collect();
    let controls = nodes
        .iter()
        .filter(|node| !absent(node, "control") && !node["control"].is_null())
        .map(|node| node["control"].clone())
        .collect();
    Shown { controls, open }
}
fn shown_on(platform: &str, roots: Vec<V>) -> Vec<Shown> {
    let steps = roots.into_iter().map(|root| on(platform, root)).collect();
    run(steps).iter().map(read).collect()
}
pub(super) fn shown(roots: Vec<V>) -> Vec<Shown> {
    shown_on("flutter", roots)
}

#[test]
fn a_seed_color_makes_the_schemes_that_materials_own_library_makes() {
    let rules = include_str!("../../../../../../../rules/input/theme-colors.v1.json");
    let fixture: V = serde_json::from_str(include_str!(
        "../../../../../../../fixtures/tonal-schemes.json"
    ))
    .expect("tonal schemes");
    let cases = list(&fixture["cases"]);
    let bytes = |hex: &V| {
        let hex = said(hex);
        [1, 3, 5].map(|at| i64::from_str_radix(&hex[at..at + 2], 16).expect("a byte"))
    };
    let mut steps = vec![hold("rules", raw(rules))];
    steps.extend(cases.iter().map(|case| {
        let scheme = json!({
            "seed": bytes(&case["seed"]),
            "style": case["style"],
            "scheme": case["scheme"],
            "facts": reference("rules.tonal"),
        });
        call("@readers.androidValue", json!(["scheme", scheme]))
    }));
    let rows = run(steps);
    let mut near = 0.;
    for (case, row) in cases.iter().zip(&rows[1..]) {
        let made = value(row).as_object().expect("a scheme");
        let colors = case["colors"].as_object().expect("colors");
        let mut roles: BTreeSet<_> = colors.keys().collect();
        let tint = "surfaceTint".to_owned();
        assert!(roles.insert(&tint));
        assert_eq!(made.keys().collect::<BTreeSet<_>>(), roles);
        for (role, wanted) in colors {
            let apart = bytes(wanted)
                .iter()
                .zip(list(&made[role]))
                .map(|(byte, made)| {
                    let zero = *made == number("-0");
                    let made = made.as_f64().or(zero.then_some(0.));
                    (*byte as f64 - made.expect("a channel")).abs()
                })
                .fold(0., f64::max);
            assert!(apart <= 1., "{case} {role}: {wanted} and {}", made[role]);
            assert!(list(&made[role]).len() >= 3);
            near += apart;
        }
    }
    // A few colors are one step of 255 away, where the library rounds before the last step.
    assert!(near < cases.len() as f64, "{near} colors are not the same");
}

#[test]
fn a_control_has_the_colors_of_the_theme_for_each_scheme_apart() {
    let light = widget("ColorScheme.light", json!({"primary":"#c00000"}));
    let dark = widget("ColorScheme.dark", json!({"primary":"#80FF80"}));
    let more = json!({
        "theme":data(json!({"colorScheme":light})),
        "darkTheme":data(json!({"colorScheme":dark})),
    });
    let rows = run(vec![
        on("flutter", app(more, switch())),
        call_as(
            "known",
            "actions.looks.tokens",
            json!(["flutter", "switch"]),
        ),
        show(reference("known.size")),
    ]);
    let found = read(&rows[0]);
    assert!(found.open.is_empty(), "{:?}", found.open);
    let control = found.first();
    assert!(absent(control, "scheme"));
    let colors = &control["colors"];
    assert_eq!(
        colors["primary"],
        json!({"light":"#c00000","dark":"#80ff80"})
    );
    // api.flutter.dev ColorScheme.primaryContainer: "If unset, defaults to primary".
    assert_eq!(colors["primaryContainer"], colors["primary"]);
    assert_eq!(
        colors["surface"],
        json!({"light":"#ffffff","dark":"#121212"})
    );
    assert!(absent(colors, "tertiary"));
    let names: BTreeSet<_> = colors
        .as_object()
        .expect("colors")
        .keys()
        .map(String::as_str)
        .collect();
    let known: BTreeSet<_> = list(value(&rows[1])).iter().map(said).collect();
    assert_eq!(names, known);
    // Only a Set or a Map has a size. A list has none.
    assert_eq!(rows[2], known.len());
}

#[test]
fn a_theme_without_another_one_decides_the_scheme_and_so_does_the_mode() {
    let red = data(json!({"colorSchemeSeed":"#ff0000"}));
    let night = data(json!({"colorSchemeSeed":"#ff0000","brightness":"Brightness.dark"}));
    let found = shown(vec![
        themed(red.clone()),
        app(
            json!({"theme":red,"themeMode":"ThemeMode.system"}),
            switch(),
        ),
        themed(night.clone()),
        app(
            json!({"theme":red,"darkTheme":night,"themeMode":"ThemeMode.dark"}),
            switch(),
        ),
        // A theme that sets no color keeps those of the look.
        themed(data(json!({}))),
    ]);
    for (at, scheme) in ["light", "light", "dark", "dark", "light"]
        .iter()
        .enumerate()
    {
        assert_eq!(found[at].first()["scheme"], *scheme, "case {at}");
    }
    let primary = found[3].first()["colors"]["primary"]
        .as_object()
        .expect("colors");
    assert_eq!(primary.keys().collect::<Vec<_>>(), ["dark"]);
    assert!(absent(found[4].first(), "colors"));
}

#[test]
fn the_nearest_theme_wins_and_a_copy_keeps_the_colors_that_it_does_not_change() {
    let outer = data(json!({"colorScheme":seeded("#0000ff", json!({}))}));
    let within = |inner: V| {
        let home = widget("Theme", json!({"data":inner,"child":switch()}));
        app(json!({"theme":outer}), home)
    };
    let copy = widget("ColorScheme.copyWith", json!({"primary":"#123456"}));
    let found = shown(vec![
        themed(outer.clone()),
        within(widget("ThemeData.copyWith", json!({"colorScheme":copy}))),
        within(widget("ThemeData.copyWith", json!({}))),
        within(data(json!({}))),
    ]);
    let around = &found[0].first()["colors"];
    assert!(around.is_object());
    assert_eq!(
        found[1].first()["colors"],
        merged(around.clone(), json!({"primary":{"light":"#123456"}}))
    );
    assert_eq!(&found[2].first()["colors"], around);
    assert!(absent(found[3].first(), "colors"));
}

#[test]
fn the_parts_that_a_control_makes_of_its_content_have_the_colors_around_it() {
    let scheme = widget("ColorScheme.light", json!({"onSurface":"#c00000"}));
    let toggles = widget(
        "ToggleButtons",
        json!({"children":["A","B"],"isSelected":[true,false]}),
    );
    let theme = data(json!({ "colorScheme": scheme }));
    let found = shown(vec![app(json!({ "theme": theme }), toggles)]);
    let colors: Vec<_> = found[0]
        .controls
        .iter()
        .filter(|control| control["kind"] == "segment")
        .map(|control| &control["colors"]["onSurface"])
        .collect();
    let red = json!({"light":"#c00000"});
    assert_eq!(colors, [&red, &red]);
}

#[test]
fn a_scheme_that_is_not_known_stays_open() {
    let schemes = [
        seeded("Theme.of(context).primaryColor", json!({})),
        seeded("#ff0000", json!({"contrastLevel":0.5})),
        seeded(
            "#ff0000",
            json!({"dynamicSchemeVariant":"DynamicSchemeVariant.content"}),
        ),
        widget("ColorScheme.light", json!({"primary":"$brand"})),
        widget("ColorScheme.fromSwatch", json!({})),
    ];
    let roots = schemes.map(|scheme| themed(data(json!({ "colorScheme": scheme }))));
    let found = shown(roots.to_vec());
    assert_eq!(found.len(), 5);
    for shown in found {
        assert!(absent(shown.first(), "colors"));
        assert_eq!(
            shown.open,
            ["What theme.colorScheme does to material.MaterialApp is not converted"]
        );
    }
}

#[test]
fn a_compose_theme_changes_the_baseline_colors_and_the_nearest_one_wins() {
    let compose = |kind: &str, given: V| json!({"type":kind,"arguments":given});
    let button = || compose("Button", json!({"content":["OK"]}));
    let theme = |scheme: V, content: V| {
        compose(
            "MaterialTheme",
            json!({"colorScheme":scheme,"content":content}),
        )
    };
    let made = |name: &str, given: V| compose(&format!("androidx.compose.material3.{name}"), given);
    let red = made("darkColorScheme", json!({"primary":"#ff8080"}));
    let bare = compose("MaterialTheme", json!({"content":button()}));
    let copy = made("ColorScheme.copy", json!({"onPrimary":"#000000"}));
    let found = shown_on(
        "compose",
        vec![
            theme(red.clone(), button()),
            theme(red.clone(), bare),
            theme(red, theme(copy, button())),
            // The palette of the wallpaper is known to the device only.
            theme(made("dynamicLightColorScheme", json!({})), button()),
        ],
    );
    let primary = json!({"primary":{"dark":"#ff8080"}});
    assert_eq!(found[0].first()["scheme"], "dark");
    assert_eq!(found[0].first()["colors"], primary);
    assert!(found[0].open.is_empty(), "{:?}", found[0].open);
    assert_eq!(found[1].first()["colors"], primary);
    assert_eq!(
        found[2].first()["colors"],
        merged(primary, json!({"onPrimary":{"dark":"#000000"}}))
    );
    assert!(absent(found[3].first(), "colors"));
    assert_eq!(
        found[3].open,
        ["What colorScheme does to MaterialTheme is not converted"]
    );
}
