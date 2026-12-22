//! The review comments of a screen.

use super::Palette;
use crate::viewer::{
    Action, Viewer,
    evidence::{CommentStatus, ReviewComment},
};
use gpui::{prelude::*, *};

impl Viewer {
    pub(super) fn comments_body(&self, cx: &mut Context<Self>, i: usize) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let mut body = div()
            .id(("comments-panel", i))
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .overflow_y_scroll();

        if self.archive.comments.is_empty() {
            return body
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child("No review comments"),
                )
                .child(div().text_size(px(13.)).text_color(rgb(p.secondary)).child(
                    if self.writable_comments() {
                        "Add the first comment for this screen with the comment box below."
                    } else {
                        "This archive has no comments.json review threads."
                    },
                ));
        }

        let open = self.archive.comments.open_count();
        let resolved = self.archive.comments.resolved_count();
        body = body.child(
            div()
                .p(px(10.))
                .rounded(px(6.))
                .bg(rgb(p.muted))
                .text_size(px(12.))
                .child(format!("{open} open · {resolved} resolved")),
        );

        let screen_comments = self.archive.comments.for_route(&card.route);
        let other_comments: Vec<_> = self
            .archive
            .comments
            .comments
            .iter()
            .filter(|c| !c.matches_route(&card.route))
            .collect();

        if !screen_comments.is_empty() {
            body = body.child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(13.))
                    .child("This screen"),
            );
            for (idx, comment) in screen_comments.iter().enumerate() {
                body = body.child(self.comment(idx, comment, cx));
            }
        }

        if !other_comments.is_empty() {
            body = body.child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(13.))
                    .mt(px(4.))
                    .child("Other screens"),
            );
            for (idx, comment) in other_comments.iter().enumerate() {
                body = body.child(self.comment(1000 + idx, comment, cx));
            }
        }

        body
    }

    fn comment(&self, idx: usize, comment: &ReviewComment, cx: &mut Context<Self>) -> Div {
        let p = Palette::new(self.dark());
        let status_color = match comment.status {
            CommentStatus::Open => p.accent,
            CommentStatus::Resolved => p.added,
        };
        let loc_display = comment.location.display();
        let copy_target = comment
            .location
            .source
            .clone()
            .unwrap_or_else(|| loc_display.clone());
        let is_selected = self.comment_source.as_deref() == Some(copy_target.as_str());
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(13.))
                            .child(comment.author.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(status_color))
                            .child(comment.status.label()),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(p.secondary))
                    .child(loc_display),
            )
            .child(div().text_size(px(13.)).child(comment.body.clone()))
            .child(self.pill(
                ("cmt-loc", idx),
                format!("Copy · {copy_target}"),
                is_selected,
                Action::CopyLocation(copy_target),
                cx,
            ))
    }
}
