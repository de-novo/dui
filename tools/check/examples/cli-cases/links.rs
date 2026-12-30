//! Follow the links of saved maps in the GPUI viewer with real keys, clicks and taps.
//! `DUI_LINK_PICTURES` names a folder for a picture of every step and the frames of a video.
use super::{
    Case, Duration, Instant, Path, PathBuf, Result, Value, array, env, fs, json,
    maps::serve,
    page::{Page, VIEWPORTS, has_ink},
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

/// A link whose address belongs to a route with a parameter.
struct ParameterLink {
    /// The page with the link.
    from: &'static str,
    /// The screen that it leads to.
    to: &'static str,
    /// What the inspector says of the address. No card has it, so it is no conflict.
    note: &'static str,
    /// The heading of the screen, without blanks, because it can take two lines.
    heading: &'static str,
    picture: &'static str,
}
const PARAMETER_LINKS: [ParameterLink; 2] = [
    ParameterLink {
        from: "/workspace/orders",
        to: "/workspace/orders/:orderId",
        note: "Address: /workspace/orders/ord-1001",
        heading: "Orderdetail",
        picture: "order",
    },
    ParameterLink {
        from: "/workspace/catalog",
        to: "/workspace/catalog/:itemId",
        note: "Address: /workspace/catalog/item-101",
        heading: "Catalogitemdetail",
        picture: "catalog",
    },
];

/// The left, top, width and height of the selected card in the window.
fn card(state: &Value) -> [f64; 4] {
    let bounds = array(&state["selectedBounds"]);
    let bounds: Vec<_> = bounds.iter().filter_map(Value::as_f64).collect();
    bounds.try_into().expect("a selected card")
}

/// Follow both links to a screen that has another address than the link.
fn follow_parameters(walk: &mut Walk) -> Result<Value> {
    walk.press([4., 240.], 0)?;
    let followed: Result<Vec<_>> = PARAMETER_LINKS
        .iter()
        .map(|link| follow_parameter(walk, link))
        .collect();
    Ok(json!(followed?))
}

fn follow_parameter(walk: &mut Walk, link: &ParameterLink) -> Result<Value> {
    let mut shown = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
    let cards = shown["cards"].as_u64().ok_or("no cards")?;
    for _ in 0..cards {
        if route(&shown) == link.from {
            break;
        }
        shown = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
    }
    assert_eq!(route(&shown), link.from, "no card for {}", link.from);
    let label = format!("{} · Discovered", link.to);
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
    assert_eq!(chosen["links"]["note"], link.note);
    if !walk.touch {
        let inspected = walk.press(middle(&chosen), ALT)?;
        assert_eq!(route(&inspected), link.from, "Alt+click only inspects");
        assert_eq!(inspected["links"]["note"], link.note);
    }
    let from = chosen["selected"].clone();
    let there = walk.press(middle(&chosen), 0)?;
    assert_eq!(route(&there), link.to, "the click moves to the card");
    assert_ne!(there["selected"], from);
    assert_eq!(steps(&there), [1, 0]);
    is_drawn(walk, &there, link)?;
    assert_eq!(route(&walk.back()?), link.from);
    Ok(json!({"from":link.from,"to":link.to,"links":count}))
}

/// Whether the selected card is in view and shows the page itself: no reason why there is
/// none, no wait, and the page's own heading where it is pressed.
fn is_drawn(walk: &mut Walk, there: &Value, link: &ParameterLink) -> Result {
    // A layout can take longer than the page has to stand still.
    let mut drawn = there.clone();
    let deadline = Instant::now() + Duration::from_secs(30);
    while (drawn["selection"]["waiting"] == true || drawn["blank"] != 0)
        && Instant::now() < deadline
    {
        drawn = walk.page.settled()?;
    }
    let there = &drawn;
    let [x, y, width, height] = card(there);
    let window = [&there["width"], &there["height"]].map(|side| side.as_f64().unwrap_or_default());
    let is_seen = x < window[0] && x + width > 0. && y < window[1] && y + height > 0.;
    assert!(is_seen, "the card is in view: {there}");
    let shown = &there["selection"];
    assert!(shown["error"].is_null(), "{}: {shown}", link.to);
    assert_eq!(shown["waiting"], false, "{}: {shown}", link.to);
    assert_eq!(there["blank"], 0, "a card in view shows only its canvas");

    let (left, top) = (x.max(0.), y.max(0.));
    let clip = json!({"x":left,"y":top,"scale":1,
        "width":(x + width).min(window[0]) - left,"height":(y + height).min(window[1]) - top});
    let taken = walk.page.call(
        "Page.captureScreenshot",
        json!({"format":"png","clip":clip}),
    )?;
    let picture = STANDARD.decode(string(&taken["data"]))?;
    if let Some((out, name)) = &walk.out {
        fs::write(
            out.join(format!("{name}-card-{}.png", link.picture)),
            &picture,
        )?;
    }
    assert!(has_ink(&picture)?, "{}: the card is blank", link.to);

    // The heading stands in the upper part of the page, right of the menu.
    let mut read = Vec::new();
    for down in [0.155, 0.14, 0.17, 0.125, 0.185, 0.2] {
        let at = [x + width * 0.76, y + height * down];
        let pressed = walk.press(at, if walk.touch { 0 } else { ALT })?;
        assert_eq!(route(&pressed), link.to, "the heading is no link");
        let text = string(&pressed["selection"]["text"]);
        let text: String = text.split_whitespace().collect();
        if text == link.heading {
            return Ok(());
        }
        read.push(text);
    }
    Err(format!("{}: no heading {} in {read:?}", link.to, link.heading).into())
}

/// Map a site whose button opens another page with a script, press the button in a replay and
/// save all screens. Nothing but the replay knows where the button leads.
fn replayed(c: &Case) -> Result<String> {
    let page = |title: &str, body: &str| {
        format!(
            r#"<!doctype html><html lang="en"><head><title>{title}</title></head>
<body><main><h1>{title}</h1>{body}</main></body></html>"#
        )
    };
    let start = r#"<p><button id="open-orders" style="width:300px;height:60px">Open my orders</button></p>
<p><a href="/help.html" style="display:block;height:60px">Help</a></p>
<script>document.getElementById("open-orders").onclick = () => { location.href = "/orders.html"; };</script>"#;
    let help = r#"<p><a href="/orders.html">See my orders</a></p>"#;
    for (name, title, body) in [
        ("index.html", "Welcome back", start),
        ("help.html", "Help", help),
        ("orders.html", "My orders", r#"<p><a href="/">Back</a></p>"#),
    ] {
        fs::write(c.site.join(name), page(title, body))?;
    }
    let env = &[("DUI_VIEWER", "gpui"), ("DUI_OFFLINE", "1")];
    let mapped = c.at("home", env, &["map", path(&c.site)], 0)?.json()?;
    let archive = string(&mapped["output"]).to_owned();
    let [source, inputs, saved] = ["source-model", "source-inputs", "expanded-model"]
        .map(|name| Path::new(&archive).join(format!("{name}.json")));
    let steps = json!([{"kind":"click","targetId":"open-orders"}]);
    let state = json!({"execution":{"replay":{"id":"open-orders","steps":steps}}});
    let state = json!({"defaultState":"default","states":{"default":state}});
    fs::write(&inputs, state.to_string())?;
    let mut args = vec!["expand", "--all-screens", path(&source)];
    args.extend(["--width", "390", "--height", "844"]);
    args.extend(["--out", path(&saved), "--execute"]);
    let report = c.at("home", env, &args, 0)?.json()?;
    assert_eq!(report["execution"]["executed"], 3, "{report}");
    Ok(archive)
}

/// Follow the button by key and by click or tap, and come back each time.
fn follow_observed(walk: &mut Walk) -> Result<Value> {
    let (source, target) = ("/", "/orders.html");
    walk.press([4., 240.], 0)?;
    let mut shown = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
    for _ in 0..shown["cards"].as_u64().ok_or("no cards")? {
        if route(&shown) == source {
            break;
        }
        shown = walk.key("ArrowRight", "ArrowRight", 39, 0)?;
    }
    assert_eq!(route(&shown), source);
    let seen = format!("{target} · Observed");
    let mut chosen = walk.next_link()?;
    let count = chosen["links"]["count"].as_u64().ok_or("no links")?;
    for _ in 0..count {
        if chosen["links"]["label"] == seen.as_str() {
            break;
        }
        chosen = walk.next_link()?;
    }
    let links = &chosen["links"];
    assert_eq!(links["label"], seen.as_str(), "{count} links");
    assert_eq!(links["leads"], true);
    let left = json!([format!("{seen} · in the state default")]);
    assert_eq!(links["departures"], left);
    if !walk.touch {
        let inspected = walk.press(middle(&chosen), ALT)?;
        assert_eq!(route(&inspected), source, "Alt+click only inspects");
        assert_eq!(inspected["selection"]["text"], "Open my orders");
    }
    for by_key in [true, false] {
        let there = if by_key {
            walk.enter()?
        } else {
            walk.press(middle(&chosen), 0)?
        };
        assert_eq!(route(&there), target, "by key: {by_key}");
        assert_eq!(steps(&there), [1, 0]);
        chosen = walk.back()?;
        assert_eq!(route(&chosen), source);
        assert_eq!(chosen["links"]["label"], seen.as_str());
    }
    Ok(json!({"from":source,"to":target,"links":count}))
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
    walk_router(c, follow)
}
pub(super) fn check_parameter(c: &Case) -> Result<Value> {
    walk_router(c, follow_parameters)
}
pub(super) fn check_observed(c: &Case) -> Result<Value> {
    let archive = replayed(c)?;
    walk_map(c, "home", &archive, follow_observed)
}

fn walk_router(c: &Case, follow: fn(&mut Walk) -> Result<Value>) -> Result<Value> {
    let map = router::build(c)?;
    walk_map(c, "home-built", string(&map.report["output"]), follow)
}

/// Take the same walk at both sizes on a saved map.
fn walk_map(
    c: &Case,
    home: &str,
    archive: &str,
    follow: fn(&mut Walk) -> Result<Value>,
) -> Result<Value> {
    let (_server, url, _) = serve(c, &c.home(home), archive)?;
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
