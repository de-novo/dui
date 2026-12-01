//! Experimental GPUI-backed source-model viewer for dui 0.4 cell fixtures.
//!
//! This binary is intentionally a small, standalone harness. It opens one real
//! GPUI window using the Metal-backed macOS platform implementation and stays
//! alive so the host capture driver can screenshot that window. The renderer is
//! currently partial; unimplemented model features are rendered as explicit
//! placeholders rather than silently approximated.

use gpui::prelude::*;
use gpui::{
    AlignItems, Application, Bounds, Context, FontWeight, JustifyContent, Menu, MenuItem, Window,
    WindowBounds, WindowOptions, actions, div, px, rgb, size,
};
use serde_json::Value;
use std::{env, fs, path::PathBuf, process};

actions!(dui_render_gpui, [Quit]);

fn quit(_: &Quit, cx: &mut gpui::App) {
    cx.quit();
}

struct Args {
    input: PathBuf,
    width: f32,
    height: f32,
    font_scale: f32,
    color_scheme: String,
}

struct ModelView {
    model: Value,
    width: f32,
    height: f32,
    font_scale: f32,
    color_scheme: String,
    debug_unresolved: bool,
}

fn main() {
    let args = parse_args().unwrap_or_else(|message| {
        eprintln!("dui-render-gpui: {message}");
        process::exit(2);
    });
    let input = fs::read_to_string(&args.input).unwrap_or_else(|error| {
        eprintln!(
            "dui-render-gpui: failed to read {}: {error}",
            args.input.display()
        );
        process::exit(2);
    });
    let model: Value = serde_json::from_str(&input).unwrap_or_else(|error| {
        eprintln!(
            "dui-render-gpui: invalid JSON in {}: {error}",
            args.input.display()
        );
        process::exit(2);
    });

    let width = args.width;
    let height = args.height;
    let font_scale = args.font_scale;
    let color_scheme = args.color_scheme.clone();
    let debug_unresolved = env::var("DUI_DEBUG_UNRESOLVED").is_ok();
    Application::new().run(move |cx| {
        cx.on_action(quit);
        cx.set_menus(vec![Menu {
            name: "dui render gpui".into(),
            items: vec![MenuItem::action("Quit", Quit)],
        }]);
        cx.activate(true);
        let bounds = Bounds {
            origin: gpui::point(px(24.0), px(96.0)),
            size: size(px(width), px(height)),
        };
        let model = model.clone();
        let open_result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: false,
                show: true,
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| ModelView {
                    model,
                    width,
                    height,
                    font_scale,
                    color_scheme: color_scheme.clone(),
                    debug_unresolved,
                })
            },
        );
        if let Err(error) = open_result {
            eprintln!("dui-render-gpui: failed to open GPUI window: {error}");
            process::exit(3);
        }
        println!("{{\"ready\":true,\"renderer\":\"gpui\",\"width\":{width},\"height\":{height}}}");
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    });
}

fn parse_args() -> Result<Args, String> {
    let mut input = None;
    let mut width = 390.0;
    let mut height = 844.0;
    let mut font_scale = 1.0;
    let mut color_scheme = "light".to_string();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" => input = args.next().map(PathBuf::from),
            "--width" => width = parse_number(args.next(), "--width")?,
            "--height" => height = parse_number(args.next(), "--height")?,
            "--font-scale" => font_scale = parse_number(args.next(), "--font-scale")?,
            "--color-scheme" => color_scheme = args.next().unwrap_or_else(|| "light".to_string()),
            "--help" | "-h" => {
                return Err(
                    "usage: dui-render-gpui --input MODEL.json [--width 390] [--height 844] [--font-scale 1]"
                        .to_string(),
                );
            }
            unknown => return Err(format!("unknown argument {unknown}")),
        }
    }
    let input = input.ok_or_else(|| "missing required --input MODEL.json".to_string())?;
    Ok(Args {
        input,
        width,
        height,
        font_scale,
        color_scheme,
    })
}

