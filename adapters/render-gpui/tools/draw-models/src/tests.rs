//! A card on a map paints in many frames and shows what it kept. Once the map rests, the
//! picture is the one that painting the boxes at once gives.

use super::*;

mod control_rows;

/// Effect groups, clips, round corners, blend modes and images.
const SETS: [&str; 6] = [
    "style.blend",
    "style.clip",
    "style.corner",
    "style.filter",
    "style.image",
    "style.overflow",
];

fn models(set: &str) -> BTreeMap<String, Value> {
    let text = fs::read_to_string(folder().join(format!("{set}.json"))).expect("picture set");
    let mut set: Value = serde_json::from_str(&text).expect("JSON");
    serde_json::from_value(set["models"].take()).expect("models")
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../render-web/fixtures/pictures")
}

#[cfg(target_os = "macos")]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_platform_apple::AppleTextSystem::new())
}

#[cfg(not(target_os = "macos"))]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    gpui_platform::current_platform(true).text_system()
}

struct Screen {
    cx: HeadlessAppContext,
    window: WindowHandle<Sheet>,
}

impl Screen {
    fn new() -> Self {
        let mut cx = headless(fonts());
        let window = cx
            .open_window(size(px(400.0), px(300.0)), |_, cx| {
                cx.new(|_| Sheet::default())
            })
            .expect("window");
        Self { cx, window }
    }

    fn picture(&mut self, model: &Value, files: Option<PathBuf>, on_map: bool) -> Vec<u8> {
        self.picture_at(model, files, (HOME, on_map))
    }

    fn picture_at(
        &mut self,
        model: &Value,
        files: Option<PathBuf>,
        place: (Camera, bool),
    ) -> Vec<u8> {
        let extent = (400.0, 300.0, 1.0);
        show(&mut self.cx, self.window, (model, files), extent, place).expect("a drawn model");
        self.shown()
    }

    /// The pixels of the last frame.
    fn shown(&mut self) -> Vec<u8> {
        self.cx
            .capture_screenshot(self.window.into())
            .expect("picture")
            .into_raw()
    }
}

#[test]
fn a_model_is_read_in_the_form_in_which_it_is_sent() {
    let model = models("style.corner")
        .into_values()
        .next()
        .expect("a model");
    let sent = dui_core::source_model::share_styles(model.clone());
    assert!(dui_core::source_model::shares_styles(&sent.to_string()));
    let read = |model: &Value| valid_model(&model.to_string());
    assert_eq!(read(&sent), read(&model));
    assert!(read(&sent).is_ok());
}

#[test]
fn a_card_at_rest_on_a_map_shows_what_its_boxes_show() {
    let mut screen = Screen::new();
    let mut drawn = std::collections::BTreeSet::new();
    for (name, model) in SETS.into_iter().flat_map(models) {
        let at_once = screen.picture(&model, Some(folder()), false);
        assert!(
            screen.picture(&model, Some(folder()), true) == at_once,
            "{name}"
        );
        drawn.insert(at_once);
    }
    // The pictures say something: most of them differ from each other.
    assert!(drawn.len() > 50, "{}", drawn.len());
}

/// A zoom and a place that are no whole numbers put the edges of boxes, clips and round corners
/// between the pixels.
#[test]
fn a_zoomed_card_at_rest_on_a_map_shows_what_its_boxes_show() {
    let odd = Camera {
        away: -3.37,
        zoom: 1.4833,
    };
    let mut screen = Screen::new();
    for (name, model) in SETS.into_iter().flat_map(models) {
        let at_once = screen.picture_at(&model, Some(folder()), (odd, false));
        assert!(
            screen.picture_at(&model, Some(folder()), (odd, true)) == at_once,
            "{name}"
        );
    }
}

#[test]
fn an_image_that_comes_later_replaces_the_kept_picture() {
    let mut screen = Screen::new();
    let mut changed = 0;
    for (name, model) in models("style.image") {
        let without = screen.picture(&model, None, true);
        let with = screen.picture(&model, Some(folder()), true);
        assert!(
            with == screen.picture(&model, Some(folder()), false),
            "{name}"
        );
        changed += usize::from(with != without);
    }
    assert!(changed > 0);
}

