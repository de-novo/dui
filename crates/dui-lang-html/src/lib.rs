//! First-party, reusable browserless HTML intake.
//!
//! The public entry points extract a schema-v1 source model from ordinary static HTML without
//! executing scripts, starting a server, or opening a browser. Framework integrations should call
//! this crate instead of duplicating HTML parsing in Next/Vue/Astro adapters.

mod cascade;
mod declared;
mod directory;
mod document;
mod dom;
mod elements;
mod embedded;
mod external_styles;
mod extraction;
mod fonts;
mod inline_style;
mod media_assets;
mod page_styles;
mod paths;
mod scripts;
mod style_evidence;
#[cfg(test)]
mod tests;
mod unknown_sheets;

pub use directory::DirectoryScope;
pub use extraction::{
    Extraction, extract, extract_directory, extract_directory_with_scope, extract_with_assets,
    extract_with_assets_in_root, extract_with_assets_in_root_entries,
};
pub use media_assets::{MediaAsset, shown_image_type};
pub use paths::conventional_entry;
