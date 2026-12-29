//! Follow the links of the large router in the GPUI viewer with real keys, clicks and taps.
//! `DUI_LINK_PICTURES` names a folder for a picture of every step and the frames of a video.
use super::{
    Case, Duration, Path, PathBuf, Result, Value, array, env, fs, json,
    maps::serve,
    page::{Page, VIEWPORTS},
    path, router, string,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::fmt::Write;

const ALT: u8 = 1;
const SHIFT: u8 = 8;

struct Walk {
    page: Page,
    touch: bool,
    /// Where the pictures go, with the start of their names.
    out: Option<(PathBuf, String)>,
    step: u32,
}
impl Walk {
    fn see(&mut self) -> Result<Value> {
        let state = self.page.settled()?;
        self.page.healthy("links")?;
        if let Some((out, name)) = &self.out {
            let file = out.join(format!("{name}-{:02}.png", self.step));
            fs::write(file, self.page.screenshot()?)?;
            // Someone who watches the video needs time to read.
            self.page.wait(Duration::from_millis(900))?;
        }
        self.step += 1;
        Ok(state)
    }
    fn key(&mut self, key: &str, code: &str, number: u32, modifiers: u8) -> Result<Value> {
        for kind in ["keyDown", "keyUp"] {
            let mut event = json!({"type":kind,"key":key,"code":code,"modifiers":modifiers,"windowsVirtualKeyCode":number});
            if kind == "keyDown" && key.len() == 1 {
                event["text"] = json!(key);
            }
            self.page.send("Input.dispatchKeyEvent", event)?;
        }
        self.see()
    }
    fn next_link(&mut self) -> Result<Value> {
        self.key("l", "KeyL", 76, 0)
    }
    fn enter(&mut self) -> Result<Value> {
        self.key("Enter", "Enter", 13, 0)
    }
    fn back(&mut self) -> Result<Value> {
        self.key("Backspace", "Backspace", 8, 0)
    }
    fn forward(&mut self) -> Result<Value> {
        self.key("Backspace", "Backspace", 8, SHIFT)
    }
    /// Move the pointer to a place and see what the viewer says about it.
    fn point(&mut self, [x, y]: [f64; 2]) -> Result<Value> {
        self.page.send(
            "Input.dispatchMouseEvent",
            json!({"type":"mouseMoved","x":x,"y":y}),
        )?;
        self.see()
    }
    /// Click, or tap on a phone.
    fn press(&mut self, [x, y]: [f64; 2], modifiers: u8) -> Result<Value> {
        if self.touch {
            for (kind, points) in [
                ("touchStart", json!([{"x":x,"y":y}])),
                ("touchEnd", json!([])),
            ] {
                let event = json!({"type":kind,"touchPoints":points});
                self.page.send("Input.dispatchTouchEvent", event)?;
            }
        } else {
            for kind in ["mousePressed", "mouseReleased"] {
                self.page.send(
                    "Input.dispatchMouseEvent",
                    json!({"type":kind,"x":x,"y":y,"button":"left","clickCount":1,"modifiers":modifiers}),
                )?;
            }
        }
        self.see()
    }
}

/// The middle of the chosen link in the window.
fn middle(state: &Value) -> [f64; 2] {
    let bounds: Vec<_> = array(&state["links"]["bounds"])
        .iter()
        .map(|side| side.as_f64().expect("a number"))
        .collect();
    let [x, y, width, height] = bounds[..] else {
        panic!("no bounds: {state}");
    };
    [x + width / 2., y + height / 2.]
}
fn route(state: &Value) -> &str {
    string(&state["selection"]["route"])
}
fn steps(state: &Value) -> [&Value; 2] {
    [&state["links"]["back"], &state["links"]["forward"]]
}

fn follow(walk: &mut Walk) -> Result<Value> {
    // The page takes keys after the first press. The corner of the map has no card.
    walk.press([4., 240.], 0)?;
    let start = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
    let source = route(&start).to_owned();
    // The first links can lead to the screen that they are on.
    let mut chosen = walk.next_link()?;
    let count = chosen["links"]["count"].as_u64().ok_or("no links")?;
    for _ in 0..count {
        if chosen["links"]["leads"] == true {
            break;
        }
        chosen = walk.next_link()?;
    }
    let label = string(&chosen["links"]["label"]).to_owned();
    let target = label
        .strip_suffix(" · Discovered")
        .ok_or_else(|| format!("{source}: no link leads to another screen: {label}"))?;

    let there = walk.enter()?;
    assert_eq!(route(&there), target);
    assert_eq!(steps(&there), [1, 0]);
    let back = walk.back()?;
    assert_eq!(route(&back), source);
    assert_eq!(steps(&back), [0, 1]);
    for key in ["node", "zoom", "pan", "state"] {
        assert_eq!(back[key], chosen[key], "{key} after going back");
    }
    assert_eq!(route(&walk.forward()?), target);
    let chosen = walk.back()?;

    let at = middle(&chosen);
    if !walk.touch {
        let hovered = walk.point(at)?;
        assert_eq!(hovered["links"]["hovered"], chosen["links"]["chosen"]);
        assert_eq!(hovered["links"]["label"], label.as_str());
        let inspected = walk.press(at, ALT)?;
        assert_eq!(route(&inspected), source, "Alt+click only inspects");
    }
    let there = walk.press(at, 0)?;
    assert_eq!(route(&there), target, "a click or tap follows the link");
    assert_eq!(steps(&there), [1, 0]);
    let back = walk.back()?;
    assert_eq!(route(&back), source);
    Ok(json!({"from":source,"to":target,"links":count}))
}

/// The page with the link and the address in its source.
const ORDERS: &str = "/workspace/orders";
const ORDER: &str = "/workspace/orders/:orderId";

/// The inspector shows the address on the link. No card has it, so it is no conflict.
const ORDER_NOTE: &str = "Address: /workspace/orders/ord-1001";

/// Follow the link to `/workspace/orders/ord-1001`, whose screen has another address.
fn follow_parameter(walk: &mut Walk) -> Result<Value> {
    let mut shown = walk.press([4., 240.], 0)?;
    let cards = shown["cards"].as_u64().ok_or("no cards")?;
    for _ in 0..cards {
        shown = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
        if route(&shown) == ORDERS {
            break;
        }
    }
    assert_eq!(route(&shown), ORDERS, "no card for {ORDERS}");
    let label = format!("{ORDER} · Discovered");
    let mut chosen = walk.next_link()?;
    let count = chosen["links"]["count"].as_u64().ok_or("no links")?;
    for _ in 0..count {
        if chosen["links"]["label"] == label.as_str() {
            break;
        }
        chosen = walk.next_link()?;
    }
    assert_eq!(chosen["links"]["label"], label.as_str(), "{count} links");
    assert_eq!(chosen["links"]["leads"], true);
    assert_eq!(chosen["links"]["note"], ORDER_NOTE);
    if !walk.touch {
        let inspected = walk.press(middle(&chosen), ALT)?;
        assert_eq!(route(&inspected), ORDERS, "Alt+click only inspects");
        assert_eq!(inspected["links"]["note"], ORDER_NOTE);
    }
    let from = chosen["selected"].clone();
    let there = walk.press(middle(&chosen), 0)?;
    assert_eq!(route(&there), ORDER, "the click moves to the card");
    assert_ne!(there["selected"], from);
    let card: Vec<_> = array(&there["selectedBounds"])
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    let window = [&there["width"], &there["height"]].map(|side| side.as_f64().unwrap_or_default());
    let is_seen = |i: usize| card[i] < window[i] && card[i] + card[i + 2] > 0.;
    assert!(is_seen(0) && is_seen(1), "the card is in view: {card:?}");
    assert_eq!(steps(&there), [1, 0]);
    assert_eq!(route(&walk.back()?), ORDERS);
    Ok(json!({"from":ORDERS,"to":ORDER,"links":count}))
}

/// Write the frames with a list that says how long each one stays.
fn save(out: &Path, name: &str, film: &[(f64, String)]) -> Result {
    let mut list = String::from("ffconcat version 1.0\n");
    for (i, (at, picture)) in film.iter().enumerate() {
        let file = format!("{name}-frame-{i:04}.jpg");
        fs::write(out.join(&file), STANDARD.decode(picture)?)?;
        let next = film.get(i + 1).map_or(at + 1., |(next, _)| *next);
        writeln!(list, "file {file}\nduration {:.3}", next - at)?;
    }
    fs::write(out.join(format!("{name}.ffconcat")), list)?;
    Ok(())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    walk_map(c, follow)
}
pub(super) fn check_parameter(c: &Case) -> Result<Value> {
    walk_map(c, follow_parameter)
}

/// Take the same walk at both sizes on the map of the large router.
fn walk_map(c: &Case, follow: fn(&mut Walk) -> Result<Value>) -> Result<Value> {
    let map = router::build(c)?;
    let archive = string(&map.report["output"]);
    let (_server, url, _) = serve(c, &c.home("home-built"), archive)?;
    let out = env::var_os("DUI_LINK_PICTURES").map(PathBuf::from);
    if let Some(out) = &out {
        fs::create_dir_all(out)?;
    }
    let mut walks = Vec::new();
    for (width, height, name) in VIEWPORTS {
        let (mut page, _) = Page::show(&url, (width, height), None)?;
        let touch = width < 600;
        if touch {
            page.send(
                "Emulation.setTouchEmulationEnabled",
                json!({"enabled":true,"maxTouchPoints":1}),
            )?;
        }
        if out.is_some() {
            page.film(true)?;
        }
        let mut walk = Walk {
            page,
            touch,
            out: out.clone().map(|out| (out, name.to_owned())),
            step: 0,
        };
        // A failed walk is worth watching too.
        let walked = follow(&mut walk);
        if let Some(out) = &out {
            save(out, name, &walk.page.film(false)?)?;
        }
        walks.push(walked?);
    }
    Ok(json!({"ok":true,"archive":path(Path::new(archive)),"walks":walks}))
}