fn parse_number(value: Option<String>, name: &str) -> Result<f32, String> {
    value
        .ok_or_else(|| format!("missing value for {name}"))?
        .parse::<f32>()
        .map_err(|error| format!("invalid number for {name}: {error}"))
}

impl Render for ModelView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let env = RenderEnv {
            width: self.width,
            height: self.height,
            font_scale: self.font_scale,
            color_scheme: self.color_scheme.clone(),
            debug_unresolved: self.debug_unresolved,
        };
        let root = self
            .model
            .get("components")
            .and_then(Value::as_array)
            .and_then(|components| components.first())
            .and_then(|component| component.get("root"))
            .or_else(|| self.model.get("tree"))
            .or_else(|| self.model.get("root"))
            .cloned()
            .unwrap_or(Value::Null);
        // CSS root-background propagation: the root element background paints the canvas.
        let mut canvas = 0xffffff;
        if let Some(style) = root.get("style").and_then(Value::as_array) {
            for declaration in style {
                let is_background = declaration.get("property").and_then(Value::as_str) == Some("background");
                if is_background && condition_applies(declaration.get("when"), &env) {
                    if let Some(resolved) = declaration
                        .get("value")
                        .and_then(|value| resolve_value(value, &env, env.width))
                    {
                        if resolved.kind == "color" {
                            canvas = resolved.color;
                        }
                    }
                }
            }
        }
        div()
            .size_full()
            .bg(rgb(canvas))
            .child(render_node(&root, &env))
    }
}

#[derive(Clone)]
struct RenderEnv {
    width: f32,
    height: f32,
    font_scale: f32,
    color_scheme: String,
    debug_unresolved: bool,
}

fn render_node(node: &Value, env: &RenderEnv) -> gpui::AnyElement {
    let kind = node
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("missing");
    match kind {
        "element" | "layer" | "fragment" => render_container(node, env),
        "text" => render_text(node, env),
        "placeholder" => placeholder(
            node.get("reason")
                .and_then(Value::as_str)
                .unwrap_or("placeholder")
                .to_string(),
        )
        .into_any_element(),
        _ => placeholder(format!("unsupported node kind: {kind}")).into_any_element(),
    }
}

fn render_container(node: &Value, env: &RenderEnv) -> gpui::AnyElement {
    let mut element = div().flex().flex_col();
    if let Some(style) = node.get("style").and_then(Value::as_array) {
        for declaration in style {
            element = apply_declaration(element, declaration, env);
        }
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            element = element.child(render_node(child, env));
        }
    }
    element.into_any_element()
}

fn render_text(node: &Value, _env: &RenderEnv) -> gpui::AnyElement {
    let text = node
        .get("parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|part| {
                    if part.get("kind").and_then(Value::as_str) == Some("literal") {
                        part.get("value")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    } else {
                        Some("[unresolved]".to_string())
                    }
                })
                .collect::<String>()
        })
        .unwrap_or_else(|| "[missing text]".to_string());
    div().child(text).into_any_element()
}

fn placeholder(label: String) -> gpui::Div {
    div()
        .p(px(6.0))
        .m(px(2.0))
        .bg(rgb(0xfff3cd))
        .text_color(rgb(0x664d03))
        .text_size(px(12.0))
        .border_1()
        .border_color(rgb(0x664d03))
        .child(label)
}

