mod image;

use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, io};
use taffy::prelude::*;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Copy)]
struct Modes {
    inline: bool,
    grid: bool,
    order: bool,
}

fn px(value: &str) -> f32 {
    value.trim_end_matches("px").parse().unwrap_or(0.)
}

fn dimension(value: &str) -> LengthPercentageAuto {
    if let Some(percent_value) = value.strip_suffix('%') {
        percent(px(percent_value) / 100.)
    } else if value.ends_with("px") || value == "0" {
        length(px(value))
    } else {
        auto()
    }
}

fn size_value(value: &str) -> Dimension {
    match value {
        "fit-content" => Dimension::fit_content(),
        "max-content" => Dimension::max_content(),
        "min-content" => Dimension::min_content(),
        _ => dimension(value).into(),
    }
}

// Only the track grammar present in site/style.css is mapped. Implicit tracks
// use Taffy's defaults, including the homepage hero's single implicit column.
fn apply_columns(style: &mut Style, template: &str) {
    let template = template.trim();
    let (count, track) = match template
        .strip_prefix("repeat(")
        .and_then(|s| s.strip_suffix(')'))
    {
        Some(inner) => {
            let Some((count, track)) = inner.split_once(',') else {
                return;
            };
            let count = match count.trim() {
                "auto-fit" => RepetitionCount::AutoFit,
                "auto-fill" => RepetitionCount::AutoFill,
                n => match n.parse::<u16>() {
                    Ok(n) if n > 0 => RepetitionCount::Count(n),
                    _ => return,
                },
            };
            (Some(count), track.trim())
        }
        None => (None, template),
    };
    let Some((min, max)) = track
        .strip_prefix("minmax(")
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.split_once(','))
    else {
        return;
    };
    let min = min.trim();
    let Some(min) = min
        .strip_suffix("px")
        .or_else(|| (min == "0").then_some("0"))
        .and_then(|s| s.parse::<f32>().ok())
    else {
        return;
    };
    let Some(max) = max
        .trim()
        .strip_suffix("fr")
        .and_then(|s| s.parse::<f32>().ok())
    else {
        return;
    };
    style.grid_template_columns = match count {
        Some(count) => vec![repeat(count, vec![minmax(length(min), fr(max))])],
        None => vec![minmax(length(min), fr(max))],
    };
}

fn is_inline(n: &Value) -> bool {
    n["tag"] == "#text"
        || matches!(
            n["css"]["display"].as_str(),
            Some("inline" | "inline-flex" | "inline-block" | "inline-grid")
        )
}

fn rect<T>(css: &Value, prefix: &str, suffix: &str, f: impl Fn(&str) -> T) -> Rect<T> {
    let side = |s: &str| f(css[format!("{prefix}-{s}{suffix}")].as_str().unwrap_or("0"));
    Rect {
        left: side("left"),
        right: side("right"),
        top: side("top"),
        bottom: side("bottom"),
    }
}

fn margin(s: &str) -> LengthPercentageAuto {
    if s.is_empty() {
        length(0.)
    } else {
        dimension(s)
    }
}

fn spacing(s: &str) -> LengthPercentage {
    if let Some(value) = s.strip_suffix('%') {
        percent(px(value) / 100.)
    } else {
        length(px(s))
    }
}

#[derive(Default)]
struct Text {
    full: f32,
    height: f32,
    words: Vec<f32>,
}

impl Text {
    fn measure(&self, width: AvailableSpace) -> Size<f32> {
        let longest = self.words.iter().copied().fold(0., f32::max);
        let limit = match width {
            AvailableSpace::MinContent if !self.words.is_empty() => longest,
            AvailableSpace::Definite(limit) => limit,
            _ => self.full,
        };
        let mut line = 0.;
        let mut widest = 0f32;
        let mut lines = 1;
        for &word in &self.words {
            if line > 0. && line + word > limit + 0.01 {
                widest = widest.max(line);
                lines += 1;
                line = 0.;
            }
            line += word;
        }
        let width = if self.words.is_empty() || lines == 1 {
            self.full
        } else {
            widest.max(line)
        };
        Size {
            width,
            height: if self.full > 0. {
                lines as f32 * self.height
            } else {
                0.
            },
        }
    }
}

fn flush_run(
    tree: &mut TaffyTree<Text>,
    run: &mut Vec<NodeId>,
    out: &mut Vec<NodeId>,
) -> Result<()> {
    if !run.is_empty() {
        let style = Style {
            display: Display::Flex,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::BASELINE,
            ..Style::default()
        };
        out.push(tree.new_with_children(style, run)?);
        run.clear();
    }
    Ok(())
}

