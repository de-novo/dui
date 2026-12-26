//! A descriptor that cannot be resolved retains either the specific reason
//! or the caller's ordinary unresolved-arguments diagnostic.
use super::*;
use faces::{family, named, traits};
pub(super) type Face = Result<F, String>;
pub(super) struct Context<'a> {
    pub args: &'a F,
    pub env: &'a F,
    pub tags: &'a F,
    pub options: &'a F,
    pub platform: &'a str,
    pub data: &'a F,
}

// Weight names shared with the SDK formatting controls.
pub(crate) fn weight(name: &str) -> Option<f64> {
    let names = [
        "ultraLight",
        "thin",
        "light",
        "regular",
        "medium",
        "semibold",
        "bold",
        "heavy",
        "black",
    ];
    let index = names.iter().position(|&key| key == name)?;
    Some(f64::from(u32::try_from(index + 1).ok()?) * 100.)
}
fn alias(name: &str) -> &str {
    match name {
        "title" => "title1",
        "caption" => "caption1",
        _ => name,
    }
}
fn gap(op: &str, args: serde_json::Value) -> Option<F> {
    serde_json::from_value(inputs::font_gap(op, &args)?).ok()
}
pub(super) fn sized(mut base: F, n: f64) -> F {
    let ratio = n / value(&base, "size").number().unwrap_or(0.);
    let leading = gap("gapAt", json!([base.at("leading"), ratio]));
    base.put("size", dp(n));
    base.assign("leading", leading.as_ref());
    base
}
pub(super) fn optional_name(table: &F, n: f64) -> Option<&str> {
    table
        .pairs()
        .iter()
        .find(|(_, row)| {
            row.at("value")
                .number()
                .is_some_and(|x| (x - n).abs() < 0.005)
        })
        .map(|(key, _)| key.as_str())
}
fn round(n: f64) -> f64 {
    let lower = n.floor();
    if n - lower >= 0.5 { lower + 1. } else { lower }
}

