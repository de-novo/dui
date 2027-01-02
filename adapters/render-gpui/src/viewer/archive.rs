//! The screens of a run as cards that a reviewer can switch between states and viewports.
//!
//! `reading` and `run` make the cards, `declared_states`, `states` and `viewports` add what they can
//! show, and `card` lays out the one that is selected with the help of `projection`.

mod card;
mod controls;
mod declared_states;
mod executed_models;
mod expressions;
mod followed;
mod frames;
mod kept_model;
mod mock_values;
mod mocked;
mod node_facts;
mod overlay;
mod page_errors;
mod projection;
mod reading;
mod replay;
pub(super) use replay::Replay;
mod reports;
mod run;
mod source_inputs;
mod states;
#[cfg(test)]
pub(super) mod test_support;
mod unread;
mod viewports;

use super::evidence::{CommentList, DiffReport};
pub use card::{Card, Frame, location};
pub use controls::{Choice, ChoiceKind, DeclaredOverlay, ListControl};
pub use executed_models::StateRequest;
use executed_models::ViewportCard;
pub(super) use followed::REMOVED;
use frames::Frames;
pub use frames::{Drawing, Surface};
pub(super) use frames::{NO_ROOM, UNREAD, WAITING};
pub use mocked::{DataMark, MockedData};
use serde_json::Value;
pub use source_inputs::{SourceInputTruncation, SourceInputs};
use std::collections::{BTreeMap, BTreeSet};
use unread::Unread;
pub use unread::{Reader, Reading};

type ViewportSize = (u32, u32);

#[derive(Default)]
pub struct Archive {
    pub(super) replay: Option<Replay>,
    pub(super) active_viewport: Option<ViewportSize>,
    other_viewports: BTreeMap<ViewportSize, Vec<ViewportCard>>,
    pub(super) deferred: BTreeSet<ViewportSize>,
    pub cards: Vec<Card>,
    pub edges: Vec<(usize, usize)>,
    pub present_edges: Vec<(usize, usize)>,
    pub diff: Option<DiffReport>,
    pub comments: CommentList,
    pub source_inputs_truncation: Option<SourceInputTruncation>,
    /// Why `dui map` could not run the router of the project.
    pub(super) routes_failed: Option<String>,
    /// The settings of the app that `dui map` did not read and that can change its routes.
    pub(super) settings_unread: Option<String>,
    /// The device pixels in a CSS pixel that all cards were last laid out for.
    device_scale: f32,
    frames: Frames,
    followed: followed::Followed,
    reports: reports::Reports,
    unread: Unread,
    local_build: bool,
    /// Keep the saved model while a local execution is shown. A new state
    /// or viewport starts from that preview, never from the previous result.
    previews: BTreeMap<usize, Card>,
}

