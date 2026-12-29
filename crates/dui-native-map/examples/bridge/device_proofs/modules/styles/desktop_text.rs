//! Qt Quick and WinUI text, directions, themes and grouped declarations.
use super::desktop::{BLUE, INK, QT, WIN, gaps, length, read, styles};
use super::*;

#[test]
fn resolved_text_properties_keep_their_owner_measurement_and_position() {
    let q = &format!("{QT}Text");
    let w = &format!("{WIN}TextBlock");
    let props = || {
        ordered! {
            "font": ordered! {
                "family": "Inter",
                "pointSize": 12,
                "weight": "Font.DemiBold",
                "italic": true,
            },
            "color": INK,
        }
    };
    let screen = json!({"environment":{"qtVersion":"6.12.1","logicalDotsPerInchY":96}});
    let mut checks = Checks::default();
    checks.then(
        vec![
            read(q, props(), screen),
            read(
                w,
                ordered! {
                    "FontFamily": json!({"Source":"Inter"}),
                    "FontSize": 16,
                    "FontWeight": json!({"Weight":600}),
                    "FontStyle": "Italic",
                    "Foreground": INK,
                },
                json!({}),
            ),
            read(w, json!({"CharacterSpacing":-30}), json!({})),
            read(
                q,
                ordered! {"lineHeightMode": "Text.FixedHeight", "lineHeight": 18},
                json!({}),
            ),
        ],
        |r| {
            let [qt, win, spaced, tall] = styles(r);
            assert_eq!(qt, win);
            assert_eq!(qt["fontSize"], length(16.0));
            assert_eq!(
                spaced["letterSpacing"],
                json!({"kind":"length","value":-0.03,"unit":"em"})
            );
            assert_eq!(tall["lineHeight"], length(18.0));
        },
    );
    gaps(
        &mut checks,
        vec![
            read(q, props(), json!({})),
            read(
                q,
                json!({"font":{"features":{"liga":0}}}),
                json!({"environment":{"qtVersion":"6.5"}}),
            ),
            read(q, json!({"wrapMode":"TextEdit.WordWrap"}), json!({})),
            read(w, json!({"FontStyle":"FontStyle.Oblique"}), json!({})),
        ],
    );
    checks.finish();
}

#[test]
fn explicit_directions_and_themes_select_only_their_own_members() {
    let border = &format!("{WIN}Border");
    let themes = || ordered! {"Light": json!({"Ink":BLUE}), "Dark": json!({"Ink":INK})};
    let paint = || json!({"Background":{"ThemeResource":"Ink"}});
    let mut checks = Checks::default();
    for (theme, value) in [("Light", "#1020ffff"), ("Dark", "#4080ff80")] {
        let options = json!({"environment":{"requestedTheme":theme,"themeDictionaries":themes()}});
        checks.then(vec![read(border, paint(), options)], move |r| {
            let [set] = styles(r);
            assert_eq!(set["background"], json!({"kind":"color","value":value}));
        });
    }
    let physical = || {
        ordered! {"Padding": ordered! {"Left": 0, "Right": 6, "Top": 2, "Bottom": 5}}
    };
    let rtl = || json!({"direction":"rtl"});
    checks.then(
        vec![
            read(border, physical(), rtl()),
            read(
                format!("{QT}Row"),
                ordered! {"padding": 2, "bottomPadding": 5, "leftPadding": 0, "rightPadding": 6},
                rtl(),
            ),
        ],
        |r| {
            let [win, qt] = styles(r);
            assert_eq!(win["paddingEnd"], length(0.0));
            assert_eq!(win["paddingStart"], length(6.0));
            assert_eq!(win, qt);
        },
    );
    gaps(
        &mut checks,
        vec![
            read(
                border,
                paint(),
                json!({"environment":{"themeDictionaries":themes()}}),
            ),
            read(
                border,
                paint(),
                json!({"environment":{"requestedTheme":"Dark","themeDictionaries":{"Light":{"Ink":BLUE}}}}),
            ),
            read(border, physical(), json!({ "direction": undefined() })),
            read(border, json!({"Padding":{"Left":2,"Right":3}}), json!({})),
            read(format!("{WIN}Image"), json!({"CornerRadius":3}), json!({})),
            read(
                format!("{QT}Rectangle"),
                json!({"border":{"width":3,"pixelAligned":true}}),
                json!({}),
            ),
        ],
    );
    checks.finish();
}

