//! `--draw-cards LIST`: draws model files the way the desktop draws a saved run's screen,
//! in the desktop's own app setup and without a window on the screen, so the pictures can
//! be compared with the renderer's `draw-models` by hash. Each line of `LIST` is
//! `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT`, as for `draw-models`; the render report of
//! each card goes to `OUT.png.json`.

use crate::{
    model_card::{self, CardModel, ModelLoad, PaintedCard, RunModel, ScreenRef},
    snapshot::headless_app,
};
use gpui_kit::{
    AppContext, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window,
    WindowHandle, div, px, size,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, rc::Rc, sync::Arc};

#[derive(Default)]
struct Sheet(Option<Rc<PaintedCard>>);

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        dui_render_gpui::begin_frame(window);
        div().size_full().children(
            self.0
                .as_ref()
                .map(|painted| painted.card.clone().element()),
        )
    }
}

/// Prove the first component, as draw-models does. Validate before adding a lookup
/// entry so a dangling reference cannot become valid by naming the proof screen.
fn run_of(text: &str, folder: &Path) -> Result<(RunModel, String, String), String> {
    let text = dui_core::source_model::unshared_text(text)?;
    let mut document = match model_card::read_model(&text) {
        ModelLoad::Loaded(document) => document,
        ModelLoad::Invalid(reason) => {
            return Err(model_card::Unpainted::InvalidSource(reason).to_string());
        }
        ModelLoad::Missing => return Err("missing proof model".to_owned()),
    };
    let component = document
        .first_component_id()
        .ok_or("missing first component")?;
    let (id, path) = match document.screens.iter().find(|s| s.component == component) {
        Some(screen) => (
            screen.id.clone(),
            screen
                .route
                .as_deref()
                .or(screen.route_template.as_deref())
                .unwrap_or("/")
                .to_owned(),
        ),
        None => {
            // Only the desktop lookup needs a screen. Leave the archived facts intact.
            let component = component.to_owned();
            let screens = &mut Arc::get_mut(&mut document)
                .ok_or("shared proof model")?
                .screens;
            let mut id = "screen-proof".to_owned();
            let mut suffix = 0;
            let index = loop {
                match screens.binary_search_by(|screen| screen.id.cmp(&id)) {
                    Err(index) => break index,
                    Ok(_) => {
                        suffix += 1;
                        id = format!("screen-proof-{suffix}");
                    }
                }
            };
            screens.insert(
                index,
                ScreenRef {
                    id: id.clone(),
                    name: component.clone(),
                    route: Some("/".to_owned()),
                    route_template: None,
                    component,
                    shown_state: None,
                },
            );
            (id, "/".to_owned())
        }
    };
    let run = RunModel {
        expanded: ModelLoad::Missing,
        source: ModelLoad::Loaded(document).into(),
        dir: Some(folder.to_owned()),
    };
    Ok((run, id, path))
}

