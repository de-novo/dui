//! Keeps one set of models for each viewport a run was expanded at, and switches between them.

use super::{Archive, ViewportSize, WAITING, executed_models::ViewportCard};
use crate::RenderEnv;
use std::collections::BTreeMap;

impl Archive {
    pub(in crate::viewer) fn add_viewport(
        &mut self,
        size: ViewportSize,
        variant: Option<Self>,
    ) -> Result<(), String> {
        let Some(variant) = variant else {
            if self.active_viewport.replace(size).is_some() {
                return Err("Duplicate primary viewport".into());
            }
            return Ok(());
        };
        let added = (0..self.cards.len()).filter(|card| self.is_added(*card));
        if variant.cards.len() + added.count() != self.cards.len() {
            return Err("Viewport screen count mismatch".into());
        }
        let mut by_id: BTreeMap<_, _> = variant
            .cards
            .into_iter()
            .map(|card| (card.id.clone(), card))
            .collect();
        let mut models = Vec::with_capacity(self.cards.len());
        for (index, card) in self.cards.iter().enumerate() {
            if self.is_added(index) {
                models.push(ViewportCard::default());
                continue;
            }
            let other = by_id
                .remove(&card.id)
                .ok_or_else(|| format!("Missing viewport screen {}", card.id))?;
            if self.followed.retired(index) {
                models.push(ViewportCard::default());
                continue;
            }
            if (variant.active_viewport.is_some() && other.route != card.route)
                || other.component["id"] != card.component["id"]
                || other.slot_ids != card.slot_ids
            {
                return Err(format!("Viewport component mismatch for {}", card.id));
            }
            models.push(ViewportCard {
                variants: other.variants,
                metadata: other.metadata,
                images: other.images,
                component: other.component,
                links: other.links,
                kept: other.kept,
            });
        }
        self.other_viewports.insert(size, models);
        Ok(())
    }

    pub(in crate::viewer) fn select_viewport(&mut self, env: &RenderEnv) -> Result<(), String> {
        let Some(active) = self.active_viewport else {
            return Ok(());
        };
        let size = (env.width as u32, env.height as u32);
        if size.0 as f32 != env.width || size.1 as f32 != env.height {
            return Err("No expansion for fractional viewport".into());
        }
        if size == active {
            return Ok(());
        }
        let mut next = self
            .other_viewports
            .remove(&size)
            .ok_or_else(|| format!("No expansion for {}×{}", size.0, size.1))?;
        // A screen that came later has no model of this size yet.
        next.resize_with(self.cards.len(), ViewportCard::default);
        for (index, (card, model)) in self.cards.iter_mut().zip(&mut next).enumerate() {
            if self.followed.is_gone(index) {
                continue;
            }
            if !card.variants.is_empty() || !model.variants.is_empty() {
                card.select_state(0);
            }
            std::mem::swap(&mut card.variants, &mut model.variants);
            std::mem::swap(&mut card.images, &mut model.images);
            std::mem::swap(&mut card.metadata, &mut model.metadata);
            std::mem::swap(&mut card.component, &mut model.component);
            std::mem::swap(&mut card.links, &mut model.links);
            std::mem::swap(&mut card.kept, &mut model.kept);
            card.overlays.clear();
            if !card.has_model() && card.frame.is_ok() {
                card.wait(WAITING);
            }
        }
        self.link_declared_overlays();
        self.other_viewports.insert(active, next);
        self.active_viewport = Some(size);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cached_and_delayed_viewports_cannot_restore_a_removed_picture() {
        for (delayed, returned) in [(false, false), (true, false), (true, true)] {
            let model =
                || Archive::read(include_str!("../../../fixtures/basic.json")).expect("model");
            let mut archive = model();
            archive.add_viewport((390, 844), None).expect("phone");
            let add_desktop = |archive: &mut Archive| {
                archive
                    .add_viewport((1440, 920), Some(model()))
                    .expect("desktop");
            };
            if !delayed {
                add_desktop(&mut archive);
            }
            let id = archive.cards[0].id().to_owned();
            let gone = json!({"nodes":[],"edges":[],"gone":[id]});
            archive.follow_map(&gone, Some(0)).expect("removed");
            if returned {
                let back = json!({"nodes":[{"kind":"screen","id":id,"label":"/back"}],"edges":[]});
                archive.follow_map(&back, Some(0)).expect("returned");
            }
            if delayed {
                add_desktop(&mut archive);
            }
            for (width, height) in [(1440., 920.), (390., 844.)] {
                archive
                    .select_viewport(&RenderEnv {
                        width,
                        height,
                        ..RenderEnv::default()
                    })
                    .expect("switch");
                let card = &archive.cards[0];
                assert_eq!(card.id(), id);
                assert_eq!(
                    card.frame.as_ref().err().map(String::as_str),
                    Some(if returned {
                        WAITING
                    } else {
                        super::super::REMOVED
                    })
                );
                assert!(!card.has_model() && !card.waits);
            }
        }
    }
}
