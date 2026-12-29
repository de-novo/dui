//! Compares the pictures dui paints of platform controls with the pictures that the platform's
//! own toolkit draws of the same controls in a reference host.
//!
//! A pixel differs when its color is more than `--color` (24) outside the range of the pixels
//! next to it in the other picture. Pixels inside the rect where the toolkit puts a text count
//! apart: the two sides rasterize glyphs with their own antialiasing. What no rasterizer makes
//! counts all the same (`extents`): a box behind the text that ends elsewhere or has another
//! color, and a text whose ink is over a point wider or narrower. A case is equal with at most
//! `--pixels` (8) other pixels, near with at most `--near` percent (2) of the control's area, and
//! different otherwise. `rules` make that worse, never better.
//!
//! A text must be there on both sides (`texts`), in the same color and with the host's words
//! (`words`), or its shapes where the host says none and both sides draw the same faces
//! (`shifts`). The shift of a text that stands elsewhere is reported and changes no verdict.
//!
//! The color limit hides an edge fainter than it, such as a field's border. So every color the
//! host measured at a point and that differs from the window by less than the limit is checked
//! apart: our picture must have it at that point within 3.
//!
//! The pictures have one pixel for a point, except those of Android: it rounds the sizes of its
//! views to whole pixels, and no device of today has one pixel for a dp, so it is compared at 2x.
//! `--scale` compares at another scale the host drew: Catalyst shrinks its glass from two pixels.
mod args;
mod compare;
mod content;
mod draw;
mod extents;
mod heights;
mod hosts;
pub mod json;
mod model;
mod native;
mod order;
mod pixels;
mod proofs;
mod record;
mod rules;
mod run;
mod shifts;
mod solids;
mod styles;
#[cfg(test)]
mod tests;
mod texts;
mod values;
mod words;

use super::Result;
use std::{ffi::OsString, path::Path, process::ExitCode};

pub use args::USAGE;

pub fn run(repo: &Path, args: &[OsString]) -> Result<ExitCode> {
    let options = args::parse(args)?;
    let native = native::Native::new(repo);
    let is_current = run::Run::new(repo, &options, &native)?.run()?;
    Ok(if is_current {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
