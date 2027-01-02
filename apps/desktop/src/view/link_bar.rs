//! The bar under the selected screen: where its links lead, and the way back.
use super::{
    DuiDesktopView,
    travel::goes,
    widgets::{Framed, Seen, act, button_named, row, short},
};
use crate::i18n;
use dui_render_gpui::viewer::links::{Address, Destination, Evidence, Link, Unresolved};
use gpui_kit::{Context, Div, Stateful, TestSupportExt, component::label::Label, prelude::*};

pub(super) const BAR: &str = "link-bar";

impl DuiDesktopView {
    /// Nothing on a screen without links, unless there is a way back.
    pub(super) fn link_bar(&self, cx: &mut Context<Self>) -> Option<Seen<Div>> {
        let count = self.links_on_page().len();
        let (back, forward) = self.travel.steps();
        if count == 0 && back + forward == 0 {
            return None;
        }
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let look = |id: &'static str, label: Label| -> Stateful<Div> {
            row()
                .id(id)
                .flex_shrink_0()
                .px_2()
                .py_1()
                .rounded_md()
                .glass(&p)
                .child(label)
        };
        let label = match self.shown_link() {
            Some(link) => self.destination_label(&link),
            None if self.narrow() => format!("{} {count}", tr.links),
            None => format!("{} {count} · {}", tr.links, tr.link_keys),
        };
        let label = match self.chosen_link().and_then(|link| link.address) {
            Some(Address::Conflict(address)) => format!("{label} ({} {address})", tr.link_conflict),
            Some(Address::Redirect(_)) | Some(Address::NoScreen(_)) | None => label,
        };
        let click = if self.travel.inspects() {
            tr.link_click_inspects
        } else {
            tr.link_click_goes
        };
        let go = self.chosen_link().is_some_and(|link| goes(&link));
        let bar = row()
            .id(BAR)
            .min_w_0()
            .max_w_full()
            .p_1()
            .gap_1()
            .rounded_lg()
            .framed(p.glass_line, p.glass)
            .shadow_md()
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .when(back > 0, |bar| {
                let look = look("link-back", short(tr.link_back, p.foreground));
                let press = act(cx, |this: &mut Self| this.travel(false));
                bar.child(button_named(look, tr.link_back, press))
            })
            .when(forward > 0, |bar| {
                let look = look("link-forward", short(tr.link_forward, p.foreground));
                let press = act(cx, |this: &mut Self| this.travel(true));
                bar.child(button_named(look, tr.link_forward, press))
            })
            .child(row().min_w_0().px_2().child(short(label, p.foreground)))
            .when(go, |bar| {
                let look = look("link-go", short(tr.link_go, p.foreground));
                bar.child(button_named(look, tr.link_go, act(cx, Self::follow_link)))
            })
            .when(count > 0, |bar| {
                let look = look("link-click", short(click, p.muted_foreground));
                let press = act(cx, |this: &mut Self| this.travel.switch_click());
                bar.child(button_named(look, click, press))
            });
        Some(bar.test_support())
    }

    /// A few words about where a link leads. The end is cut where there is no room, so the screen
    /// comes first, and before an address that leads to none comes why.
    pub(super) fn destination_label(&self, link: &Link) -> String {
        let tr = i18n::strings(self.lang);
        let path = |screen: usize| {
            let screens = self.active_run().map(|run| &run.screens);
            let screen = screens.and_then(|screens| screens.get(screen));
            screen.map_or("", |screen| screen.path.as_str())
        };
        if let Some(Address::Redirect(chain)) = &link.address {
            if self.narrow()
                && let Destination::Screen { screen, .. } = &link.to
            {
                return format!("↪ {}", path(*screen));
            }
            return format!("{} {chain}", tr.link_redirect);
        }
        match &link.to {
            Destination::Screen { screen, of } => {
                let how = match link.evidence {
                    Evidence::Discovered => tr.link_discovered,
                    Evidence::Observed => tr.link_observed,
                };
                let several = if *of > 1 {
                    format!(" (1/{of})")
                } else {
                    String::new()
                };
                format!("{} · {how}{several}", path(*screen))
            }
            Destination::Here => tr.link_here.to_owned(),
            Destination::External(address) => format!("{} · {address}", tr.link_external),
            Destination::Unresolved(Unresolved::NoScreen(address)) => {
                format!("{} · {address}", tr.link_no_screen)
            }
            Destination::Unresolved(Unresolved::Computed) => tr.link_computed.to_owned(),
            Destination::Unresolved(Unresolved::Several) => tr.link_several.to_owned(),
            Destination::Unresolved(Unresolved::Ambiguous(address)) => {
                format!("{} · {address}", tr.link_ambiguous)
            }
        }
    }
}
