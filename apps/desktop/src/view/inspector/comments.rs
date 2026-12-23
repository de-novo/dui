//! The review comments of the selected screen: the list, and the line that writes a new one.
use crate::{
    i18n,
    store::{CommentItem, RunItem, ScreenItem},
    view::{
        CommentTargetChoice, DuiDesktopView, route_short_name,
        widgets::{Framed, act, choice, column, row, short, small},
    },
};
use gpui_kit::{
    Context, Div, SharedString, Stateful,
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
    },
    div,
    prelude::*,
};

impl DuiDesktopView {
    /// The comments on this screen, and the project's comments that name no screen.
    pub(super) fn screen_comments(&self, run: &RunItem, screen: &ScreenItem) -> Vec<&CommentItem> {
        let about_screen = |c: &CommentItem| match (&c.screen_id, &c.screen_path) {
            (Some(id), _) => *id == screen.id,
            (None, Some(path)) => *path == screen.path,
            (None, None) => true,
        };
        let comments = self.workspace.comments.iter();
        comments
            .filter(|c| c.project_id == run.project_id && about_screen(c))
            .collect()
    }

    /// What a new comment is about: the screen, the shown width or the first link.
    pub(super) fn comment_targets(&self, screen: &ScreenItem, cx: &mut Context<Self>) -> Div {
        let tr = i18n::strings(self.lang);
        let target = |id: &'static str, label: SharedString, target: CommentTargetChoice| {
            choice(id, label, self.comment_target == target).on_click(act(cx, move |this| {
                this.comment_target = target.clone();
            }))
        };
        let width = self.active_cell().map(|cell| {
            let label = format!("{} {}px", tr.target_width, cell.width_px);
            target("cmt-target-cell", label.into(), CommentTargetChoice::Cell)
        });
        let link = screen.outgoing.first().map(|edge| {
            let to = &edge.to_path;
            let label = format!("{} → {}", tr.target_transition, route_short_name(to));
            let link = CommentTargetChoice::Transition(to.clone());
            target("cmt-target-transition", label.into(), link)
        });
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(target(
                "cmt-target-screen",
                tr.target_screen.into(),
                CommentTargetChoice::Screen,
            ))
            .children(width)
            .children(link)
    }

    pub(super) fn comment_composer(&self, cx: &mut Context<Self>) -> Div {
        let post = Button::new("post-comment")
            .label(i18n::strings(self.lang).post)
            .primary()
            .on_click(cx.listener(|this, _, window, cx| this.post_comment(window, cx)));
        row()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.comment_input)),
            )
            .child(post)
    }

    pub(super) fn comment_list(&self, comments: &[&CommentItem], cx: &mut Context<Self>) -> Div {
        let list = column().gap_2();
        if comments.is_empty() {
            let text = i18n::strings(self.lang).no_comments;
            return list.child(small(text, self.pal().muted_foreground));
        }
        let comments = comments.iter().enumerate();
        list.children(comments.map(|(idx, comment)| self.comment_box(idx, comment, cx)))
    }

    fn comment_box(
        &self,
        idx: usize,
        comment: &CommentItem,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let id = comment.id.clone();
        let (status, toggle) = if comment.status == "open" {
            (tr.comment_open, tr.resolve)
        } else {
            (tr.comment_resolved, tr.reopen)
        };
        let state = format!("{} · {status}", comment.target_label);
        let toggle = Button::new(format!("toggle-comment-{idx}"))
            .label(toggle)
            .outline()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_comment(&id, cx)));
        column()
            .id(format!("desktop-comment-{idx}"))
            .p_2()
            .rounded_md()
            .glass(&p)
            .gap_1()
            .child(
                row()
                    .justify_between()
                    .gap_2()
                    .child(short(state, p.muted_foreground))
                    .child(toggle.flex_shrink_0()),
            )
            .child(small(comment.body.clone(), p.foreground))
            .child(small(comment.author.clone(), p.muted_foreground))
    }
}
