//! A card on a map paints in many frames and shows what it kept. Once the map rests, the
//! picture is the one that painting the boxes at once gives.

use super::*;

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
        self.cx
            .capture_screenshot(self.window.into())
            .expect("picture")
            .into_raw()
    }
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
