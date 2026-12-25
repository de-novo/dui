//! The screens as the developer's running server has them: what a viewer asks `dui open` for, and
//! how the answers take the place of the archived pictures. The map viewer and the desktop app
//! follow the server through here.

mod follow;
mod screens;

pub use follow::{LiveSource, LiveView, follow};
pub use screens::{LiveNotice, LiveScreens};

use super::{Archive, ProjectEntry, Viewer, archive::Card};
use gpui::{Context, Window};
use serde_json::Value;

/// The run whose changes a viewer shows, and the screen that it shows most of all.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveQuery {
    pub entry: ProjectEntry,
    pub viewport: (u32, u32),
    pub screen: String,
}

/// What the server said about a screen.
pub struct LiveAnswer<Picture> {
    pub screen: String,
    pub condition: LiveCondition,
    /// A new picture or why it cannot be read, with its number and how long its steps took.
    pub picture: Option<(u64, Result<Picture, String>, Value)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum LiveCondition {
    #[default]
    Loading,
    Current,
    /// The picture is what the server has, but the server is silent about a saved file.
    Silent(String),
    /// The shown picture is not what the source says, and why.
    Failed(String),
    /// Nothing runs the app, and its sources or its build are newer than the picture.
    Unbuilt(String),
}

impl LiveCondition {
    pub fn parse(answer: &Value) -> Option<Self> {
        let reason = || answer["reason"].as_str().unwrap_or("unknown").to_owned();
        match answer["condition"].as_str()? {
            "loading" => Some(Self::Loading),
            "current" => Some(Self::Current),
            "silent" => Some(Self::Silent(reason())),
            "failed" => Some(Self::Failed(reason())),
            "unbuilt" => Some(Self::Unbuilt(reason())),
            _ => None,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Current => "current",
            Self::Silent(_) => "silent",
            Self::Failed(_) => "failed",
            Self::Unbuilt(_) => "unbuilt",
        }
    }
}

impl LiveView for Viewer {
    type Picture = Archive;

    /// The selected screen, or the first one of the map, of a run that follows a server.
    fn live_query(&self) -> Option<LiveQuery> {
        let entry = &self.projects[self.active_project].entry;
        if !entry.follows_server || self.loading_project.is_some() {
            return None;
        }
        let index = self.selected.or_else(|| self.visible.first().copied())?;
        Some(LiveQuery {
            entry: entry.clone(),
            viewport: (self.env.width as u32, self.env.height as u32),
            screen: self.archive.cards.get(index)?.id().to_owned(),
        })
    }

    /// The map, its selection and its place stay as they are.
    fn apply_live(
        &mut self,
        answer: LiveAnswer<Archive>,
        now_ms: fn() -> f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Self {
            live, archive, env, ..
        } = self;
        live.take(answer, now_ms, |screen, picture| {
            archive.draw_anew(screen, picture, env, &(&*window).into())
        });
        cx.notify();
    }
}

impl Viewer {
    pub(super) fn live_notice(&self, card: &Card) -> Vec<String> {
        let Some(notice) = self.live.notice(card.id()) else {
            return Vec::new();
        };
        let reason = notice.reason().iter().cloned();
        std::iter::once(notice.title().to_owned())
            .chain(reason)
            .collect()
    }

    /// What the page of `card` asked the running server for, beside its own files.
    pub(super) fn live_requests(&self, card: &Card) -> Vec<String> {
        self.live.requests(card.id())
    }

    /// Why a part of the picture may be off: the scripts of the page went by another size.
    pub(super) fn live_doubt(&self, card: &Card) -> Option<String> {
        let refuted = self.live.refuted_size(card.id())?;
        Some(format!("Unverified · {refuted}"))
    }

    pub(super) fn live_report(&self) -> Value {
        self.live.report()
    }
}
