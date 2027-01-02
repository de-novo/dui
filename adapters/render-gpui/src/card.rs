//! One card: a screen of a model laid out by `dui-layout`, painted by this renderer, and, for
//! whoever asks, the report of what it could not draw. Every viewer that shows a model screen, the map viewer
//! on desktop and in the browser, the desktop app and `draw-models`, draws it through here,
//! so a screen looks the same wherever it is shown.

use crate::{
    RenderEnv, RenderReport, SharedLayout, SharedPaintContext,
    document::own_canvas_background,
    model_in_turns::{free_all, free_later},
    page_fonts::PageFonts,
    render_env_for_model, resolve_document_color_scheme,
    shared::{PlacedCard, Screen, cover, layout_page},
};
use dui_layout::turns::{finish, turn};
use gpui::{App, Bounds, IntoElement, Pixels, Point, Styled, Window, WindowTextSystem};
use serde_json::Value;
use std::{
    borrow::Cow,
    cell::{Cell, OnceCell, RefCell},
    collections::BTreeMap,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};

mod moving;
mod report_on_demand;
mod unfinished;
mod words_place;
pub use moving::Pace;
pub use report_on_demand::UnfinishedReport;
pub use unfinished::Unfinished;
pub use words_place::WordsPlace;

/// The archived files a viewer read itself, by asset name. A card given them reads no other
/// file.
pub type ArchiveFiles = BTreeMap<String, Arc<[u8]>>;

/// The canvas of a page without a background.
const WHITE: u32 = 0xffff_ffff;

/// A laid-out screen, ready to paint at any place and size.
pub struct Card {
    pub layout: SharedLayout,
    pub context: SharedPaintContext,
    pub env: RenderEnv,
    /// The canvas colour behind the screen.
    pub background: u32,
    /// Why the screen has an address and no component. Its picture shows nothing then.
    pub no_component: Option<String>,
    /// What the page needs that neither a build nor a server gave. Its picture shows nothing then.
    pub needs_source: Option<String>,
    /// What it does not show, once somebody has asked.
    report: RefCell<Option<Rc<RenderReport>>>,
    /// Where it shows something, once words are to be written beside it.
    rows: OnceCell<words_place::Rows>,
    /// What to say of a blur or mask that is missing in what it drew last.
    uncovered: Cell<Option<&'static str>>,
    /// What it drew last, to draw it again while it moves.
    kept: RefCell<moving::Kept>,
}

/// The environment of a card `width` by `height` CSS pixels whose archive files lie in
/// `asset_dir`: a 16px root font, no font scaling, and the colour scheme the document asks
/// for.
pub fn card_env(model: &Value, width: f32, height: f32, asset_dir: Option<PathBuf>) -> RenderEnv {
    let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(model, None);
    render_env_for_model(
        model,
        &RenderEnv {
            width,
            height,
            font_scale: 1.0,
            root_font_size: 16.0,
            device_scale: 1.0,
            color_scheme,
            color_scheme_unproven,
            unresolved_labels: false,
            asset_dir,
            page_references: Default::default(),
            executed: false,
        },
    )
}

/// The reason of the placeholder about `subject` that stands for the whole page. The page can have
/// layouts around it.
fn missing_page(model: &Value, subject: &str) -> Option<String> {
    let mut nodes: Vec<&Value> = model["components"]
        .as_array()?
        .first()
        .into_iter()
        .collect();
    while let Some(node) = nodes.pop() {
        if node["kind"] == "placeholder" && node["subject"] == subject {
            return node["reason"].as_str().map(str::to_owned);
        }
        nodes.extend(node.get("root"));
        nodes.extend(node["children"].as_array().into_iter().flatten());
    }
    None
}

impl Card {
    /// What the picture lacks, a line for each kind: the content of an element, and once it was
    /// painted a blur or mask that hides something.
    pub fn undrawn(&self) -> Vec<String> {
        let uncovered = self.uncovered.get().map(str::to_owned);
        self.layout
            .undrawn
            .iter()
            .cloned()
            .chain(uncovered)
            .collect()
    }

    /// Keeps what the painter `refused` of what covers a part of the page.
    fn note_covers(&self, refused: &[crate::raster::Failure]) {
        let covers = refused.iter().filter(|(kind, _)| *kind == cover::PROPERTY);
        let said = covers.map(|(_, words)| *words);
        self.uncovered
            .set(said.max_by_key(|words| *words == cover::READABLE));
    }

    /// Lay out the first component of `model`, the screen, in `env`. With `files`, images
    /// come only from them; without, from `env.asset_dir`.
    pub fn lay_out(
        model: &Value,
        env: &RenderEnv,
        files: Option<&ArchiveFiles>,
        text: Rc<WindowTextSystem>,
    ) -> Result<Self, String> {
        finish(Self::lay_out_in_turns(
            Cow::Borrowed(model),
            env,
            files,
            text,
        ))
    }

