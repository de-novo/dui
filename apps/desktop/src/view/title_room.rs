//! Which parts of the title bar have room. The map options offer the others.
use super::{DuiDesktopView, diff::diff_modes};
use crate::i18n;
use gpui_kit::{
    App, FontWeight, Pixels, TextRun,
    component::{ActiveTheme as _, TITLE_BAR_HEIGHT},
    font, px,
};

/// The parts of the title bar that give way in a narrow window, the first one last.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TitlePart {
    /// The comment count in words instead of a number.
    CommentWords,
    Compare,
    CompareModes,
    Widths,
    CompareCounts,
    Theme,
    ChangedOnly,
    Evidence,
}

impl TitlePart {
    /// Parts of the comparison stand only beside its switch.
    fn needs_compare(self) -> bool {
        matches!(
            self,
            Self::CompareModes | Self::CompareCounts | Self::ChangedOnly
        )
    }
}

/// What the window's own buttons take of the title bar: at the left on macOS, else at the right.
pub(super) const BAR_START: f32 = if cfg!(target_os = "macos") {
    76.0
} else {
    12.0
};
const BAR_END: f32 = if cfg!(target_os = "macos") {
    8.0
} else {
    3.0 * 34.0 + 8.0
};

/// The most room a run's name takes in the bar, and the least it is left with.
pub(super) const RUN_NAME: f32 = 220.0;
const RUN_NAME_LEAST: f32 = 96.0;
/// The most room the name of the run to compare with takes.
pub(super) const PEER_NAME: f32 = 190.0;

/// The gap between two parts of the bar.
const GAP: f32 = 8.0;
/// What a round button takes beside its text.
const PILL: f32 = 18.0;

/// The parts that fit into `room`, in their order.
fn fitting(mut room: f32, parts: &[(TitlePart, f32)]) -> Vec<TitlePart> {
    let mut shown = Vec::new();
    for &(part, width) in parts {
        let alone = part.needs_compare() && !shown.contains(&TitlePart::Compare);
        if width > 0.0 && width <= room && !alone {
            room -= width;
            shown.push(part);
        }
    }
    shown
}

impl DuiDesktopView {
    /// The room between the window's own buttons.
    pub(super) fn title_room(&self) -> f32 {
        (self.viewport_w - BAR_START - BAR_END).max(0.0)
    }

    pub(super) fn title_shows(&self, part: TitlePart) -> bool {
        self.title_parts.contains(&part)
    }

    pub(super) fn fit_title(&mut self, cx: &App) {
        debug_assert_eq!(TITLE_BAR_HEIGHT, px(34.0));
        let text = |text: &str| self.text_width(text, cx);
        let tr = i18n::strings(self.lang);
        let options = text(tr.map_options) + 34.0;
        let run = self.active_run().map_or(0.0, |run| {
            let name = text(&self.run_title(run)).min(RUN_NAME);
            let least = if self.narrow() { RUN_NAME_LEAST } else { name };
            name.min(least) + 34.0
        });
        let open = self.open_comments();
        let count = if open == 0 {
            0.0
        } else {
            text(&format!("● {open}")) + PILL
        };
        // The rail's button and the wordmark stand before the run.
        let wordmark = if self.narrow() { 0.0 } else { 30.0 };
        let always = 24.0 + wordmark + run + count + options + GAP * 5.0;
        let room = self.title_room() - always;
        self.title_parts = fitting(room, &self.part_widths(count, cx));
    }

    /// Every part with the room it takes, the most needed first.
    fn part_widths(&self, count: f32, cx: &App) -> [(TitlePart, f32); 8] {
        let tr = i18n::strings(self.lang);
        let text = |text: &str| self.text_width(text, cx);
        let pill = |label: &str| text(label) + PILL + GAP;
        let words = text(&self.lang.open_comments(self.open_comments())) + 26.0 - count;
        let peer = self.diff_peer();
        let compare = peer.as_ref().map_or(0.0, |peer| {
            let next = if self.canvas_diff_enabled && peer.next.is_some() {
                pill("⇄")
            } else {
                0.0
            };
            text(&self.compare_title(peer)).min(PEER_NAME) + PILL + 26.0 + GAP + next
        });
        let modes: f32 = diff_modes(tr).iter().map(|mode| pill(mode.label)).sum();
        let widths = self
            .active_run()
            .map_or_else(Vec::new, |run| run.width_choices(self.selected_width));
        let widths: f32 = widths.iter().take(4).map(|w| pill(&format!("{w}px"))).sum();
        let comparing = |width: f32| {
            if self.canvas_diff_enabled { width } else { 0.0 }
        };
        [
            (
                TitlePart::CommentWords,
                if count > 0.0 { words } else { 0.0 },
            ),
            (TitlePart::Compare, compare),
            (TitlePart::CompareModes, comparing(modes)),
            (TitlePart::Widths, widths),
            (
                TitlePart::CompareCounts,
                comparing(text(&self.diff_counts()) + GAP),
            ),
            (TitlePart::Theme, 24.0 + GAP),
            (TitlePart::ChangedOnly, comparing(pill(tr.changed_only))),
            (TitlePart::Evidence, pill(tr.capture_evidence)),
        ]
    }

    /// The width of a label of the bar, in its heaviest weight.
    fn text_width(&self, text: &str, cx: &App) -> f32 {
        let mut face = font(cx.theme().font_family.clone());
        face.weight = FontWeight::SEMIBOLD;
        let run = TextRun {
            len: text.len(),
            font: face,
            ..Default::default()
        };
        let size: Pixels = px(12.0);
        let line = self.card_text.layout_line(text, size, &[run], None);
        f32::from(line.width).ceil()
    }
}

#[cfg(test)]
mod tests {
    use super::{TitlePart, fitting};

    #[test]
    fn the_first_parts_get_the_room_and_no_part_of_a_missing_comparison() {
        let parts = [
            (TitlePart::Compare, 100.0),
            (TitlePart::CompareModes, 80.0),
            (TitlePart::Theme, 20.0),
            (TitlePart::Evidence, 0.0),
        ];
        assert_eq!(fitting(200.0, &parts), parts.map(|(part, _)| part)[..3]);
        let modes_do_not_fit = [TitlePart::Compare, TitlePart::Theme];
        assert_eq!(fitting(150.0, &parts), modes_do_not_fit);
        assert_eq!(fitting(90.0, &parts), [TitlePart::Theme]);
        assert_eq!(fitting(-5.0, &parts), []);
    }
}
