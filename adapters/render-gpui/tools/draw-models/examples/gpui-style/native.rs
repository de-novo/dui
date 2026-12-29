//! Independent reference. Only GPUI divs, GPUI layout bounds and GPUI's offscreen renderer.
use super::scene::{Field, Node};
use gpui::prelude::*;
use gpui::{Div, FlexDirection, HeadlessAppContext, Window, div, px, rgba, size};
use std::{cell::RefCell, collections::BTreeMap, path::Path, rc::Rc, sync::Arc};

type Frames = Rc<RefCell<BTreeMap<&'static str, [f32; 4]>>>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn style(mut view: Div, field: &Field) -> Div {
    use Field::*;
    let p = |n: i32| px(n as f32);
    match *field {
        Size(w, h) => view.w(p(w)).h(p(h)),
        Min(w, h) => view.min_w(p(w)).min_h(p(h)),
        Max(w, h) => view.max_w(p(w)).max_h(p(h)),
        Position(position) => {
            view.style().position = Some(position);
            view
        }
        Inset(v) => {
            let [t, r, b, l] = v.map(|n| n.map_or(gpui::Length::Auto, |v| p(v).into()));
            view.top(t).right(r).bottom(b).left(l)
        }
        Overflow(x, y) => {
            view.style().overflow.x = Some(x);
            view.style().overflow.y = Some(y);
            view
        }
        Shrink(n) => view.flex_shrink(n),
        Basis(w) => view.flex_basis(p(w)),
        Flex => view.flex(),
        Direction(FlexDirection::Row) => view.flex_row(),
        Direction(FlexDirection::Column) => view.flex_col(),
        Direction(FlexDirection::RowReverse) => view.flex_row_reverse(),
        Direction(FlexDirection::ColumnReverse) => view.flex_col_reverse(),
        ItemsCenter => view.items_center(),
        SelfCenter => view.self_center(),
        JustifyCenter => view.justify_center(),
        Grow(f) => view.flex_grow(f),
        Gap(x, y) => view.gap_x(p(x)).gap_y(p(y)),
        Padding([t, r, b, l]) => view.pt(p(t)).pr(p(r)).pb(p(b)).pl(p(l)),
        Margin([t, r, b, l]) => view.mt(p(t)).mr(p(r)).mb(p(b)).ml(p(l)),
        Border([t, r, b, l]) => view
            .border_t(p(t))
            .border_r(p(r))
            .border_b(p(b))
            .border_l(p(l)),
        BorderColor(c) => view.border_color(rgba(c)),
        Corners([a, b, c, d]) => view
            .rounded_tl(p(a))
            .rounded_tr(p(b))
            .rounded_br(p(c))
            .rounded_bl(p(d)),
        Background(c) => view.bg(rgba(c)),
        Opacity(o) => view.opacity(o),
    }
}

fn tree(node: &Node, frames: &Frames) -> Div {
    let mut view = node.fields.iter().fold(div(), style);
    for child in &node.children {
        view = view.child(tree(child, frames));
    }
    let ids: Vec<_> = node.children.iter().map(|n| n.id).collect();
    let frames = frames.clone();
    view.on_children_prepainted(move |bounds, _, _| {
        assert_eq!(ids.len(), bounds.len());
        for (id, b) in ids.iter().zip(bounds) {
            frames.borrow_mut().insert(
                id,
                [
                    b.origin.x.into(),
                    b.origin.y.into(),
                    b.size.width.into(),
                    b.size.height.into(),
                ],
            );
        }
    })
}

struct Reference(Node, Frames);

impl Render for Reference {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        tree(&self.0, &self.1)
    }
}

pub fn capture(cases: &[(String, Node)], width: i32, height: i32, out: &Path) -> Result<()> {
    let mut app = HeadlessAppContext::with_platform(
        gpui_platform::current_platform(true).text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let extent = size(px(width as f32), px(height as f32));
    let wrapper = |node: &Node| Node {
        id: "viewport",
        fields: vec![Field::Size(width, height)],
        children: vec![node.clone()],
    };
    let handle = app.open_window(extent, |_, cx| {
        cx.new(|_| Reference(wrapper(&cases[0].1), Frames::default()))
    })?;
    app.simulate_window_scale_factor_change(handle.into(), 1.0);
    for (name, node) in cases {
        let frames = Frames::default();
        app.update_window(handle.into(), |root, win, cx| {
            let root = root.downcast::<Reference>().expect("reference view");
            root.update(cx, |view, cx| {
                *view = Reference(wrapper(node), frames.clone());
                cx.notify();
            });
            win.refresh();
            win.draw(cx).clear(cx);
        })?;
        let image = app.capture_screenshot(handle.into())?;
        assert_eq!(image.dimensions(), (width as u32, height as u32));
        image.save(out.join(format!("{name}.png")))?;
        std::fs::write(out.join(format!("{name}.rgba")), image.as_raw())?;
        std::fs::write(
            out.join(format!("{name}.json")),
            serde_json::to_vec(&*frames.borrow())?,
        )?;
    }
    Ok(())
}
