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
        for (card, model) in self.cards.iter_mut().zip(&mut next) {
            if !card.variants.is_empty() || !model.variants.is_empty() {
                card.select_state(0);
            }
            std::mem::swap(&mut card.variants, &mut model.variants);
            std::mem::swap(&mut card.images, &mut model.images);
            std::mem::swap(&mut card.metadata, &mut model.metadata);
            std::mem::swap(&mut card.component, &mut model.component);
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