fn from() -> Value {
    json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1})
}

fn length(value: f64) -> Value {
    json!({"kind": "length", "value": value, "unit": "px"})
}

fn colour(value: &str) -> Value {
    json!({"kind": "color", "value": value})
}

fn element(id: &str, style: &Value, children: Vec<Value>) -> Value {
    let values = style.as_object().expect("styles").iter();
    let style: Vec<_> = values
        .map(|(property, value)| {
            json!({"property": property, "value": value,
                "from": {"syntax": "stylesheet", "text": "fixture", "location": from()}})
        })
        .collect();
    json!({"kind": "element", "id": id, "tag": "div", "location": from(), "style": style,
        "children": children})
}

fn page(children: Vec<Value>) -> Value {
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": from(),
            "root": element("root", &json!({}), children)}],
        "screens": [{"id": "page", "name": "page", "component": "page", "origin": "syntax",
            "location": from()}]})
}

/// Dark rows without a gap, each with a line of light text in it.
fn list() -> Value {
    let style = json!({"height": length(30.0), "fontSize": length(16.0),
        "background": colour("#223344"), "color": colour("#ffffff")});
    let rows = (0..10).map(|row| {
        let text = json!({"kind": "text", "id": format!("text{row}"), "location": from(),
            "parts": [{"kind": "literal", "value": "Continue to the next of these rows"}]});
        element(&format!("row{row}"), &style, vec![text])
    });
    page(rows.collect())
}

/// Panels in each other that clip what they hold, each with rows of its own. With `still`
/// each has a transform that leaves it where it is.
fn panels(still: bool) -> Value {
    let hidden = json!({"kind": "keyword", "value": "hidden"});
    let mut inner = Vec::new();
    for level in 0..12 {
        let rows = (0..40).map(|row| {
            let red = (level * 37 + row * 11) % 256;
            let style = json!({"height": length(2.0),
                "background": colour(&format!("#{red:02x}8040"))});
            element(&format!("row{level}-{row}"), &style, Vec::new())
        });
        let mut style = json!({"overflowX": hidden, "overflowY": hidden});
        if still {
            let zero = json!({"value": 0, "unit": "px"});
            style["transform"] = json!({"kind": "transforms",
                "operations": [{"translate": {"x": zero, "y": zero}}]});
        }
        let children = inner.into_iter().chain(rows).collect();
        inner = vec![element(&format!("panel{level}"), &style, children)];
    }
    page(inner)
}

/// How far a soft picture may be off, in pixels.
const OFF: usize = 4;

/// The darkest, the mean and the lightest red of each block of a picture, without the `inset`
/// at its edges.
fn blocks(picture: &[u8], inset: usize) -> Vec<[usize; 3]> {
    const SIDE: usize = 24;
    let corners = (0..300 / SIDE).flat_map(|y| (0..400 / SIDE).map(move |x| (x, y)));
    let inner = inset..SIDE - inset;
    corners
        .map(|(x, y)| {
            let rows = inner.clone().map(|row| (y * SIDE + row) * 400);
            let reds = rows.flat_map(|row| {
                let columns = inner.clone().map(move |column| row + x * SIDE + column);
                columns.map(|at| usize::from(picture[at * 4]))
            });
            let (low, sum, high) = reds.fold((255, 0, 0), |(low, sum, high), red| {
                (red.min(low), sum + red, red.max(high))
            });
            [low, sum / inner.len().pow(2), high]
        })
        .collect()
}

/// How many blocks with text in `exact` have none in `moving`, or lack the box behind it; and
/// how many have text.
fn lost(exact: &[u8], moving: &[u8]) -> (usize, usize) {
    let has_text = |[low, _, high]: [usize; 3]| high - low > 60;
    let inside = blocks(exact, OFF);
    let pairs = inside.iter().zip(blocks(exact, 0)).zip(blocks(moving, 0));
    let lost = pairs.filter(|&((&inside, exact), moving)| {
        has_text(inside) && !has_text(moving) || exact[1].abs_diff(moving[1]) > 60
    });
    let text = inside.iter().filter(|&&block| has_text(block));
    (lost.count(), text.count())
}