impl Archive {
    pub async fn load_images(&mut self, mut read: impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>) {
        let mut cache = Self::load_fonts(self.font_files(), &mut read).await;
        for card in &mut self.cards {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
        for card in self.other_viewports.values_mut().flatten() {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
    }

    // The fonts come first: without its picture an image leaves a gap, and without its
    // font every line of a page is another one. All files share one budget.
    async fn load_fonts(
        (files, mono): (BTreeSet<(String, String)>, bool),
        read: &mut impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>,
    ) -> super::images::Cache {
        let mut cache = super::images::Cache::default();
        if mono {
            crate::page_fonts::mono::load(read).await;
        }
        super::page_font_files::load(&files, &mut cache, read).await;
        cache
    }

    /// The font files that the cards' models and the documents inside their frames name, each
    /// with the place of its model. Most cards share a model, and one without a model has none.
    fn font_files(&self) -> (BTreeSet<(String, String)>, bool) {
        let own = self.cards.iter().map(|card| {
            (
                card.metadata.as_ref(),
                card.images.base.as_str(),
                card.component.as_ref(),
            )
        });
        let others = self.other_viewports.values().flatten().map(|card| {
            (
                card.metadata.as_ref(),
                card.images.base.as_str(),
                card.component.as_ref(),
            )
        });
        Self::fonts_for(own.chain(others))
    }

    fn fonts_for<'a>(
        cards: impl Iterator<Item = (&'a Value, &'a str, &'a Value)>,
    ) -> (BTreeSet<(String, String)>, bool) {
        use crate::page_fonts::mono;
        let check_mono = crate::installed_fonts::web_fonts() && !mono::loaded();
        let mut needs_mono = false;
        let mut read = BTreeSet::new();
        let mut files = BTreeSet::new();
        for (metadata, base, component) in cards {
            let mut models = super::images::embedded_documents(&component["root"]);
            if read.insert((std::ptr::from_ref(metadata), base)) {
                models.push(metadata);
            }
            // A card carries its component outside the shared page metadata.
            // Both can contain declarations for another theme or viewport.
            if check_mono && !needs_mono {
                needs_mono =
                    mono::needed(component) || models.iter().any(|model| mono::needed(model));
            }
            let names = (models.into_iter()).flat_map(crate::page_fonts::font_assets);
            files.extend(names.map(|name| (base.to_owned(), name)));
        }
        (files, needs_mono)
    }

    fn link_declared_overlays(&mut self) {
        let mut overlay_pairs: Vec<(usize, usize)> = self.present_edges.clone();
        for (idx, card) in self.cards.iter().enumerate() {
            if let Some((parent_route, _)) = card.route.split_once("#overlay:")
                && let Some(parent_idx) = self.cards.iter().position(|c| c.route == parent_route)
                && !overlay_pairs.contains(&(parent_idx, idx))
            {
                overlay_pairs.push((parent_idx, idx));
            }
        }
        for (from, to) in overlay_pairs {
            let target = &self.cards[to];
            let linked = |overlay: &DeclaredOverlay| overlay.id == target.id;
            if from == to
                || !target.has_model()
                || !self.cards[from].has_model()
                || self.cards[from].overlays.iter().any(linked)
            {
                continue;
            }
            let Ok(component) = target.opened_component() else {
                continue;
            };
            let overlay = DeclaredOverlay {
                id: target.id.clone(),
                name: target.name.clone(),
                route: target.route.clone(),
                component,
            };
            self.cards[from].overlays.push(overlay);
        }
    }

    /// The screens that the application left for another screen of the map, with that screen.
    pub(super) fn ends(&self) -> Vec<(usize, usize)> {
        let at = |route: &str| self.cards.iter().position(|card| card.route == route);
        let ends = self.cards.iter().enumerate();
        ends.filter_map(|(from, card)| Some((from, at(card.ends_at()?)?)))
            .collect()
    }

    /// Draws the one screen `id` as `executed` has it; the position of its card.
    pub(super) fn replace_picture(&mut self, id: &str, executed: Self) -> Result<usize, String> {
        let picture = executed
            .cards
            .into_iter()
            .find(|card| card.id == id)
            .ok_or_else(|| format!("No picture of {id}"))?;
        let index = self
            .cards
            .iter()
            .position(|card| card.id == id)
            .ok_or_else(|| format!("No screen {id}"))?;
        self.frames.drop_begun(index);
        if self.local_build {
            self.previews.entry(index).or_insert_with(|| {
                let mut saved = self.cards[index].clone();
                saved.wait(WAITING);
                saved
            });
        }
        self.cards[index].replace_picture(picture);
        // Retain the saved input controls, even when the executed DOM no
        // longer contains the declarations that the controls came from.
        if let Some(saved) = self.previews.get(&index) {
            self.cards[index].choices.clone_from(&saved.choices);
            self.cards[index].lists.clone_from(&saved.lists);
        }
        Ok(index)
    }

    pub(super) fn restore_preview(&mut self, index: usize) {
        if let Some(mut saved) = self.previews.remove(&index) {
            self.frames.drop_begun(index);
            // A lazily loaded variant can arrive after the first picture.
            saved.variants = std::mem::take(&mut self.cards[index].variants);
            self.cards[index] = saved;
        }
    }

    pub(super) fn restore_previews(&mut self) {
        self.unread.reset_presented();
        while let Some(&index) = self.previews.keys().next() {
            self.restore_preview(index);
        }
    }

    pub fn attach_diff(&mut self, diff: DiffReport) {
        self.diff = Some(diff);
    }

    pub fn attach_comments(&mut self, comments: CommentList) {
        self.comments = comments;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::rc::Rc;

    #[test]
    fn the_fonts_of_every_card_are_read_also_behind_a_card_without_a_model() {
        let card = |name: &str| {
            let text = || name.to_owned();
            Card::undrawn(text(), text(), text(), None, text())
        };
        let model = |asset: &str| {
            json!({"documentStyle": {"fontFaces": [{
                "family": "Brand",
                "screenEvidence": {"status": "applies"},
                "sources": [{"kind": "asset", "asset": asset}],
            }]}})
        };
        let mut inside = model("asset-inside.woff2");
        inside["components"] = json!([{"root": {"kind": "element", "tag": "p"}}]);
        let frame = json!({"kind": "element", "tag": "iframe", "embeddedDocument": inside});
        let mut drawn = card("drawn");
        drawn.metadata = Rc::new(model("asset-page.woff2"));
        drawn.component =
            Rc::new(json!({"root": {"kind": "element", "tag": "div", "children": [frame]}}));
        let archive = Archive {
            cards: vec![card("undrawn"), drawn],
            ..Archive::default()
        };
        let names: Vec<String> = (archive.font_files().0.into_iter())
            .map(|(_, name)| name)
            .collect();
        assert_eq!(names, ["asset-inside.woff2", "asset-page.woff2"]);
    }

    #[test]
    fn web_mono_is_ready_before_layout_and_does_not_load_for_other_screens() {
        use crate::page_fonts::mono;
        use dui_layout::font_matching::WEB_MONO_FILE;
        crate::installed_fonts::WEB_TEST.set(true);
        let mut archive = Archive::default();
        let mut card = Card::undrawn("a".into(), "a".into(), "a".into(), None, "a".into());
        card.component = Rc::new(json!({"root":{"kind":"element","tag":"div","style":[]}}));
        archive.cards.push(card);
        gpui::block_on(archive.load_images(async |name, _| panic!("unexpected {name}")));
        assert!(!mono::loaded());
        archive.cards[0].component = Rc::new(json!({"root":{"kind":"element","tag":"pre","style":[
            {"property":"fontFamily","value":{"kind":"keyword","value":"ui-monospace, Menlo, monospace"}}
        ]}}));
        gpui::block_on(archive.load_images(async |name, _| {
            assert_eq!(name, WEB_MONO_FILE);
            Some(include_bytes!("../../fonts/RobotoMono.ttf").to_vec())
        }));
        assert!(mono::loaded());
        gpui::block_on(archive.load_images(async |name, _| panic!("unexpected {name}")));
        crate::installed_fonts::WEB_TEST.set(false);
    }
}
