//! TypeScript-adapter glue for ordered built CSS artifacts.
//!
//! Discovery is framework-independent and lives in `dui-built-css`; this module only combines
//! already discovered artifacts into the adapter's cached syntax-file representation.
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub(crate) use dui_built_css::{BuiltCssInput, discover};
pub(crate) use dui_css::{BuiltCssSegment, remap_location, segment_for};
use dui_css::{StylesheetSource, combine_sources, line_starts};

pub(crate) struct ConcatenatedBuiltCss {
    pub file: Arc<crate::syntax::File>,
    pub segments: Vec<BuiltCssSegment>,
    pub line_maps: Vec<BTreeMap<usize, (u32, u32)>>,
}

fn project_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub(crate) fn concatenate(
    files: &BTreeMap<String, Arc<crate::syntax::File>>,
    input: &BuiltCssInput,
) -> Result<ConcatenatedBuiltCss, String> {
    if let [ordered] = input.files.as_slice() {
        let path = project_path(&ordered.path);
        let file = files
            .get(&path)
            .ok_or_else(|| format!("built CSS file was not loaded: {path}"))?
            .clone();
        let end = file.src.len() as u32;
        let line_map = line_starts(&file.src);
        return Ok(ConcatenatedBuiltCss {
            file,
            segments: vec![BuiltCssSegment {
                path,
                start: 0,
                end,
                order_tied: ordered.order_tied,
                order_group: ordered.order_group,
            }],
            line_maps: vec![line_map],
        });
    }

    let mut loaded = Vec::new();
    for ordered in &input.files {
        let path = project_path(&ordered.path);
        let file = files
            .get(&path)
            .ok_or_else(|| format!("built CSS file was not loaded: {path}"))?
            .clone();
        loaded.push((path, file, ordered));
    }
    let sources: Vec<_> = loaded
        .iter()
        .map(|(path, file, ordered)| StylesheetSource {
            path,
            src: &file.src,
            order_tied: ordered.order_tied,
            order_group: ordered.order_group,
        })
        .collect();
    let combined = combine_sources(&sources)?;
    let mut parser = tree_sitter::Parser::new();
    let mut file = crate::syntax::parse_file("<dui-built-css>.css", combined.src, &mut parser)?;
    file.sha256 = combined.sha256;
    Ok(ConcatenatedBuiltCss {
        file: Arc::new(file),
        segments: combined.segments,
        line_maps: combined.line_maps,
    })
}
