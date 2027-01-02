//! The bar under the selected screen: where its links lead, and the way back.

use super::{Palette, glass};
use crate::viewer::{Action, INSET, Viewer, links::Address};
use gpui::{prelude::*, *};

/// The room that the map leaves for the bar.
pub(in crate::viewer) const LINK_BAR: f32 = 60.;

impl Viewer {
    /// Nothing on a screen without links, unless there is a way back.
    pub(super) fn link_bar(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        self.selected?;
        let count = self.links_on_page().len();
        let (back, forward) = self.travel.steps();
        if count == 0 && back + forward == 0 {
            return None;
        }
        let p = Palette::new(self.dark());
        let small = self.small(window);
        let area = self.map_area(window);
        let page = window.viewport_size();
        let chosen = self.travel.link.as_ref().and_then(|id| self.leads_to(id));
        let goes = chosen.is_some_and(|link| Self::goes(&link));
        let label = match self.shown_link() {
            Some(link) => match &link.address {
                Some(Address::Redirect(chain)) => match (small, &link.to) {
                    (true, crate::viewer::links::Destination::Screen { screen, .. }) => {
                        format!("↪ {}", self.archive.cards[*screen].route)
                    }
                    _ => format!("Redirect: {chain}"),
                },
                _ => self.destination_label(&link),
            },
            None => self.link_hint(count, small),
        };
        let mode = match (small, self.travel.follows) {
            (false, true) => "Click: go",
            (false, false) => "Click: inspect",
            (true, true) => "Tap: go",
            (true, false) => "Tap: inspect",
        };
        let bar = glass(self.dark())
            .flex()
            .items_center()
            .max_w_full()
            .p(px(3.))
            .gap(px(2.))
            // The pointer is not over the page any more.
            .on_mouse_move(cx.listener(|this, _, _, cx| this.hover(None, cx)))
            .when(back > 0, |s| {
                s.child(self.tool("link-back", "Back", Action::Back, cx).flex_none())
            })
            .when(forward > 0, |s| {
                let button = self.tool("link-forward", "Forward", Action::Forward, cx);
                s.child(button.flex_none())
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .px(px(8.))
                    .text_size(px(12.))
                    .text_color(rgb(p.text))
                    .child(label),
            )
            .when(goes, |s| {
                let button = self.tool("link-go", "Go", Action::Follow, cx);
                s.child(button.flex_none().bg(rgb(p.muted)))
            })
            .when(count > 0, |s| {
                let button = self.tool("link-mode", mode, Action::ClickMode, cx);
                s.child(button.flex_none().text_color(rgb(p.secondary)))
            });
        Some(
            div()
                .absolute()
                .left(area.left() + px(INSET))
                .w((area.size.width - px(2. * INSET)).max(px(1.)))
                .bottom(page.height - area.bottom() - px(LINK_BAR))
                .flex()
                .justify_center()
                .child(bar),
        )
    }

    /// How to use the links of a screen. A finger has neither keys nor a pointer that hovers.
    fn link_hint(&self, count: usize, small: bool) -> String {
        let links = match count {
            0 => return "No links on this screen".into(),
            1 => "1 link".to_owned(),
            count => format!("{count} links"),
        };
        if small {
            links
        } else {
            format!("{links} · L next, Enter go, Alt+click inspect")
        }
    }
}