fn apply_declaration(mut element: gpui::Div, declaration: &Value, env: &RenderEnv) -> gpui::Div {
    if !condition_applies(declaration.get("when"), env) {
        return element;
    }
    let property = declaration
        .get("property")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(value) = declaration
        .get("value")
        .and_then(|value| resolve_value(value, env, percent_base(property, env)))
    else {
        // Real-screen path: unresolved declarations are skipped so resolved ones
        // paint; the banner overlay stays available behind the debug flag.
        if env.debug_unresolved {
            return element.child(placeholder(format!("unresolved style: {property}")));
        }
        return element;
    };
    match (property, value.kind.as_str()) {
        ("display", "keyword") => match value.text.as_deref() {
            Some("block") => element.block(),
            Some("flex") | Some("inline-flex") => element.flex().flex_row(),
            Some("grid") | Some("inline-grid") => element.grid(),
            Some("none") => element.hidden(),
            _ => element,
        },
        ("direction", "keyword") => match value.text.as_deref() {
            Some("row") => element.flex_row(),
            Some("column") => element.flex_col(),
            _ => element,
        },
        ("alignItems", "keyword") => match value.text.as_deref() {
            Some("start") => element.items_start(),
            Some("center") => element.items_center(),
            Some("end") => element.items_end(),
            Some("stretch") => {
                element.style().align_items = Some(AlignItems::Stretch);
                element
            }
            Some("baseline") => element.items_baseline(),
            _ => element,
        },
        ("justifyContent", "keyword") => match value.text.as_deref() {
            Some("start") => element.justify_start(),
            Some("center") => element.justify_center(),
            Some("end") => element.justify_end(),
            Some("spaceBetween") => element.justify_between(),
            Some("spaceAround") => element.justify_around(),
            Some("spaceEvenly") => {
                element.style().justify_content = Some(JustifyContent::SpaceEvenly);
                element
            }
            _ => element,
        },
        ("wrap", "keyword") => match value.text.as_deref() {
            Some("wrap") => element.flex_wrap(),
            Some("nowrap") => element.flex_nowrap(),
            _ => element,
        },
        ("grow", "number") => {
            element.style().flex_grow = value.number.map(|number| number as f32);
            element
        }
        ("shrink", "number") => {
            element.style().flex_shrink = value.number.map(|number| number as f32);
            element
        }
        ("width", "length" | "clamp") => element.w(px(value.pixels)),
        ("width", "keyword") if value.text.as_deref() == Some("fill") => element.w_full(),
        ("minWidth", "length" | "clamp") => element.min_w(px(value.pixels)),
        ("maxWidth", "length" | "clamp") => element.max_w(px(value.pixels)),
        ("height", "length" | "clamp") => element.h(px(value.pixels)),
        ("height", "keyword") if value.text.as_deref() == Some("fill") => element.h_full(),
        ("minHeight", "length" | "clamp") => element.min_h(px(value.pixels)),
        ("maxHeight", "length" | "clamp") => element.max_h(px(value.pixels)),
        ("gap", "length" | "clamp") => element.gap(px(value.pixels)),
        ("rowGap", "length" | "clamp") => element.gap_y(px(value.pixels)),
        ("columnGap", "length" | "clamp") => element.gap_x(px(value.pixels)),
        ("paddingTop", "length" | "clamp") => element.pt(px(value.pixels)),
        ("paddingBottom", "length" | "clamp") => element.pb(px(value.pixels)),
        ("paddingStart", "length" | "clamp") => element.pl(px(value.pixels)),
        ("paddingEnd", "length" | "clamp") => element.pr(px(value.pixels)),
        ("marginTop", "length" | "clamp") => element.mt(px(value.pixels)),
        ("marginBottom", "length" | "clamp") => element.mb(px(value.pixels)),
        ("marginStart", "length" | "clamp") => element.ml(px(value.pixels)),
        ("marginEnd", "length" | "clamp") => element.mr(px(value.pixels)),
        ("background", "color") => element.bg(rgb(value.color)),
        ("color", "color") => element.text_color(rgb(value.color)),
        ("borderColor", "color") => element.border_color(rgb(value.color)),
        ("borderWidth", "length" | "clamp") => element.border(px(value.pixels)),
        ("borderRadius", "length" | "clamp") => element.rounded(px(value.pixels)),
        ("opacity", "number") => element.opacity(value.number.unwrap_or(1.0) as f32),
        ("fontSize", "length" | "clamp") => element.text_size(px(value.pixels)),
        ("fontWeight", "number") => {
            element.font_weight(FontWeight(value.number.unwrap_or(400.0) as f32))
        }
        ("lineHeight", "length" | "clamp") => element.line_height(px(value.pixels)),
        ("textAlign", "keyword") => match value.text.as_deref() {
            Some("center") => element.text_center(),
            Some("right") => element.text_right(),
            Some("left") | Some("start") => element.text_left(),
            _ => element,
        },
        _ => element,
    }
}