fn build(
    n: &Value,
    tree: &mut TaffyTree<Text>,
    ids: &mut Vec<(String, NodeId)>,
    modes: Modes,
) -> Result<NodeId> {
    let css = |k: &str| n["css"][k].as_str().unwrap_or("");
    let display = match css("display") {
        "none" => Display::None,
        "grid" | "inline-grid" if modes.grid => Display::Grid,
        "flex" => Display::Flex,
        "inline-flex" if modes.inline => Display::Flex,
        _ => Display::Block,
    };
    let mut style = Style {
        display,
        flex_direction: if css("flex-direction") == "column" {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        },
        flex_wrap: if css("flex-wrap") == "wrap" {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        flex_grow: css("flex-grow").parse().unwrap_or(0.),
        flex_shrink: css("flex-shrink").parse().unwrap_or(1.),
        flex_basis: size_value(css("flex-basis")),
        align_items: match css("align-items") {
            "center" => AlignItems::CENTER,
            "start" | "flex-start" => AlignItems::START,
            "end" | "flex-end" => AlignItems::END,
            "baseline" => AlignItems::BASELINE,
            _ => AlignItems::NORMAL,
        },
        justify_content: match css("justify-content") {
            "center" => JustifyContent::CENTER,
            "space-between" => JustifyContent::SPACE_BETWEEN,
            "end" | "flex-end" => JustifyContent::END,
            _ => JustifyContent::NORMAL,
        },
        size: Size {
            width: size_value(css("width")),
            height: size_value(css("height")),
        },
        min_size: Size {
            width: dimension(css("min-width")),
            height: dimension(css("min-height")),
        },
        max_size: Size {
            width: dimension(css("max-width")),
            height: dimension(css("max-height")),
        },
        gap: Size {
            width: spacing(css("column-gap")),
            height: spacing(css("row-gap")),
        },
        margin: rect(&n["css"], "margin", "", margin),
        padding: rect(&n["css"], "padding", "", spacing),
        border: rect(&n["css"], "border", "-width", spacing),
        ..Default::default()
    };
    image::apply(&mut style, n);
    if display == Display::Grid {
        apply_columns(&mut style, css("grid-template-columns"));
    }
    let mut children = Vec::new();
    let mut run = Vec::new();
    let mut source_children: Vec<_> = n["children"].as_array().ok_or("children")?.iter().collect();
    if modes.order && matches!(display, Display::Flex | Display::Grid) {
        // CSS uses order-modified document order, preserving ties in source order.
        source_children.sort_by_key(|c| {
            c["css"]["order"]
                .as_str()
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0)
        });
    }
    for child in source_children {
        let id = build(child, tree, ids, modes)?;
        if modes.inline && display == Display::Block && is_inline(child) {
            run.push(id);
        } else {
            flush_run(tree, &mut run, &mut children)?;
            children.push(id);
        }
    }
    flush_run(tree, &mut run, &mut children)?;
    let id = if children.is_empty() {
        let full = n["lines"].get(0).and_then(Value::as_f64).unwrap_or(0.) as f32;
        let words = if modes.inline && css("white-space") != "nowrap" {
            n["words"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .map(|n| n as f32)
                .collect()
        } else {
            vec![]
        };
        tree.new_leaf_with_context(
            style,
            Text {
                full,
                height: px(css("line-height")),
                words,
            },
        )?
    } else {
        tree.new_with_children(style, &children)?
    };
    ids.push((n["id"].as_str().ok_or("id")?.to_owned(), id));
    Ok(id)
}

fn main() -> Result<()> {
    let input: Value = serde_json::from_reader(io::stdin())?;
    let modes = Modes {
        inline: !std::env::args().any(|s| s == "--no-inline"),
        grid: !std::env::args().any(|s| s == "--no-grid"),
        order: !std::env::args().any(|s| s == "--no-order"),
    };
    let mut tree = TaffyTree::new();
    tree.disable_rounding();
    let mut ids = Vec::new();
    let root = build(&input["tree"], &mut tree, &mut ids, modes)?;
    let space = Size {
        width: AvailableSpace::Definite(input["width"].as_f64().ok_or("width")? as f32),
        height: AvailableSpace::Definite(input["height"].as_f64().ok_or("height")? as f32),
    };
    tree.compute_layout_with_measure(root, space, |inputs, _, ctx, style| {
        taffy::compute_leaf_layout(
            inputs,
            style,
            |_, _| 0.,
            |known, available| {
                let space = known
                    .width
                    .map(AvailableSpace::Definite)
                    .unwrap_or(available.width);
                let measured = ctx
                    .as_ref()
                    .map(|text| text.measure(space))
                    .unwrap_or(Size::ZERO);
                Size {
                    width: known.width.unwrap_or(measured.width),
                    height: known.height.unwrap_or(measured.height),
                }
            },
        )
    })?;
    let mut boxes = BTreeMap::new();
    for (key, id) in ids {
        let layout = tree.layout(id)?;
        let (mut x, mut y) = (layout.location.x, layout.location.y);
        let mut parent = tree.parent(id);
        while let Some(p) = parent {
            let pos = tree.layout(p)?.location;
            x += pos.x;
            y += pos.y;
            parent = tree.parent(p);
        }
        boxes.insert(key, json!([x, y, layout.size.width, layout.size.height]));
    }
    println!("{}", serde_json::to_string(&boxes)?);
    Ok(())
}
