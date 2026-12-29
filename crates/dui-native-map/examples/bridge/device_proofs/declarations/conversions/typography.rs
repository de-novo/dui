use super::*;
#[test]
fn struts_rounding_and_blending() {
    let replies = replay(&[
        // a Flutter height keeps its factor and rounds only the completed line
        (
            Resolved,
            "Flutter",
            true,
            r##"[["painting.TextStyle.height",1.6],["painting.TextStyle.leadingDistribution","even"]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["painting.TextStyle.height",1.6]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.style",{"height":{"value":1.6},"leadingDistribution":{"value":"even"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.style",{"fontSize":{"value":14,"unit":"dp"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.DefaultTextStyle.style",{"height":{"value":1.6},"leadingDistribution":{"value":"even"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.DefaultTextStyle.style",{"fontSize":{"value":14,"unit":"dp"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.style",{"height":{"value":1.6}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.DefaultTextStyle.style",{"height":{"value":1.6}}]]"##,
        ),
        // a resolved multi-word strut family keeps its own style and weight
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"Dui Strut"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"O'Brien Sans"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"Noto Sans (CJK)"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"Mono-2.0"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"思源 黑體"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":""},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":" A"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A "},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A\nB"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A\tB"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"?font"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"@font/name"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A\"B"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A,B"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"A\\B"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢"},"fontWeight":{"value":700},"fontStyle":{"value":"italic"}}]]"##,
        ),
        // an empty Flutter strut supplies no defaults and an unknown one stays open
        (Resolved, "Flutter", false, r##"[]"##),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",null]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontStyle":{"value":null}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"$undefined":true}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle","unknown"]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",false]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",[]]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"other":{"value":null}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontWeight":{}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontWeight":{"$undefined":true}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontStyle":{"value":"slanted"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontFamily":{"value":"Dui Strut","unit":"dp"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontSize":{"value":20,"unit":"dp"},"extra":{"value":true}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"height":{"value":0},"leadingDistribution":{"value":"even"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"height":{"value":0},"leading":{"value":0}}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",null]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{}]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontStyle":{"value":null}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"$undefined":true}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle","unknown"]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",false]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",[]]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"other":{"value":null}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontWeight":{}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontWeight":{"$undefined":true}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontStyle":{"value":"slanted"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontFamily":{"value":"Dui Strut","unit":"dp"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"fontSize":{"value":20,"unit":"dp"},"extra":{"value":true}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"height":{"value":0},"leadingDistribution":{"value":"even"}}]]"##,
        ),
        (
            Open,
            "Flutter",
            false,
            r##"[["widgets.RichText.strutStyle",{"height":{"value":0},"leading":{"value":0}}]]"##,
        ),
        // an explicit text rounding declaration wins over a Flutter strut default in either order
        (
            Raw,
            "Flutter",
            false,
            r##"[["widgets.Text.style",{"height":{"value":1.25},"leadingDistribution":{"value":"even"}},null,{"from":{"syntax":"inline","text":"widgets.Text.style","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}],["widgets.Text.strutStyle",{"fontSize":{"value":20,"unit":"dp"}},null,{"from":{"syntax":"inline","text":"widgets.Text.strutStyle","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}]]"##,
        ),
        (
            Raw,
            "Flutter",
            true,
            r##"[["widgets.Text.style",{"height":{"value":1.25},"leadingDistribution":{"value":"even"}},null,{"from":{"syntax":"inline","text":"widgets.Text.style","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}],["widgets.Text.strutStyle",{"fontSize":{"value":20,"unit":"dp"}},null,{"from":{"syntax":"inline","text":"widgets.Text.strutStyle","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}]]"##,
        ),
        (
            Raw,
            "Flutter",
            false,
            r##"[["widgets.Text.strutStyle",{"fontSize":{"value":20,"unit":"dp"}},null,{"from":{"syntax":"inline","text":"widgets.Text.strutStyle","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}],["widgets.Text.style",{"height":{"value":1.25},"leadingDistribution":{"value":"even"}},null,{"from":{"syntax":"inline","text":"widgets.Text.style","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}]]"##,
        ),
        (
            Raw,
            "Flutter",
            true,
            r##"[["widgets.Text.strutStyle",{"fontSize":{"value":20,"unit":"dp"}},null,{"from":{"syntax":"inline","text":"widgets.Text.strutStyle","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}],["widgets.Text.style",{"height":{"value":1.25},"leadingDistribution":{"value":"even"}},null,{"from":{"syntax":"inline","text":"widgets.Text.style","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}}]]"##,
        ),
        // a Flutter layer paint supplies the style operator, independently of image tint and drawing calls
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","srcOver"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","clear"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","src"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","dst"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","dstOver"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","srcIn"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","dstIn"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","srcOut"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","dstOut"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","srcATop"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","dstATop"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","xor"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","plus"]]"##,
        ),
        (
            Resolved,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","modulate"]]"##,
        ),
        (Resolved, "Flutter", false, r##"[]"##),
        (
            Open,
            "Flutter",
            false,
            r##"[["dart:ui.Paint.blendMode","notAMode"]]"##,
        ),
    ]);
    // a Flutter height keeps its factor and rounds only the completed line
    let r = &replies[0..8];
    assert_eq!(
        r[0],
        data(
            r##"{"lineHeight":{"kind":"number","value":1.6},"fontMetricsRounding":{"kind":"keyword","value":"line-from-bottom"},"leadingDistribution":{"kind":"number","value":0.5}}"##
        )
    );
    assert_eq!(r[1], json!({}));
    assert_eq!(
        r[2],
        data(
            r##"{"lineHeight":{"kind":"number","value":1.6},"fontMetricsRounding":{"kind":"keyword","value":"line-from-bottom"},"leadingDistribution":{"kind":"number","value":0.5}}"##
        )
    );
    assert!(r[3].get("fontMetricsRounding").is_none());
    assert_eq!(
        r[4],
        data(
            r##"{"lineHeight":{"kind":"number","value":1.6},"fontMetricsRounding":{"kind":"keyword","value":"line-from-bottom"},"leadingDistribution":{"kind":"number","value":0.5}}"##
        )
    );
    assert!(r[5].get("fontMetricsRounding").is_none());
    assert_eq!(r[6], json!({}));
    assert_eq!(
        r[7],
        data(
            r##"{"lineHeight":{"kind":"number","value":1.6},"fontMetricsRounding":{"kind":"keyword","value":"line-from-bottom"},"leadingDistribution":{"kind":"keyword","value":"proportional"}}"##
        )
    );
    // a resolved multi-word strut family keeps its own style and weight
    let r = &replies[8..24];
    assert_eq!(
        r[0]["lineStrutFontFamily"],
        json!({"kind":"keyword","value":"\"Dui Strut\""})
    );
    assert_eq!(
        r[0]["lineStrutFontWeight"],
        json!({"kind":"number","value":700})
    );
    assert_eq!(
        r[0]["lineStrutFontStyle"],
        json!({"kind":"keyword","value":"italic"})
    );
    assert_eq!(
        r[1]["lineStrutFontFamily"],
        json!({"kind":"keyword","value":"\"O'Brien Sans\""})
    );
    assert_eq!(
        r[2]["lineStrutFontFamily"],
        json!({"kind":"keyword","value":"\"Noto Sans (CJK)\""})
    );
    assert_eq!(
        r[3]["lineStrutFontFamily"],
        json!({"kind":"keyword","value":"\"Mono-2.0\""})
    );
    assert_eq!(
        r[4]["lineStrutFontFamily"],
        json!({"kind":"keyword","value":"\"思源 黑體\""})
    );
    assert_eq!(r[5], json!({}));
    assert_eq!(r[6], json!({}));
    assert_eq!(r[7], json!({}));
    assert_eq!(r[8], json!({}));
    assert_eq!(r[9], json!({}));
    assert_eq!(r[10], json!({}));
    assert_eq!(r[11], json!({}));
    assert_eq!(r[12], json!({}));
    assert_eq!(r[13], json!({}));
    assert_eq!(r[14], json!({}));
    assert_eq!(r[15], json!({}));
    // an empty Flutter strut supplies no defaults and an unknown one stays open
    let r = &replies[24..55];
    assert_eq!(r[0], json!({}));
    assert_eq!(r[1], json!({}));
    assert_eq!(r[2], json!({}));
    assert_eq!(r[3], json!({}));
    assert_eq!(r[4], json!({}));
    assert_eq!(r[5], json!({}));
    assert_eq!(r[6], json!({}));
    assert_eq!(r[7], json!({}));
    assert_eq!(r[8], json!({}));
    assert_eq!(r[9], json!({}));
    assert_eq!(r[10], json!({}));
    assert_eq!(r[11], json!({}));
    assert_eq!(r[12], json!({}));
    assert_eq!(r[13], json!({}));
    assert_eq!(r[14], json!({}));
    assert_eq!(r[15], json!({}));
    assert_eq!(r[16], json!({}));
    assert_eq!(r[17], json!({}));
    assert_eq!(r[18], json!({}));
    assert_eq!(r[19], json!({}));
    assert_eq!(r[20], json!({}));
    assert_eq!(r[21], json!({}));
    assert_eq!(r[22], json!({}));
    assert_eq!(r[23], json!({}));
    assert_eq!(r[24], json!({}));
    assert_eq!(r[25], json!({}));
    assert_eq!(r[26], json!({}));
    assert_eq!(r[27], json!({}));
    assert_eq!(r[28], json!({}));
    assert_eq!(r[29], json!({}));
    assert_eq!(r[30], json!({}));
    // an explicit text rounding declaration wins over a Flutter strut default in either order
    let r = &replies[55..59];
    assert_eq!(r[0]["unresolvedStyle"], json!([]));
    assert_eq!(
        last(&r[0]["style"], "fontMetricsRounding")["value"],
        json!({"kind":"keyword","value":"line-from-bottom"})
    );
    assert_eq!(
        last(&r[0]["style"], "fontMetricsRounding")["from"]["text"],
        "widgets.Text.style"
    );
    assert_eq!(r[1]["unresolvedStyle"], json!([]));
    assert_eq!(
        last(&r[1]["style"], "fontMetricsRounding")["value"],
        json!({"kind":"keyword","value":"line-from-bottom"})
    );
    assert_eq!(
        last(&r[1]["style"], "fontMetricsRounding")["from"]["text"],
        "widgets.Text.style"
    );
    assert_eq!(r[2]["unresolvedStyle"], json!([]));
    assert_eq!(
        last(&r[2]["style"], "fontMetricsRounding")["value"],
        json!({"kind":"keyword","value":"line-from-bottom"})
    );
    assert_eq!(
        last(&r[2]["style"], "fontMetricsRounding")["from"]["text"],
        "widgets.Text.style"
    );
    assert_eq!(r[3]["unresolvedStyle"], json!([]));
    assert_eq!(
        last(&r[3]["style"], "fontMetricsRounding")["value"],
        json!({"kind":"keyword","value":"line-from-bottom"})
    );
    assert_eq!(
        last(&r[3]["style"], "fontMetricsRounding")["from"]["text"],
        "widgets.Text.style"
    );
    // a Flutter layer paint supplies the style operator, independently of image tint and drawing calls
    let r = &replies[59..75];
    assert_eq!(
        r[0],
        json!({"blendMode":{"kind":"keyword","value":"normal"}})
    );
    assert_eq!(
        r[1],
        json!({"blendMode":{"kind":"keyword","value":"clear"}})
    );
    assert_eq!(
        r[2],
        json!({"blendMode":{"kind":"keyword","value":"source"}})
    );
    assert_eq!(
        r[3],
        json!({"blendMode":{"kind":"keyword","value":"destination"}})
    );
    assert_eq!(
        r[4],
        json!({"blendMode":{"kind":"keyword","value":"destination-over"}})
    );
    assert_eq!(
        r[5],
        json!({"blendMode":{"kind":"keyword","value":"source-in"}})
    );
    assert_eq!(
        r[6],
        json!({"blendMode":{"kind":"keyword","value":"destination-in"}})
    );
    assert_eq!(
        r[7],
        json!({"blendMode":{"kind":"keyword","value":"source-out"}})
    );
    assert_eq!(
        r[8],
        json!({"blendMode":{"kind":"keyword","value":"destination-out"}})
    );
    assert_eq!(
        r[9],
        json!({"blendMode":{"kind":"keyword","value":"source-atop"}})
    );
    assert_eq!(
        r[10],
        json!({"blendMode":{"kind":"keyword","value":"destination-atop"}})
    );
    assert_eq!(r[11], json!({"blendMode":{"kind":"keyword","value":"xor"}}));
    assert_eq!(
        r[12],
        json!({"blendMode":{"kind":"keyword","value":"plus"}})
    );
    assert_eq!(
        r[13],
        json!({"blendMode":{"kind":"keyword","value":"modulate"}})
    );
    assert_eq!(r[14], json!({}));
}