fn percent_base(property: &str, env: &RenderEnv) -> f32 {
    match property {
        "height" | "minHeight" | "maxHeight" => env.height,
        _ => env.width,
    }
}

struct ResolvedValue {
    kind: String,
    pixels: f32,
    number: Option<f64>,
    color: u32,
    text: Option<String>,
}

fn resolve_value(value: &Value, env: &RenderEnv, percent_base: f32) -> Option<ResolvedValue> {
    if value.get("kind").and_then(Value::as_str) == Some("token") {
        return value
            .get("resolved")
            .and_then(|resolved| resolve_value(resolved, env, percent_base));
    }
    let kind = value.get("kind").and_then(Value::as_str)?.to_string();
    match kind.as_str() {
        "length" | "clamp" => {
            let pixels = length_pixels(value, env, percent_base)?;
            Some(ResolvedValue {
                kind,
                pixels,
                number: None,
                color: 0,
                text: None,
            })
        }
        "number" => Some(ResolvedValue {
            kind,
            pixels: 0.0,
            number: value.get("value").and_then(Value::as_f64),
            color: 0,
            text: None,
        }),
        "color" => Some(ResolvedValue {
            kind,
            pixels: 0.0,
            number: None,
            color: parse_color(value.get("value").and_then(Value::as_str)?)?,
            text: None,
        }),
        "keyword" => Some(ResolvedValue {
            kind,
            pixels: 0.0,
            number: None,
            color: 0,
            text: value
                .get("value")
                .and_then(Value::as_str)
                .map(str::to_string),
        }),
        _ => None,
    }
}

fn length_pixels(value: &Value, env: &RenderEnv, percent_base: f32) -> Option<f32> {
    if value.get("kind").and_then(Value::as_str) == Some("clamp") {
        let min = length_pixels(value.get("min")?, env, percent_base)?;
        let preferred = length_pixels(value.get("preferred")?, env, percent_base)?;
        let max = length_pixels(value.get("max")?, env, percent_base)?;
        return Some(preferred.clamp(min, max));
    }
    let number = value.get("value").and_then(Value::as_f64)? as f32;
    let unit = value.get("unit").and_then(Value::as_str)?;
    let scale = match unit {
        "px" | "dp" => 1.0,
        "rem" | "em" => 16.0,
        "pt" => 4.0 / 3.0,
        "percent" => percent_base / 100.0,
        "vw" | "svw" | "lvw" | "dvw" => env.width / 100.0,
        "vh" | "svh" | "lvh" | "dvh" => env.height / 100.0,
        "vmin" => env.width.min(env.height) / 100.0,
        "vmax" => env.width.max(env.height) / 100.0,
        "sp" => env.font_scale,
        _ => return None,
    };
    Some(number * scale)
}

fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    u32::from_str_radix(&hex[..6], 16).ok()
}

fn condition_applies(condition: Option<&Value>, env: &RenderEnv) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if let Some(min_width) = condition.get("minWidth") {
        if length_pixels(min_width, env, env.width).is_some_and(|min| env.width < min) {
            return false;
        }
    }
    if let Some(max_width) = condition.get("maxWidth") {
        if length_pixels(max_width, env, env.width).is_some_and(|max| env.width > max) {
            return false;
        }
    }
    if let Some(scheme) = condition.get("colorScheme").and_then(Value::as_str) {
        if scheme != env.color_scheme {
            return false;
        }
    }
    // Interaction and expression conditions need live input/event state and are
    // intentionally not approximated in this read-only harness.
    !condition.get("interaction").is_some() && !condition.get("expr").is_some()
}