/// Whoever zooms out sees the card grow into the window. What comes into view was cut off in
/// the picture from close by, but the card was whole before.
#[test]
fn a_card_that_was_whole_once_never_shows_less() {
    zoom_out(true);
}

/// As after a change of its file while the map is zoomed in.
#[test]
fn a_card_first_painted_from_close_by_has_no_gaps_either() {
    zoom_out(false);
}

fn zoom_out(whole_before: bool) {
    let mut screen = Screen::new();
    let model = list();
    let at = |away: f32, zoom: f32| Camera { away, zoom };
    let near = at(-500.0, 4.0);
    let out = (1..=30).map(|step| {
        let step = step as f32 / 30.0;
        at(-500.0 * (1.0 - step), 4.0 - 3.0 * step)
    });
    let exact: Vec<_> = (out.clone())
        .map(|place| screen.picture_at(&model, None, (place, false)))
        .collect();
    // A new card, which has not been on a map yet.
    screen.picture_at(&model, None, (near, false));
    if whole_before {
        settle(&mut screen.cx, screen.window, HOME).expect("the whole card");
    }
    settle(&mut screen.cx, screen.window, near).expect("the card from close by");
    let mut soft = 0;
    let mut lacking = Vec::new();
    for (step, (place, exact)) in out.zip(&exact).enumerate() {
        frame_on_map(&mut screen.cx, screen.window, place).expect("a frame");
        let shown = screen.shown();
        let (lost, text) = lost(exact, &shown);
        assert!(text > 15, "{text} blocks have text in them");
        if lost > 0 {
            lacking.push((step, lost, text));
        }
        soft += usize::from(&shown != exact);
    }
    assert!(
        lacking.is_empty(),
        "frame, blocks that lack something, blocks with text: {lacking:?}"
    );
    // It was the kept pictures that showed.
    assert!(soft > 20, "{soft}");
}

/// A page has such transforms on many boxes. A map that made the boxes in each of them anew in
/// each frame showed an empty card for seconds.
#[test]
fn transforms_that_change_nothing_take_a_map_no_time() {
    let mut screen = Screen::new();
    let mut frames = |model: &Value| {
        let at_once = screen.picture(model, None, false);
        let mut count = 1;
        while frame_on_map(&mut screen.cx, screen.window, HOME).expect("a frame") {
            count += 1;
        }
        assert!(screen.shown() == at_once, "the card on the map differs");
        (at_once, count)
    };
    let (plain, without) = frames(&panels(false));
    let (still, with) = frames(&panels(true));
    assert!(plain == still, "the transforms change the picture");
    assert!(with <= 3 * without + 5, "{with} frames, {without} without");
}

/// `boxes` has neither the visibility of an element nor the placeholders.
#[test]
fn the_report_names_hidden_elements_and_placeholders() {
    let style = json!({"visibility": {"kind": "keyword", "value": "hidden"}});
    let gap = json!({"kind": "placeholder", "id": "gap", "location": from(), "reason": "unknown"});
    let inner = element("inner", &json!({}), Vec::new());
    let shown = element("shown", &json!({}), Vec::new());
    let model = page(vec![element("outer", &style, vec![inner, gap]), shown]);
    let mut screen = Screen::new();
    screen.picture(&model, None, false);
    let card = screen
        .cx
        .update_window(screen.window.into(), |view, _, cx| {
            let view = view.downcast::<Sheet>().expect("a sheet");
            view.read(cx).card.clone().expect("a card")
        })
        .expect("the window");
    let found = unseen_boxes(&card.layout.tree, &card.context);
    assert_eq!(found, [vec!["outer", "inner"], vec!["gap"]]);
}