#[test]
fn grouped_declarations_use_the_measured_screen_and_preserve_precedence() {
    let text = &format!("{QT}Text");
    let mut checks = Checks::default();
    for (dots, px) in [(96, 16.0), (144, 24.0)] {
        checks.then(
            vec![read(
                text,
                json!({"font":{"pointSize":12}}),
                json!({"environment":{"logicalDotsPerInchY":dots}}),
            )],
            move |r| {
                let [size] = styles(r);
                assert_eq!(size, json!({ "fontSize": length(px) }));
            },
        );
    }
    checks.then(
        vec![
            read(text, json!({"font":{"kerning":false}}), json!({})),
            read(
                text,
                json!({"font":ordered! {"kerning": false, "features": json!({"kern":1})}}),
                json!({}),
            ),
            read(
                text,
                json!({"font":ordered! {
                    "features": json!({"liga":1}),
                    "kerning": false,
                    "variableAxes": ordered! {"wght": 700, "wdth": 80},
                }}),
                json!({}),
            ),
        ],
        |r| {
            let kern =
                |value: i32| json!({"kind":"fontFeatures","settings":[{"tag":"kern","value":value}]});
            let [own, listed, tagged] = styles(r);
            assert_eq!(own, json!({ "fontFeatures": kern(0) }));
            assert_eq!(listed, json!({ "fontFeatures": kern(1) }));
            assert_eq!(
                tagged["fontFeatures"],
                json!({"kind":"fontFeatures","settings":[{"tag":"kern","value":0},{"tag":"liga","value":1}]})
            );
            assert_eq!(
                tagged["fontVariationAxes"],
                json!({"kind":"fontVariationAxes","axes":[
                    {"tag":"wdth","value":80,"origin":"explicit"},
                    {"tag":"wght","value":700,"origin":"explicit"}
                ]})
            );
        },
    );
    checks.then(
        vec![
            read(
                format!("{QT}Grid"),
                ordered! {"rowSpacing": 0, "spacing": 8},
                json!({}),
            ),
            read(
                format!("{WIN}Grid"),
                ordered! {"ColumnSpacing": 8, "RowSpacing": 0},
                json!({}),
            ),
        ],
        |r| {
            let [qt, win] = styles(r);
            assert_eq!(qt, json!({"rowGap":length(0.0),"columnGap":length(8.0)}));
            assert_eq!(qt, win);
        },
    );
    let rectangle = &format!("{QT}Rectangle");
    let stroke = |aligned: bool| json!({"border":ordered! {"width": 1, "pixelAligned": aligned}});
    checks.then(
        vec![
            read(
                rectangle,
                stroke(true),
                json!({"environment":{"devicePixelRatio":1.5}}),
            ),
            read(rectangle, stroke(false), json!({})),
        ],
        |r| {
            let [aligned, plain] = styles(r);
            assert_eq!(aligned, json!({ "borderWidth": length(2.0 / 1.5) }));
            assert_eq!(plain, json!({ "borderWidth": length(1.0) }));
        },
    );
    gaps(
        &mut checks,
        vec![
            read(text, json!({"font":{"kerning":1}}), json!({})),
            read(
                text,
                json!({"font":{"features":{"liga":4_294_967_296_u64}}}),
                json!({}),
            ),
            read(
                rectangle,
                json!({"border":{"pixelAligned":true}}),
                json!({}),
            ),
        ],
    );
    checks.finish();
}
