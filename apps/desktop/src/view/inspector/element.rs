//! The elements the capture measured on the selected screen, and the box of one of them.
use super::topic;
use crate::{
    i18n,
    store::ScreenItem,
    view::{
        DuiDesktopView,
        widgets::{Framed, act, column, short, small},
    },
};
use dui_core::diff::{BoxModel, RenderNodeSnapshot};
use gpui_kit::{Context, Div, Hsla, MouseButton, Stateful, base::StyledExt, div, prelude::*};

const MOST_ELEMENTS: usize = 12;
const MOST_STYLES: usize = 6;
const MOST_ATTRIBUTES: usize = 4;

const MARGIN: u32 = 0xf59e0b;
const PADDING: u32 = 0x10b981;
const CONTENT: u32 = 0x3b82f6;

/// A nested box of the box model: its outline, and its fill in the same color.
fn shell(color: u32, fill: f32) -> Div {
    let color = Hsla::from(gpui_kit::rgb(color));
    div().rounded_sm().framed(color, Hsla { a: fill, ..color })
}

impl DuiDesktopView {
    pub(super) fn element_box(
        &self,
        screen: &ScreenItem,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let key = (screen.path.clone(), self.selected_width);
        let nodes = self.render_trees.trees_by_screen_width.get(&key)?;
        let picked = self.selected_element_id.as_deref();
        let node = picked
            .and_then(|id| nodes.iter().find(|n| n.id == id))
            .or_else(|| nodes.first())?;
        let p = self.pal();
        let title = i18n::strings(self.lang).element_inspector;
        let rect = &node.rect;
        let place = format!(
            "{}×{} px · ({}, {})",
            rect.width, rect.height, rect.x, rect.y
        );
        let model = node.box_model.clone().unwrap_or_default();
        let choices = nodes.iter().take(MOST_ELEMENTS);
        Some(
            topic("desktop-element-inspector", &p)
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap_x_2()
                        .child(
                            small(format!("{title} ({})", nodes.len()), p.foreground)
                                .font_semibold(),
                        )
                        .child(small(place, p.muted_foreground)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(choices.map(|n| self.element_choice(n, n.id == node.id, cx))),
                )
                .child(self.box_model(node, &model))
                .child(self.element_facts(node, &model)),
        )
    }

    fn element_choice(
        &self,
        node: &RenderNodeSnapshot,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let (line, fill, text) = if on {
            (p.primary, p.primary, p.primary_foreground)
        } else {
            (p.glass_line, p.background, p.foreground)
        };
        let id = node.id.clone();
        let name = format!("{id} ({}×{})", node.rect.width, node.rect.height);
        div()
            .id(format!("el-pick-{id}"))
            .px_1p5()
            .py_0p5()
            .max_w_full()
            .rounded_sm()
            .framed(line, fill)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                act(cx, move |this| this.selected_element_id = Some(id.clone())),
            )
            .child(short(name, text))
    }

    /// Margin, padding and content inside each other, as browser tools draw them.
    fn box_model(&self, node: &RenderNodeSnapshot, model: &BoxModel) -> Div {
        let color = self.pal().foreground;
        let name = i18n::strings(self.lang).box_model;
        let (margin, border, padding) = (&model.margin, &model.border, &model.padding);
        let width = node.rect.width - padding.left - padding.right - border.left - border.right;
        let height = node.rect.height - padding.top - padding.bottom - border.top - border.bottom;
        let size = format!("{} · {} × {} px", node.id, width.max(0), height.max(0));
        let content = shell(CONTENT, 0.20)
            .px_2()
            .py_1()
            .flex()
            .justify_center()
            .child(short(size, color).font_semibold());
        let inner = shell(PADDING, 0.16)
            .p_1p5()
            .flex()
            .flex_col()
            .gap_1()
            .child(small(
                format!(
                    "padding {} {} {} {}",
                    padding.top, padding.right, padding.bottom, padding.left
                ),
                color,
            ))
            .child(content);
        shell(MARGIN, 0.16)
            .p_1p5()
            .flex()
            .flex_col()
            .gap_1()
            .child(small(
                format!(
                    "{name} · margin {} {} {} {}",
                    margin.top, margin.right, margin.bottom, margin.left
                ),
                color,
            ))
            .child(inner)
    }

    fn element_facts(&self, node: &RenderNodeSnapshot, model: &BoxModel) -> Div {
        let p = self.pal();
        let gap = model.gap.as_ref();
        let radius = model.border_radius.as_ref();
        let styles = node.style.iter().take(MOST_STYLES);
        let attributes: Vec<_> = node
            .attributes
            .iter()
            .filter(|(name, _)| !name.starts_with("data-dui-"))
            .take(MOST_ATTRIBUTES)
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        column()
            .gap_0p5()
            .children(gap.map(|gap| small(format!("gap: {gap}"), p.muted_foreground)))
            .children(
                radius.map(|radius| small(format!("border-radius: {radius}"), p.muted_foreground)),
            )
            .children(styles.map(|(name, value)| {
                let id = format!("style-{name}");
                small(format!("{name}: {value}"), p.muted_foreground).id(id)
            }))
            .when(!attributes.is_empty(), |el| {
                let title = i18n::strings(self.lang).attributes;
                let text = format!("{title}: {}", attributes.join(" · "));
                el.child(small(text, p.foreground))
            })
    }
}