    /// The same for a model that nobody else needs. That spares a copy of it.
    pub fn lay_out_owned(
        model: Value,
        env: &RenderEnv,
        files: Option<&ArchiveFiles>,
        text: Rc<WindowTextSystem>,
    ) -> Result<Self, String> {
        finish(Self::lay_out_in_turns(Cow::Owned(model), env, files, text))
    }

    /// The same with rests between the steps: see [`Unfinished`].
    async fn lay_out_in_turns(
        model: Cow<'_, Value>,
        env: &RenderEnv,
        files: Option<&ArchiveFiles>,
        text: Rc<WindowTextSystem>,
    ) -> Result<Self, String> {
        free_all().await;
        let env = render_env_for_model(&model, env);
        let background = own_canvas_background(&model, &env);
        let no_component = missing_page(&model, "unresolved route");
        let needs_source = missing_page(&model, "No build and no server");
        let fonts = PageFonts::load(&model, &env);
        turn().await;
        let page = fonts.page_model_in_turns(model).await;
        turn().await;
        let mut layout = layout_page(&page, fonts.clone(), &env, None, text.clone()).await?;
        turn().await;
        let mut context = layout
            .page_context(&page, &env)
            .await
            .ok_or("the laid-out component has no root to paint")?;
        if let Cow::Owned(page) = page {
            free_later(page);
        }
        if let Some(files) = files {
            context.archive_only = true;
            for (name, bytes) in files {
                context.insert_image_asset(name.clone(), bytes.clone());
            }
        } else if let Some(folder) = &env.asset_dir {
            crate::card_images::share(&mut context, folder);
        }
        turn().await;
        context.embedded = crate::shared::embedded_document::lay_out(
            &context.nodes,
            &layout.tree.root,
            &env,
            files,
            &text,
        )?;
        turn().await;
        let missing = context.missing_drawings(&layout.tree.root);
        layout.undrawn.extend(missing);
        Ok(Self {
            background,
            no_component,
            needs_source,
            layout,
            context,
            env,
            report: RefCell::default(),
            rows: OnceCell::new(),
            uncovered: Cell::default(),
            kept: RefCell::default(),
        })
    }

    /// The height of the laid-out screen, which may be taller than its viewport.
    pub fn content_height(&self) -> f32 {
        let root = &self.layout.tree.root;
        (root.y + root.height).max(f64::from(self.env.height)) as f32
    }

    /// Paint the screen with its top left corner at `origin`, `zoom` device-independent
    /// pixels to a CSS pixel. Returns what the painter refused while painting, as a model
    /// property and a reason, such as an effect group too large for the CPU raster.
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        zoom: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<(&'static str, &'static str)> {
        self.paint_canvas(origin, zoom, window);
        let ((), refused) = crate::raster::collect(|| self.paint_boxes(origin, zoom, window, cx));
        self.note_covers(&refused);
        refused
    }

    /// The room of the screen on the map.
    fn area(&self, origin: Point<Pixels>, zoom: f32) -> Bounds<Pixels> {
        let size = gpui::size(
            Pixels::from(self.env.width * zoom),
            Pixels::from(self.content_height() * zoom),
        );
        Bounds { origin, size }
    }

    fn paint_canvas(&self, origin: Point<Pixels>, zoom: f32, window: &mut Window) {
        let canvas = gpui::fill(self.area(origin, zoom), crate::hsla(self.background));
        crate::pen::quad(window, canvas);
    }

    /// Paints the document inside a frame over the page around it, which shows through where
    /// the document has no background of its own.
    pub(crate) fn paint_over(
        &self,
        origin: Point<Pixels>,
        zoom: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.background != WHITE {
            let height = self.content_height().max(self.env.height);
            let size = gpui::size(
                Pixels::from(self.env.width * zoom),
                Pixels::from(height * zoom),
            );
            let bounds = gpui::Bounds { origin, size };
            let canvas = gpui::fill(bounds, crate::hsla(self.background));
            crate::pen::quad(window, canvas);
        }
        self.paint_boxes(origin, zoom, window, cx);
    }

    fn paint_boxes(&self, origin: Point<Pixels>, zoom: f32, window: &mut Window, cx: &mut App) {
        PlacedCard::new(self.screen(), (origin, zoom), window).paint(self.screen(), window, cx);
    }

