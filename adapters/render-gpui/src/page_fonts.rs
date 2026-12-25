//! A page's own fonts (`@font-face`): which faces the page declares, how they are loaded into
//! the text system, and which of them a piece of text uses (CSS Fonts 4 §4, §5).
//!
//! Layout and painting both shape text through one function of the shared painter, which
//! asks [`resolve::choose`] for each character of a page family. So both read every advance
//! and metric from the same prepared face.

mod aliases;
mod hidden;
pub(crate) mod mono;
mod palettes;
mod plan;
mod registry;
mod resolve;
mod system_font;

pub(crate) use registry::{formula_face, prepared_face, prepared_file};
pub(crate) use resolve::{Choice, Request, choose, is_alias, is_hidden};
pub(crate) use system_font::{untracked as untracked_font, varied as varied_system_font};

use crate::{
    RenderEnv, RenderIssue,
    model_in_turns::{change_in_place, changed_copy},
};
use dui_layout::turns::finish;
use registry::Page;
use serde_json::Value;
use std::{borrow::Cow, rc::Rc, sync::Arc};

/// The page faces of one model, kept alive while a card of the page is drawn. Cards of the
/// same page share them; they are freed with the last of those cards.
#[derive(Clone, Debug, Default)]
pub struct PageFonts {
    page: Option<Rc<Page>>,
    missing_mono: bool,
}

impl PageFonts {
    /// The faces of `model`, from files the viewer provided or, outside the browser, from the
    /// archive directory of `env`.
    pub fn load(model: &Value, env: &RenderEnv) -> Self {
        let directory = env.asset_dir.clone();
        let mut read = |asset: &str| archive_file(directory.as_deref(), asset);
        Self {
            page: registry::page(model, &mut read),
            missing_mono: mono::missing(model),
        }
    }

    /// A family of the page with a face that did not load.
    pub(crate) fn lacks(&self) -> Option<String> {
        if self.missing_mono {
            return Some("monospace".to_owned());
        }
        let families = &self.page.as_ref()?.families;
        let family = families
            .iter()
            .find(|family| family.faces.iter().any(|face| face.file.is_err()))?;
        Some(family.name.clone())
    }

    /// The names of the families of `list` inside the page.
    pub(crate) fn own_names(&self, list: &str) -> String {
        self.page.as_ref().map_or_else(
            || list.to_owned(),
            |page| aliases::list_with_aliases(list, page),
        )
    }

    /// `model` with the page's family names replaced by their aliases.
    pub fn page_model<'a>(&self, model: &'a Value) -> Cow<'a, Value> {
        finish(self.page_model_in_turns(Cow::Borrowed(model)))
    }

    /// The same with rests between the nodes. A model that nobody else needs is not copied.
    pub(crate) async fn page_model_in_turns<'a>(&self, model: Cow<'a, Value>) -> Cow<'a, Value> {
        let Some(page) = &self.page else {
            return model;
        };
        let rename = |part: &mut Value| aliases::rewrite(part, page);
        Cow::Owned(match model {
            Cow::Borrowed(model) => changed_copy(model, aliases::is_whole, &rename).await,
            Cow::Owned(mut model) => {
                change_in_place(&mut model, aliases::is_whole, &rename).await;
                model
            }
        })
    }

    /// One issue for each face that did not load and each rule that takes no part, by family
    /// name, with the reason. Faces a browser would not load either are unresolved; faces it
    /// would load are unrenderable.
    pub fn report(&self) -> Vec<RenderIssue> {
        let fallback = self.missing_mono.then(|| {
            crate::issue(
                "fontFamily",
                dui_layout::font_matching::WEB_MONO,
                "the packaged monospaced face did not load".to_owned(),
                true,
            )
        });
        let Some(page) = &self.page else {
            return fallback.into_iter().collect();
        };
        let faces = page.families.iter().flat_map(|family| {
            family.faces.iter().filter_map(move |face| {
                let failure = face.file.as_ref().err()?;
                let fallback = if family.failed() {
                    "the text uses an installed font of the same name, or else the next family"
                } else {
                    "the family's other faces draw the text"
                };
                Some(crate::issue(
                    "fontFamily",
                    &family.name,
                    format!("the face did not load ({}); {fallback}", failure.reason),
                    failure.gap,
                ))
            })
        });
        let refused = page.refused.iter().map(|refused| {
            crate::issue(
                "fontFamily",
                &refused.family,
                format!("the @font-face rule takes no part: {}", refused.reason),
                refused.gap,
            )
        });
        let unprepared = page.unprepared.borrow().clone().into_iter().map(|(family, reason)| {
            crate::issue(
                "fontFamily",
                &family,
                format!("the face loaded but cannot be drawn ({reason}); the next family draws its text"),
                true,
            )
        });
        let limited = page
            .limited
            .borrow()
            .clone()
            .into_iter()
            .map(|(family, limit)| {
                crate::issue(
                    "fontFamily",
                    &family,
                    format!("the face is drawn, but {limit}"),
                    true,
                )
            });
        faces
            .chain(refused)
            .chain(unprepared)
            .chain(limited)
            .chain(fallback)
            .collect()
    }
}

/// Give the bytes of an archived font file, for a viewer that fetches files itself. The pages
/// that are drawn keep their faces; one that lacked a face is read again with the next card.
pub fn provide_font_file(asset: String, bytes: Arc<[u8]>) {
    if registry::provide(asset, bytes) {
        resolve::forget();
    }
}

/// The archived font files `model` names.
pub fn font_assets(model: &Value) -> Vec<String> {
    registry::assets(model)
}

/// Whether a viewer gave the bytes of `asset`.
pub(crate) fn provided(asset: &str) -> bool {
    registry::provided(asset)
}

/// The bytes of every page face prepared for the text system so far. GPUI keeps a face for
/// the life of the process once it has it.
pub fn registered_font_bytes() -> usize {
    registry::registered_bytes()
}

#[cfg(not(target_family = "wasm"))]
fn archive_file(directory: Option<&std::path::Path>, asset: &str) -> Option<Arc<[u8]>> {
    // An asset name is a file name of the archive, never a path.
    if asset.contains(['/', '\\']) || asset.starts_with('.') {
        return None;
    }
    std::fs::read(directory?.join(asset)).ok().map(Into::into)
}

#[cfg(target_family = "wasm")]
fn archive_file(_: Option<&std::path::Path>, _: &str) -> Option<Arc<[u8]>> {
    None
}