impl Context<'_> {
    fn emphasized(&self, key: &str) -> Option<F> {
        let bold = self
            .data
            .at("swiftWeights")
            .at(key)
            .items()
            .get(1)?
            .number()?;
        Some(arg(text(optional_name(self.data.at("fontWeights"), bold)?)))
    }
    pub fn style(&self, key: &str, fields: &F) -> Face {
        let name = alias(key);
        let sizes = self
            .data
            .at("textStyles")
            .field(name)
            .ok_or_else(String::new)?;
        let category = if self.platform == "macOS" {
            "large"
        } else {
            self.env.string("contentSize").unwrap_or_default()
        };
        let row = sizes
            .field(category)
            .ok_or("The text style depends on the environment: contentSize")?;
        let design = optional(fields, "design");
        let weight = optional(fields, "weight");
        let label = optional_name(
            self.data.at("fontWeights"),
            row.at("weight").number().ok_or_else(String::new)?,
        )
        .ok_or_else(String::new)?;
        let mut out = F::object([
            ("size", dp(row.at("size").number().ok_or_else(String::new)?)),
            (
                "design",
                design.cloned().unwrap_or_else(|| arg(text("default"))),
            ),
            (
                "weight",
                weight.cloned().unwrap_or_else(|| arg(text(label))),
            ),
        ]);
        let swift = match name {
            "title1" => "title",
            "caption1" => "caption",
            _ => name,
        };
        if weight.is_none() {
            out.assign("boldWeight", self.emphasized(swift).as_ref());
        }
        out.put("textStyle", arg(text(name)));
        out.assign(
            "leading",
            gap("styleGap", json!([row, value(fields, "design")])).as_ref(),
        );
        Ok(out)
    }
    fn system(&self) -> Option<F> {
        let args = self.args;
        let size = args.field("size")?;
        if size.string("unit") != Some("dp") || size.at("value").number()? <= 0. {
            return None;
        }
        let design = optional(args, "design");
        let named = optional(args, "weight");
        let key = if let Some(w) = named {
            w.string("value")?
        } else {
            "regular"
        };
        weight(key)?;
        let mut out = F::object([
            ("size", size.clone()),
            (
                "design",
                design.cloned().unwrap_or_else(|| arg(text("default"))),
            ),
            (
                "weight",
                named.cloned().unwrap_or_else(|| arg(text("regular"))),
            ),
        ]);
        if key == "regular" {
            out.assign(
                "boldWeight",
                self.emphasized(if design.is_some() {
                    "systemDesign"
                } else {
                    "system"
                })
                .as_ref(),
            );
        }
        for k in ["width", "italic", "features"] {
            out.assign(k, optional(args, k));
        }
        Some(out)
    }
    fn change(&self, mut base: F, bold: bool) -> Face {
        if bold {
            let weight = base
                .field("boldWeight")
                .ok_or("The bold weight of this font is not known")?
                .clone();
            base.put("weight", weight);
            base.assign("boldWeight", None);
            return Ok(base);
        }
        let set = self.options.at("set");
        if set.has("leading") {
            let next = gap(
                "gapWith",
                json!([
                    base.at("leading"),
                    value(&base, "textStyle"),
                    value(self.args, "leading")
                ]),
            );
            base.assign("leading", next.as_ref());
            return Ok(base);
        }
        for (key, from) in set.pairs() {
            if key == "features" {
                let mut settings = F::object([]);
                merge(&mut settings, value(&base, "features"));
                let tags: &[&str] = match from.text() {
                    Some("monospacedDigit") => &["tnum"],
                    Some("smallCaps") => &["smcp", "c2sc"],
                    Some("lowercaseSmallCaps") => &["smcp"],
                    Some("uppercaseSmallCaps") => &["c2sc"],
                    _ => return Err(String::new()),
                };
                for tag in tags {
                    settings.put(tag, num(1.));
                }
                base.put(key, arg(settings));
            } else if let Some(source) = from.text() {
                base.put(
                    key,
                    optional(self.args, source).ok_or_else(String::new)?.clone(),
                );
            } else {
                base.put(key, arg(from.at("is").clone()));
            }
        }
        if set.has("weight") {
            base.assign("boldWeight", None);
        }
        Ok(base)
    }
    fn base(&self, key: &str) -> Option<&F> {
        (self.tags.string(key) == Some("font")).then(|| value(self.args, key))
    }
    fn build(&self, make: &str) -> Option<Face> {
        let args = self.args;
        let own = self.base("self");
        Some(match make {
            "textStyle" => self.style(value(args, "style").text()?, args),
            "systemFont" => Ok(self.system()?),
            "fontWith" | "boldFont" => self.change(own?.clone(), make == "boldFont"),
            "scaleFont" => {
                let base = own?;
                let factor = scalar(args.at("factor"))?;
                if factor <= 0. || base.at("size").string("unit") != Some("dp") {
                    return None;
                }
                Ok(sized(base.clone(), value(base, "size").number()? * factor))
            }
            "descriptorFont" => {
                let base = self.base("descriptor")?;
                let size = value(args, "size").number()?;
                if args.at("size").string("unit") != Some("dp") || size < 0. {
                    return None;
                }
                Ok(if size == 0. {
                    base.clone()
                } else {
                    sized(base.clone(), size)
                })
            }
            "namedFont" => named(
                self,
                value(args, "name").text()?,
                length(args.at("size")).unwrap_or(12.),
            )
            .and_then(|base| {
                if args.has("matrix") {
                    attributes::matrix(
                        base,
                        value(args, "matrix"),
                        self.tags.string("matrix") == Some("matrix"),
                    )
                } else {
                    Ok(base)
                }
            }),
            "fontTraits" => traits(self, own?.clone(), value(args, "symbolicTraits")),
            "fontAttributes" => {
                let base = if args.has("self") {
                    own.cloned().unwrap_or(F::Null)
                } else {
                    family("Helvetica", 12., "regular", false)
                };
                let fields = value(args, "attributes");
                if fields != &F::Null && !fields.is_object() {
                    return None;
                }
                attributes::apply(self, base, fields)
            }
            "fontAttribute" => attributes::apply(
                self,
                own?.clone(),
                &F::object([(
                    self.options.string("attribute")?,
                    args.field("value")?.clone(),
                )]),
            ),
            _ => return None,
        })
    }
    fn scale(&self, make: &str) -> Option<F> {
        let args = self.args;
        let style = if make == "scaledMetric" {
            let style = value(args, "style");
            if style == &F::Null {
                "body"
            } else {
                style.text()?
            }
        } else {
            if self.tags.string("self") != Some("fontMetrics") {
                return None;
            }
            value(value(args, "self"), "style").text()?
        };
        let sizes = self.data.at("textStyles").field(alias(style))?;
        let mac = self.platform == "macOS";
        let line = |row: &F| Some(row.at("lineHeight").number()? + row.at("leading").number()?);
        let font = make == "scaledFont";
        let factor = if mac {
            1.
        } else {
            let Some(size) = self
                .env
                .string("contentSize")
                .and_then(|category| sizes.field(category))
            else {
                return Some(problem("The size depends on the environment: contentSize"));
            };
            let n = line(size)?;
            (if font { n } else { round(n) }) / round(line(sizes.at("large"))?)
        };
        if font {
            let base = self.base("font")?;
            let max = length(args.at("maximumPointSize"))
                .filter(|n| *n != 0.)
                .unwrap_or(f64::INFINITY);
            let n = round(value(base, "size").number()? * factor).min(max);
            return Some(arg(sized(base.clone(), n)));
        }
        let mut n = length(args.at("value"))? * factor;
        if !mac && n.fract() != 0. {
            let Some(scale) = self.env.at("displayScale").number().filter(|x| *x > 0.) else {
                return Some(problem(
                    "The length depends on the environment: displayScale",
                ));
            };
            n = round(n * scale) / scale;
        }
        Some(dp(n))
    }
}
pub(super) fn make(v: &F) -> Option<F> {
    let platform = v.string("platform")?;
    let args = v.at("args");
    let ctx = Context {
        args,
        env: v.at("environment"),
        tags: v.at("tags"),
        options: v.at("options"),
        platform,
        data: measured()?.at(platform),
    };
    let make = v.string("make")?;
    if matches!(make, "scaledFont" | "scaledValue" | "scaledMetric") {
        return ctx.scale(make);
    }
    if matches!(make, "boldFont" | "fontWith")
        && let Some(base) = ctx.base("self")
        && (value(args, "isActive") == &F::Bool(false)
            || ctx.options.at("set").has("leading") && !base.has("textStyle"))
    {
        return Some(F::object([("original", F::Bool(true))]));
    }
    match ctx.build(make)? {
        Ok(F::Null) => Some(F::object([("absent", F::Bool(true))])),
        Ok(base) => Some(arg(base)),
        Err(reason) if !reason.is_empty() => Some(problem(reason)),
        Err(_) => None,
    }
}