    fn screen(&self) -> Screen<'_> {
        Screen {
            layout: &self.layout,
            context: &self.context,
            env: &self.env,
            background: self.background,
        }
    }

    /// An element that fills its bounds with the screen, scaled to their width. The window
    /// that shows it calls [`begin_frame`] once at the start of each frame.
    pub fn element(self: Rc<Self>) -> gpui::AnyElement {
        self.element_with_paint(|_| {})
    }

    /// Run `painted` after this card has painted into a visible part of the
    /// window. An element built for layout or clipped out never acknowledges a frame.
    pub fn element_with_paint(
        self: Rc<Self>,
        painted: impl FnOnce(&mut App) + 'static,
    ) -> gpui::AnyElement {
        gpui::canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let zoom = f32::from(bounds.size.width) / self.env.width.max(1.0);
                let uncovered = self.uncovered.get();
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    self.paint(bounds.origin, zoom, window, cx);
                });
                crate::raster::forward(cx);
                if self.uncovered.get() != uncovered {
                    // The words over the card were made before it was painted.
                    cx.refresh_windows();
                }
                if !bounds.intersect(&window.content_mask().bounds).is_empty() {
                    painted(cx);
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

/// Call once at the start of each frame of a window that shows cards: images the painter
/// let go of in earlier frames leave the GPU atlas.
pub fn begin_frame(window: &mut Window) {
    crate::shared::downsample::begin_frame();
    crate::raster::release(window);
}

/// `document` with `component` as its only component: what a card lays out for one screen
/// of a model with many.
pub fn screen_model(document: &Value, component: &Value) -> Value {
    screen_model_owned(document, component.clone())
}

/// As [`screen_model`], reusing the tree when a card has just read its component.
pub fn screen_model_owned(document: &Value, component: Value) -> Value {
    let mut model = match document {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !matches!(key.as_str(), "components" | "screens" | "edges"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Value::Object(serde_json::Map::new())
        }
    };
    model["components"] = Value::Array(vec![component]);
    model["screens"] = Value::Array(Vec::new());
    model["edges"] = Value::Array(Vec::new());
    model
}

#[cfg(test)]
#[test]
fn svg_and_last_paint_cover_are_reported_once() {
    use crate::viewer::live::{LiveCondition, LiveNews, LiveNotice, LivePicture, LiveScreens};
    use gpui::{PlatformTextSystem, TextSystem};
    use serde_json::json;
    let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
    let model = json!({"schemaVersion":1,"files":[],"extractor":{"name":"test","version":"1"},
    "components":[{"id":"page","name":"page","location":location,"root":{
        "kind":"element","id":"root","tag":"div","location":location,"children":[{
            "kind":"element","id":"drawing","tag":"svg","location":location,"props":{
                "width":{"kind":"literal","value":32},"height":{"kind":"literal","value":16},
                "xlink:title":{"kind":"literal","value":"t"}
            }
        }]
    }}]});
    crate::installed_fonts::WEB_TEST.set(true);
    let platform = gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
    platform
        .add_fonts(crate::web_faces().map(Cow::Borrowed).into())
        .expect("fonts");
    let system = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
    let env = RenderEnv {
        executed: true,
        ..RenderEnv::default()
    };
    let card = Card::lay_out(&model, &env, None, Rc::new(system)).expect("layout");
    let gaps = card.undrawn();
    let [svg] = gaps.as_slice() else {
        panic!("expected one drawing warning: {gaps:?}")
    };
    assert!(
        svg.starts_with("<svg>: it is missing (") && svg.contains("xlink:title"),
        "{svg}"
    );
    let mut screens = LiveScreens::default();
    screens.hear(vec![LiveNews {
        screen: "page".into(),
        condition: LiveCondition::Current,
        awaited: true,
        place: None,
    }]);
    screens.take(
        LivePicture {
            screen: "page".into(),
            number: 1,
            picture: Ok(()),
            times: json!({}),
        },
        || 0.,
        |_, ()| Ok(()),
    );
    screens.painted("page", Some(true));
    let check = |expected: &[String]| {
        assert_eq!(card.undrawn(), expected);
        let notice = LiveNotice::over(screens.notice("page"), &card, true).expect("notice");
        assert_eq!(notice.reason(), expected);
        let rows = screens.report(|_| card.undrawn());
        assert_eq!(rows[0]["painted"], 1);
        assert_eq!(rows[0]["condition"], "incomplete");
        assert_eq!(rows[0]["reason"], expected.join("\n"));
    };
    let shadow = ("filter", "drop-shadow");
    let blur = (cover::PROPERTY, cover::READABLE);
    let decorative = (cover::PROPERTY, "A blur or mask is not drawn");
    card.note_covers(&[shadow]);
    check(&gaps);
    for _ in 0..2 {
        card.note_covers(&[shadow, blur, decorative, blur]);
        check(&[svg.clone(), cover::READABLE.into()]);
    }
    card.note_covers(&[decorative]);
    check(&[svg.clone(), decorative.1.into()]);
    card.note_covers(&[]);
    check(&gaps);
}
