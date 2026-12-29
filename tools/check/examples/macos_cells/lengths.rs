//! Lengths use the fixture's recorded font and viewport scales. Vertical spacing
//! percentages use the inline size, unlike heights and vertical offsets.
use super::{Case, Result, VIEWPORTS, model::*};
use serde_json::Number;

const UNITS: [&str; 18] = [
    "px", "rem", "em", "percent", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh",
    "vmin", "vmax", "sp", "clamp",
];

#[derive(Clone, Copy)]
enum Family {
    Dimension,
    Constraint,
    Padding,
    Margin,
    Gap,
    Offset,
    Border,
    Radius,
}
use Family::{Border, Constraint, Dimension, Gap, Margin, Offset, Padding, Radius};

const GROUPS: &[(Family, &[&str])] = &[
    (Dimension, &["width", "height"]),
    (
        Constraint,
        &["minWidth", "maxWidth", "minHeight", "maxHeight"],
    ),
    (
        Padding,
        &["paddingTop", "paddingBottom", "paddingStart", "paddingEnd"],
    ),
    (
        Margin,
        &["marginTop", "marginBottom", "marginStart", "marginEnd"],
    ),
    (Gap, &["gap", "rowGap", "columnGap"]),
    (Offset, &["top", "right", "bottom", "left"]),
    (
        Border,
        &[
            "borderWidth",
            "borderTopWidth",
            "borderRightWidth",
            "borderBottomWidth",
            "borderLeftWidth",
        ],
    ),
    (
        Radius,
        &[
            "borderRadius",
            "borderTopLeftRadius",
            "borderTopRightRadius",
            "borderBottomRightRadius",
            "borderBottomLeftRadius",
        ],
    ),
];

struct Spec {
    family: Family,
    property: &'static str,
    horizontal: bool,
    after: bool,
    side: String,
}

impl Spec {
    fn new(family: Family, property: &'static str) -> Self {
        let horizontal = match family {
            Dimension | Constraint => property == "width" || property.ends_with("Width"),
            Margin | Padding => property.ends_with("Start") || property.ends_with("End"),
            Gap => property != "rowGap",
            Offset => matches!(property, "left" | "right"),
            Border => !matches!(property, "borderTopWidth" | "borderBottomWidth"),
            Radius => true,
        };
        let after = property.ends_with("End")
            || property.ends_with("Bottom")
            || matches!(property, "right" | "bottom");
        let side = property
            .trim_start_matches("border")
            .trim_end_matches("Width")
            .trim_end_matches("Radius");
        let side = if side.is_empty() {
            "all".into()
        } else {
            side.to_ascii_lowercase()
        };
        Self {
            family,
            property,
            horizontal,
            after,
            side,
        }
    }

    fn clamp(&self) -> [u32; 3] {
        match self.family {
            Dimension | Constraint => [20, 64, 100],
            Padding | Margin | Gap => [16, 48, 80],
            Offset => [10, 24, 40],
            Border | Radius => [6, 16, 28],
        }
    }

    fn amount(&self, unit: &str) -> f64 {
        let preferred = f64::from(self.clamp()[1]);
        let (vw, vh) = match self.family {
            Dimension | Constraint | Padding | Margin | Gap => (40., 25.),
            Offset => (10., 25.),
            Border | Radius => (2.5, 2.5),
        };
        match unit {
            "px" | "dp" | "sp" | "clamp" => preferred,
            "pt" => preferred * 0.75,
            "em" | "rem" => preferred / 16.,
            "percent" if self.horizontal || matches!(self.family, Padding | Margin | Gap) => vw,
            "percent" | "vh" | "svh" | "lvh" | "dvh" | "vmax" => vh,
            "vw" | "svw" | "lvw" | "dvw" | "vmin" => vw,
            _ => unreachable!("fixed unit list"),
        }
    }

    fn measure(&self, unit: &str, (w, h): (u32, u32)) -> f64 {
        let n = self.amount(unit);
        let base = match unit {
            "percent" if self.horizontal || matches!(self.family, Padding | Margin | Gap) => w,
            "percent" | "vh" | "svh" | "lvh" | "dvh" => h,
            "vw" | "svw" | "lvw" | "dvw" => w,
            "vmin" => w.min(h),
            "vmax" => w.max(h),
            "em" | "rem" => return n * 16.,
            "px" | "dp" | "pt" | "sp" | "clamp" => return n,
            _ => unreachable!("fixed unit list"),
        };
        n * f64::from(base) / 100.
    }

    fn mapping(&self, unit: &str) -> String {
        let p = self.property;
        let resolved = if unit == "clamp" {
            "evaluates clamp(min, preferred, max)".to_owned()
        } else {
            format!("resolves the {unit} length")
        };
        // Mapping text is part of the existing manifest.
        match self.family {
            Dimension => {
                let scale = if unit == "clamp" {
                    ""
                } else {
                    " against the recorded viewport/font scale"
                };
                format!("adapter {resolved}{scale} and maps {p} to the macOS native renderer {p}")
            }
            Constraint => format!(
                "adapter {resolved} and maps it to the the macOS native renderer {p} layout constraint"
            ),
            Padding => format!(
                "adapter resolves the padding length and maps {p} to the corresponding the macOS native renderer inset"
            ),
            Margin => format!(
                "adapter resolves the margin length and maps {p} to the corresponding the macOS native renderer margin"
            ),
            Gap => format!(
                "adapter resolves the gap length and maps {p} to the macOS native renderer flex child spacing"
            ),
            Offset => format!(
                "adapter resolves the offset length and applies {p} as a relative-position paint-layout offset"
            ),
            Border => format!(
                "adapter resolves the border width and paints the {} border edge inward at that width",
                self.side
            ),
            Radius => format!(
                "adapter resolves the radius and clips the {} corner to the corresponding rounded rectangle geometry",
                self.side
            ),
        }
    }