fn draw(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    model: &Path,
    out: &str,
    viewport: (u32, u32),
) -> Result<Value, String> {
    let text = fs::read_to_string(model).map_err(|error| error.to_string())?;
    let (run, id, path) = run_of(&text, model.parent().unwrap_or(Path::new(".")))?;
    let report = cx
        .update_window(window.into(), |view, window, cx| {
            let card = model_card::card_for_screen(
                &run,
                &id,
                &path,
                viewport,
                window.scale_factor(),
                window.text_system().clone(),
            );
            let painted = match card {
                CardModel::Painted(painted) => painted,
                CardModel::Unrenderable(reason) => return Err(reason.to_string()),
            };
            let report = serde_json::to_value(painted.card.known_report().as_deref())
                .map_err(|e| e.to_string());
            let view = view
                .downcast::<Sheet>()
                .map_err(|_| "the window has another view".to_owned())?;
            view.update(cx, |sheet, cx| {
                sheet.0 = Some(painted);
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            report
        })
        .map_err(|error| error.to_string())??;
    let picture = cx
        .capture_screenshot(window.into())
        .map_err(|error| error.to_string())?;
    picture.save(out).map_err(|error| error.to_string())?;
    Ok(report)
}

/// Draw every card of `list`. A card that cannot be drawn writes its reason as the report.
pub fn draw_cards(list: &Path) -> Result<(), String> {
    let list = fs::read_to_string(list).map_err(|error| error.to_string())?;
    let mut cx = headless_app();
    let mut windows: BTreeMap<(u32, u32), WindowHandle<Sheet>> = BTreeMap::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [model, out, width, height] = fields[..] else {
            return Err(format!("bad line {line}"));
        };
        let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else {
            return Err(format!("bad viewport in {line}"));
        };
        let window = match windows.get(&(width, height)) {
            Some(window) => *window,
            None => {
                let extent = size(px(width as f32), px(height as f32));
                let window = cx
                    .open_window(extent, |_, cx| cx.new(|_| Sheet::default()))
                    .map_err(|error| error.to_string())?;
                cx.simulate_window_scale_factor_change(window.into(), 1.0);
                windows.insert((width, height), window);
                window
            }
        };
        let value = draw(&mut cx, window, Path::new(model), out, (width, height))
            .unwrap_or_else(|error| json!({ "error": error }));
        fs::write(format!("{out}.json"), format!("{value}\n")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location() -> Value {
        json!({"file":"app.tsx", "line":1, "column":1, "start":0, "end":1})
    }

    fn component(id: &str) -> Value {
        json!({
            "id":id, "name":id, "location":location(),
            "root":{"kind":"element", "id":format!("{id}-root"), "tag":"div",
                    "children":[], "location":location()}
        })
    }

    fn model() -> Value {
        json!({
            "schemaVersion":1, "extractor":{"name":"test", "version":"0"},
            "files":[{"path":"app.tsx", "language":"typescript", "sha256":"0".repeat(64)}],
            "components":[component("A")]
        })
    }

    fn screen(id: &str, route: &str, component: &str) -> Value {
        json!({
            "id":id, "name":id, "route":route, "component":component,
            "origin":"syntax", "location":location()
        })
    }

    fn evidence(id: &str) -> Value {
        json!({"styleEvidence":[{"screen":id, "observed":["class-attribute"]}]})
    }

    fn proof(model: Value, expected_id: &str, expected_path: &str) -> model_card::ChosenScreen {
        let (run, id, path) = run_of(&model.to_string(), Path::new(".")).expect("valid proof");
        assert_eq!(id, expected_id);
        assert_eq!(path, expected_path);
        let chosen = model_card::choose_screen(&run, &id, &path).expect("proof screen");
        assert_eq!(chosen.component, "A");
        chosen
    }

    #[test]
    fn component_only_proof() {
        proof(model(), "screen-proof", "/");
    }

    #[test]
    fn the_shared_live_form_preserves_the_first_component() {
        let mut doc = model();
        doc["components"] = json!([component("A"), component("B")]);
        doc["screens"] = json!([screen("base", "/", "B"), screen("detail", "/detail", "A")]);
        doc["documentStyle"] = evidence("detail");
        let wire = dui_core::source_model::share_styles(doc);
        let (run, id, path) = run_of(&wire.to_string(), Path::new(".")).expect("shared model");
        assert_eq!((&*id, &*path), ("detail", "/detail"));
        let chosen = model_card::choose_screen(&run, &id, &path).expect("first declared component");
        assert_eq!(chosen.component, "A");
        assert_eq!(chosen.document.screens.len(), 2);
    }

    #[test]
    fn a_component_only_proof_must_have_a_component() {
        let mut doc = model();
        doc["components"] = json!([]);
        let error = run_of(&doc.to_string(), Path::new(".")).expect_err("no drawing target");
        assert!(error.contains("component"), "{error}");
    }

    #[test]
    fn keeps_the_screen_referenced_by_style_evidence() {
        let mut doc = model();
        doc["screens"] = json!([screen("route:/demo", "/demo", "A")]);
        doc["documentStyle"] = evidence("route:/demo");
        let chosen = proof(doc, "route:/demo", "/demo");
        assert_eq!(chosen.document.screens.len(), 1);
    }

    #[test]
    fn a_screen_with_only_a_route_template_keeps_its_identity() {
        let mut doc = model();
        let mut route = screen("detail", "/", "A");
        route.as_object_mut().expect("screen").remove("route");
        route["routeTemplate"] = json!("/items/:id");
        doc["screens"] = json!([route]);
        doc["documentStyle"] = evidence("detail");
        proof(doc, "detail", "/items/:id");
    }

    #[test]
    fn proof_id_cannot_repair_dangling_evidence() {
        let mut doc = model();
        doc["documentStyle"] = evidence("screen-proof");
        let reason = run_of(&doc.to_string(), Path::new(".")).expect_err("unknown screen");
        assert!(
            reason.contains("/documentStyle/styleEvidence/0/screen"),
            "{reason}"
        );
    }

    #[test]
    fn first_matching_screen_wins_even_when_another_component_owns_root() {
        let mut doc = model();
        doc["components"] = json!([component("A"), component("B")]);
        doc["screens"] = json!([
            screen("route:/", "/", "B"),
            screen("route:/demo", "/demo", "A"),
            screen("route:/other", "/other", "A")
        ]);
        doc["documentStyle"] = evidence("route:/");
        let chosen = proof(doc, "route:/demo", "/demo");
        assert_eq!(chosen.document.screens.len(), 3);
    }

    #[test]
    fn unmatched_first_component_gets_a_unique_lookup_entry() {
        let mut doc = model();
        doc["components"] = json!([component("A"), component("B")]);
        doc["screens"] = json!([
            screen("screen-proof", "/", "B"),
            screen("screen-proof-1", "/about", "B"),
            screen("z", "/end", "B")
        ]);
        doc["documentStyle"] = evidence("screen-proof");
        let chosen = proof(doc, "screen-proof-2", "/");
        assert_eq!(chosen.document.screens.len(), 4);
        assert_eq!(chosen.document.screens[0].component, "B");
        assert_eq!(chosen.document.screens[2].id, "screen-proof-2");
        assert_eq!(chosen.document.screens[3].id, "z");
    }
}
