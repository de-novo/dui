//! TextKit, UIKit and SwiftUI inputs. Preserve shared font and leading facts.
use super::swift::{hosted, ink, modifier, title};
use super::*;
const LINES: &str = "Harbour\nBridge\nLantern";
const DAWN: &str = "Harbour lights at dawn";
const HARBOUR: &str = "The harbour lights go out one after another when morning comes";
const HEBREW: &str = "שלום עולם טוב מאוד";
const LABEL: &str = "UILabel";
const ATTR: &str = "NSAttributedString";
const FIRST: &str = "NSLayoutManager";
const SECOND: &str = "NSTextLayoutManager";
const CLIP: &str = "byClipping";
const WRAP: &str = "byWordWrapping";
const CUT: &str = "byTruncatingTail";
fn label(key: &str, v: Js) -> Js {
    fact(&format!("UIKit.UILabel.{key}"), v)
}
fn para(key: &str, v: Js) -> Js {
    fact(&format!("UIKit.NSParagraphStyle.{key}"), v)
}
fn limit(n: f64) -> Js {
    label("numberOfLines", numeric(n))
}
fn mode(s: &str) -> Js {
    label("lineBreakMode", text(s))
}
fn tighten(on: bool) -> Js {
    label("allowsDefaultTighteningForTruncation", boolean(on))
}
fn align(s: &str) -> Js {
    label("textAlignment", text(s))
}
fn swift(blue: Js, s: &str, [w, h]: [f64; 2], font: Js, extras: &[Js]) -> Js {
    let mut facts = vec![
        modifier("font(_:)", font),
        modifier("foregroundStyle(_:)", ink(blue)),
    ];
    facts.extend(extras);
    hosted(
        w,
        h,
        object([
            ("view", text("Text")),
            ("text", text(s)),
            ("facts", list(&facts)),
        ]),
    )
}
fn stop(align: &str, n: f64, options: Js) -> Js {
    let args = object([
        ("textAlignment", wrap(text(align))),
        ("location", dp(numeric(n))),
    ]);
    if options != NONE {
        store(args, "options", wrap(options))
    }
    object([
        (
            "api",
            text("UIKit.NSTextTab.init(textAlignment:location:options:)"),
        ),
        ("args", args),
    ])
}
struct Texts {
    out: Js,
    blue: Js,
    color: Js,
    leading: [Js; 3],
}
impl Texts {
    fn add(&self, key: &str, result: Js) {
        store(self.out, &format!("text-{key}"), result)
    }
    fn sample(&self, system: &str, s: &str, [w, h]: [f64; 2], extra: &[Js], first: Js) -> Js {
        let mut facts = vec![first, self.color];
        if let Some(i) = [ATTR, FIRST, SECOND]
            .iter()
            .position(|&name| name == system)
        {
            facts.push(self.leading[i])
        }
        facts.extend(extra);
        object([
            ("size", size(w, h)),
            (
                "root",
                view(system, [0., 0., w, h], &facts, object([("text", text(s))])),
            ),
        ])
    }
    fn plain(&self, system: &str, s: &str, size: [f64; 2], extra: &[Js]) -> Js {
        self.sample(
            system,
            s,
            size,
            extra,
            font(
                17.,
                if s.starts_with(HEBREW) {
                    "Arial"
                } else {
                    "Helvetica Neue"
                },
            ),
        )
    }
    fn styles(&self) {
        let base = title();
        for (key, h) in [("title", 112.), ("tight", 104.), ("loose", 116.)] {
            let style = if key == "title" {
                base
            } else {
                object([
                    ("api", text("SwiftUICore.Font.leading(_:)")),
                    (
                        "args",
                        object([("self", wrap(base)), ("leading", wrap(text(key)))]),
                    ),
                ])
            };
            self.add(
                &format!("style-{key}"),
                swift(self.blue, LINES, [160., h], style, &[]),
            )
        }
        self.add(
            "scale-secondary",
            swift(
                self.blue,
                "Harbour lights",
                [260., 52.],
                object([("api", text("SwiftUICore.Font.largeTitle"))]),
                &[modifier(
                    "textScale(_:isEnabled:)",
                    object([
                        ("scale", wrap(text("secondary"))),
                        ("isEnabled", wrap(boolean(true))),
                    ]),
                )],
            ),
        );
        for (key, a) in [
            ("start", "natural"),
            ("center", "center"),
            ("end", "right"),
            ("decimal", "natural"),
        ] {
            let options = if key == "decimal" {
                object([("columnTerminators", wrap(text(".")))])
            } else {
                NONE
            };
            self.add(
                &format!("tabs-{key}"),
                self.plain(
                    SECOND,
                    "a\t12.5\t7.25\nbridge\t3.75\t10.5",
                    [200., 48.],
                    &[para(
                        "tabStops",
                        list(&[stop(a, 90., options), stop(a, 160., options)]),
                    )],
                ),
            )
        }
        for kind in ["Invisible", "Control"] {
            let case = self.plain(
                FIRST,
                "one two\tthree\nfour",
                [160., 48.],
                &[
                    para("tabStops", list(&[stop("natural", 90., NONE)])),
                    fact(
                        &format!("UIKit.NSLayoutManager.shows{kind}Characters"),
                        boolean(true),
                    ),
                ],
            );
            if kind == "Invisible" {
                store(case, "shows", text("one␣two\tthree\nfour"))
            }
            self.add(&format!("marks-{}", kind.to_lowercase()), case)
        }
    }
    fn attributes(&self) {
        self.add(
            "spacing-before",
            self.plain(
                ATTR,
                LINES,
                [120., 88.],
                &[distance(
                    "UIKit.NSParagraphStyle.paragraphSpacingBefore",
                    10.,
                )],
            ),
        );
        let multiple = self.plain(
            LABEL,
            LINES,
            [120., 90.],
            &[limit(3.), para("lineHeightMultiple", numeric(1.5))],
        );
        store(
            multiple,
            "gap",
            object([
                ("of", text("host")),
                (
                    "what",
                    text(
                        "Mac Catalyst puts the baselines of these lines on whole points, and an iPhone on the half points where dui has them.",
                    ),
                ),
            ]),
        );
        self.add("line-multiple", multiple);
        self.add(
            "fixed-advance",
            self.plain(
                ATTR,
                "Illimited",
                [160., 28.],
                &[distance(
                    "UIKit.UIFontDescriptor.AttributeName.fixedAdvance",
                    15.,
                )],
            ),
        );
        self.add(
            "no-leading",
            self.sample(
                ATTR,
                LINES,
                [160., 140.],
                &[fact(
                    "UIKit.NSStringDrawingOptions.usesFontLeading",
                    boolean(false),
                )],
                font(40., "Times New Roman"),
            ),
        );
        for (key, style) in [
            ("underlined", "underlineStyle"),
            ("struck", "strikethroughStyle"),
        ] {
            self.add(
                &format!("{key}-words"),
                self.plain(
                    FIRST,
                    "one two  three",
                    [140., 28.],
                    &[fact(
                        &format!("UIKit.NSAttributedString.Key.{style}"),
                        strings(&["single", "byWord"]),
                    )],
                ),
            )
        }
        self.add(
            "letterpress",
            self.sample(
                LABEL,
                "Pressed",
                [120., 37.],
                &[fact(
                    "UIKit.NSAttributedString.Key.textEffect",
                    text("letterpressStyle"),
                )],
                font(32., "Helvetica Neue"),
            ),
        );
        let path = object([
            ("data", text("M0 0H56V36H0Z")),
            ("fillType", text("nonZero")),
        ]);
        self.add(
            "exclusion",
            self.plain(
                FIRST,
                HARBOUR,
                [160., 116.],
                &[fact("UIKit.NSTextContainer.exclusionPaths", list(&[path]))],
            ),
        );
        for (key, fmt, markers) in [
            ("decimal", "{decimal}.", ["1.", "2.", "3."]),
            ("roman", "{upper-roman})", ["I)", "II)", "III)"]),
        ] {
            let def = object([("markerFormat", text(fmt)), ("listOptions", array())]);
            let case = self.plain(
                SECOND,
                LINES,
                [160., 72.],
                &[para("textLists", list(&[def]))],
            );
            let shows = markers
                .iter()
                .zip(LINES.lines())
                .map(|(m, s)| format!("{m}\t{s}"))
                .collect::<Vec<_>>()
                .join("\n");
            store(case, "shows", text(&shows));
            self.add(&format!("list-{key}"), case)
        }
    }
    fn line(&self, key: &str, s: &str, width: f64, count: f64, kind: &str, a: &str) {
        self.add(
            key,
            self.plain(
                LABEL,
                s,
                [width, count * 20.],
                &[limit(count), mode(kind), align(a), tighten(false)],
            ),
        )
    }
    fn clipping(&self) {
        self.add(
            "cut-tail",
            self.plain(
                LABEL,
                HARBOUR,
                [168., 40.],
                &[limit(2.), mode(CUT), tighten(false)],
            ),
        );
        self.add(
            "tightened",
            self.plain(
                LABEL,
                DAWN,
                [168., 20.],
                &[mode(CUT), limit(1.), tighten(true)],
            ),
        );
        for (key, s, w, a) in [
            ("center", DAWN, 120., "center"),
            ("right", DAWN, 120., "right"),
            ("rtl", HEBREW, 90., "natural"),
            ("rtl-center", HEBREW, 90., "center"),
            ("rtl-left", HEBREW, 90., "left"),
        ] {
            self.line(&format!("clipped-{key}"), s, w, 1., CLIP, a)
        }
        self.line(
            "clipped-paragraphs",
            &format!("{DAWN}\nand at dusk"),
            120.,
            2.,
            CLIP,
            "right",
        );
        for (key, a) in [
            ("last", "natural"),
            ("last-center", "center"),
            ("last-right", "right"),
        ] {
            self.line(&format!("clipped-{key}"), HARBOUR, 168., 2., CLIP, a)
        }
        self.line(
            "clipped-last-rtl",
            &format!("{HEBREW} {HEBREW}"),
            100.,
            2.,
            CLIP,
            "natural",
        );
        self.line("wrapped-last", HARBOUR, 168., 2., WRAP, "natural");
        self.line("wrapped-last-right", HARBOUR, 168., 2., WRAP, "right");
        self.line("wrapped-one-line", DAWN, 120., 1., WRAP, "natural");
        self.line("wrapped-one-right", DAWN, 120., 1., WRAP, "right");
        let paragraph = |s, w, kind, a, extra: &[Js]| {
            let mut facts = vec![
                para("lineBreakMode", text(kind)),
                para("alignment", text(a)),
            ];
            facts.extend(extra);
            self.plain(ATTR, s, [w, 40.], &facts)
        };
        self.add(
            "clipped-paragraph-right",
            paragraph(HARBOUR, 168., CLIP, "right", &[]),
        );
        self.add(
            "clipped-paragraph-rtl",
            paragraph(
                HEBREW,
                90.,
                CLIP,
                "natural",
                &[para("baseWritingDirection", text("rightToLeft"))],
            ),
        );
        for (suffix, a) in [("", "natural"), ("-right", "right")] {
            self.add(
                &format!("clipped-container{suffix}"),
                self.plain(
                    FIRST,
                    HARBOUR,
                    [168., 44.],
                    &[
                        fact("UIKit.NSTextContainer.lineBreakMode", text(CLIP)),
                        fact("UIKit.NSTextContainer.maximumNumberOfLines", numeric(2.)),
                        para("alignment", text(a)),
                    ],
                ),
            )
        }
        self.add(
            "cut-paragraph",
            paragraph(
                HARBOUR,
                168.,
                CUT,
                "right",
                &[para("allowsDefaultTighteningForTruncation", boolean(false))],
            ),
        );
        self.line("cut-space", HARBOUR, 168., 1., CUT, "right");
    }
    fn fitting(&self) {
        let scaled = |s, pt, size, factor| {
            swift(
                self.blue,
                s,
                size,
                object([("size", dp(numeric(pt))), ("design", wrap(text("default")))]),
                &[
                    modifier("lineLimit(_:)", numeric(1.)),
                    modifier("minimumScaleFactor(_:)", numeric(factor)),
                ],
            )
        };
        self.add("scaled-space", scaled(HARBOUR, 20., [184., 28.], 1.));
        self.line("cut-center", DAWN, 120., 1., CUT, "center");
        self.line("cut-right", DAWN, 120., 1., CUT, "right");
        for (key, size, factor) in [
            ("fitted", [160., 28.], 0.4),
            ("fitted-system", [230., 41.], 0.4),
            ("fitted-cut", [160., 41.], 0.7),
            ("fitted-center", [160., 41.], 0.7),
        ] {
            let first = if key == "fitted" {
                font(24., "Helvetica Neue")
            } else {
                label(
                    "font",
                    object([
                        ("pointSize", dp(numeric(34.))),
                        ("design", wrap(text("default"))),
                    ]),
                )
            };
            let mut facts = vec![
                limit(1.),
                mode(CUT),
                label("adjustsFontSizeToFitWidth", boolean(true)),
                label("minimumScaleFactor", numeric(factor)),
                tighten(false),
            ];
            if key == "fitted-center" {
                facts.push(align("center"))
            }
            self.add(key, self.sample(LABEL, DAWN, size, &facts, first))
        }
        self.add("scaled-system", scaled(DAWN, 34., [230., 41.], 0.4));
        self.add("scaled-cut", scaled(DAWN, 34., [160., 41.], 0.7));
    }
}
pub(super) fn cases(colors: Js) -> Js {
    let blue = colors.field("BLUE");
    let result = Texts {
        out: fresh(),
        blue,
        color: label("textColor", blue),
        leading: [
            "NSStringDrawingOptions",
            "NSLayoutManager",
            "NSLayoutManager",
        ]
        .map(|name| fact(&format!("UIKit.{name}.usesFontLeading"), boolean(true))),
    };
    result.styles();
    result.attributes();
    result.clipping();
    result.fitting();
    result.out
}