    fn tree(&self, value: Value) -> Element {
        let prop = decl(self.property, value);
        let (axis, cross) = if self.horizontal {
            ("width", "height")
        } else {
            ("height", "width")
        };
        let mut extra = vec![];
        let mut children = vec![];
        let mut style = vec![];
        match self.family {
            Dimension | Constraint => {
                if matches!(self.family, Dimension) {
                    style.extend([prop, px(cross, 40)]);
                } else {
                    let base = if self.property.starts_with("min") {
                        10
                    } else {
                        1000
                    };
                    style.extend([px(axis, base), px(cross, 40), prop]);
                }
                style.push(color("background", INK));
            }
            Padding => {
                extra.push(keyword("alignItems", "start"));
                style.extend([prop, color("background", BLUE)]);
                children.push(element("child", rect(20, 20, INK), vec![]));
            }
            Margin | Gap => {
                let gap = matches!(self.family, Gap);
                extra.extend(padding());
                if self.horizontal && (gap || self.after) {
                    extra.push(keyword("direction", "row"));
                }
                if gap {
                    extra.push(prop);
                } else {
                    style.push(prop);
                }
                style.extend(rect(40, 30, INK));
                let mut nodes = vec![element(if gap { "first" } else { "target" }, style, vec![])];
                if gap || self.after {
                    nodes.push(element(
                        if gap { "second" } else { "sibling" },
                        rect(20, 20, BLUE),
                        vec![],
                    ));
                }
                return root(true, extra, nodes);
            }
            Offset => {
                style.extend([keyword("position", "relative"), prop]);
                style.extend(rect(40, 30, INK));
                style.push(px(
                    if self.horizontal {
                        "marginStart"
                    } else {
                        "marginTop"
                    },
                    if self.after { 300 } else { 20 },
                ));
                return root(false, extra, vec![element("target", style, children)]);
            }
            Border => {
                style.extend(rect(120, 100, "#dddddd"));
                style.extend([
                    keyword("borderStyle", "solid"),
                    color("borderColor", "#111111"),
                    prop,
                ]);
            }
            Radius => {
                style.extend(rect(120, 100, INK));
                style.push(prop);
            }
        }
        style.extend(margins());
        root(true, extra, vec![element("target", style, children)])
    }

    fn samples(&self, n: f64) -> Vec<Sample> {
        let along = |at: f64, across: i32, rgb| {
            if self.horizontal {
                sample(at, across, rgb)
            } else {
                sample(across, at, rgb)
            }
        };
        match self.family {
            Dimension | Constraint => vec![
                sample(22, 22, INK),
                along(18. + n, 30, INK),
                along(22. + n, 30, WHITE),
            ],
            Padding if self.after => vec![
                sample(22, 22, INK),
                along(38. + n, 22, BLUE),
                along(42. + n, 22, WHITE),
            ],
            Padding => vec![sample(22, 22, BLUE), along(22. + n, 22, INK)],
            Gap | Margin | Offset => {
                let (edge, rgb) = if matches!(self.family, Offset) {
                    (if self.after { 300. - n } else { 20. + n }, INK)
                } else if self.after || matches!(self.family, Gap) {
                    (if self.horizontal { 60. + n } else { 50. + n }, BLUE)
                } else {
                    (20. + n, INK)
                };
                vec![along(edge + 2., 22, rgb), along(edge - 2., 22, WHITE)]
            }
            Border => {
                let (edge, step) = match self.side.as_str() {
                    "right" => (140. - n, 2.),
                    "bottom" => (120. - n, 2.),
                    _ => (20. + n, -2.),
                };
                let middle = if self.horizontal { 70 } else { 80 };
                vec![
                    along(edge + step, middle, "#111111"),
                    along(edge - step, middle, "#dddddd"),
                ]
            }
            Radius => {
                let boundary = if n <= 2. {
                    0.
                } else {
                    n - (n * n - (n - 2.) * (n - 2.)).sqrt()
                };
                let (edge, step) = if self.side.ends_with("right") {
                    (140. - boundary, -2.)
                } else {
                    (20. + boundary, 2.)
                };
                let y = if self.side.starts_with("bottom") {
                    118
                } else {
                    22
                };
                vec![sample(edge - step, y, WHITE), sample(edge + step, y, INK)]
            }
        }
    }

    fn case(&self, unit: &'static str) -> Result<Case> {
        let (kind, value) = if unit == "clamp" {
            let [min, preferred, max] = self.clamp().map(Length::px);
            (
                "clamp".to_owned(),
                Value::Clamp {
                    min,
                    preferred,
                    max,
                },
            )
        } else {
            let n: Number = self.amount(unit).to_string().parse()?;
            (format!("length:{unit}"), length(unit, n))
        };
        let measures = VIEWPORTS.map(|viewport| self.measure(unit, viewport));
        if matches!(self.family, Dimension | Constraint | Padding | Margin | Gap)
            && measures.iter().any(|n| n.fract() != 0. || *n < 4.)
        {
            return Err(format!(
                "invalid measurement for {}/{unit}: {measures:?}",
                self.property
            )
            .into());
        }
        Ok(Case {
            cell: format!("style.{}={kind}", self.property),
            mapping: self.mapping(unit),
            root: self.tree(value),
            samples: measures.map(|n| self.samples(n)),
        })
    }
}

pub(super) fn cases() -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    for &(family, properties) in GROUPS {
        for property in properties {
            let spec = Spec::new(family, property);
            for unit in UNITS {
                cases.push(spec.case(unit)?);
            }
        }
    }
    Ok(cases)
}
