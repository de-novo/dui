//! Ordered multi-stylesheet combining and source-range remapping.
//!
//! Input order is evidence supplied by the adapter. The combiner never reads files and never
//! guesses order between tied artifacts: order metadata is preserved for the cascade consumer.
use crate::cascade::CascadeTable;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct StylesheetSource<'a> {
    pub path: &'a str,
    pub src: &'a str,
    pub order_tied: bool,
    pub order_group: u32,
}

#[derive(Clone, Debug)]
pub struct BuiltCssSegment {
    pub path: String,
    pub start: u32,
    pub end: u32,
    pub order_tied: bool,
    pub order_group: u32,
}

pub struct CombinedCssSource {
    pub src: String,
    pub sha256: String,
    pub segments: Vec<BuiltCssSegment>,
    pub line_maps: Vec<BTreeMap<usize, (u32, u32)>>,
}

pub fn combine_sources(sources: &[StylesheetSource<'_>]) -> Result<CombinedCssSource, String> {
    if sources.is_empty() {
        return Err("built CSS input is empty".into());
    }
    let mut src = String::new();
    let mut segments = Vec::new();
    let mut line_maps = Vec::new();
    let multiple = sources.len() > 1;
    for source in sources {
        let start = src.len();
        src.push_str(source.src);
        let end = src.len();
        if multiple {
            src.push('\n');
        }
        line_maps.push(line_starts(source.src));
        segments.push(BuiltCssSegment {
            path: source.path.into(),
            start: start as u32,
            end: end as u32,
            order_tied: source.order_tied,
            order_group: source.order_group,
        });
    }
    let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
    Ok(CombinedCssSource {
        src,
        sha256,
        segments,
        line_maps,
    })
}

pub fn segment_for(segments: &[BuiltCssSegment], byte: u32) -> Option<usize> {
    segments
        .iter()
        .position(|segment| byte >= segment.start && byte < segment.end)
}

pub fn remap_location(
    segments: &[BuiltCssSegment],
    location: &mut m::Location,
    sources: &[BTreeMap<usize, (u32, u32)>],
) {
    let Some(index) = segment_for(segments, location.start) else {
        return;
    };
    let segment = &segments[index];
    let start = location.start.saturating_sub(segment.start);
    let end = location.end.saturating_sub(segment.start);
    let (line, column) = sources[index]
        .range(..=start as usize)
        .next_back()
        .map(|(_, position)| *position)
        .unwrap_or((1, 1));
    location.file = segment.path.clone();
    location.start = start;
    location.end = end;
    location.line = line;
    location.column = column;
}

/// Finish a cascade table parsed from concatenated stylesheet artifacts.
///
/// Tied artifacts have no proven intra-group order. Every rule first seen in such a group therefore
/// receives the group's first source order, while declaration locations are remapped back to the
/// artifact that supplied them. This preserves the conservative ordering evidence without deciding
/// a winner that the input cannot prove.
pub fn finish_concatenated_cascade(
    cascade: &mut CascadeTable,
    segments: &[BuiltCssSegment],
    line_maps: &[BTreeMap<usize, (u32, u32)>],
) {
    let remap = |location: &mut m::Location| {
        remap_location(segments, location, line_maps);
    };
    let groups: Vec<Option<(bool, u32)>> = cascade
        .model
        .rules
        .iter()
        .map(|rule| {
            rule.declarations
                .first()
                .and_then(|declaration| segment_for(segments, declaration.from.location.start))
                .map(|index| {
                    let segment = &segments[index];
                    (segment.order_tied, segment.order_group)
                })
        })
        .collect();
    let mut tied_first = BTreeMap::new();
    for (index, group) in groups.iter().enumerate() {
        if let Some((true, order_group)) = group {
            let order = cascade.model.rules[index].source_order;
            tied_first
                .entry(*order_group)
                .or_insert_with(Vec::new)
                .push(order);
        }
    }
    let tied_order: BTreeMap<u32, u32> = tied_first
        .into_iter()
        .map(|(group, orders)| (group, orders.into_iter().min().unwrap_or_default()))
        .collect();
    for (index, rule) in cascade.model.rules.iter_mut().enumerate() {
        if let Some((true, order_group)) = groups.get(index).copied().flatten() {
            rule.source_order = tied_order
                .get(&order_group)
                .copied()
                .unwrap_or(rule.source_order);
        }
        for declaration in &mut rule.declarations {
            remap(&mut declaration.from.location);
        }
    }
    for registration in &mut cascade.model.registered_properties {
        remap(&mut registration.location);
    }
    let keyframes_groups: Vec<Option<(bool, u32)>> = cascade
        .model
        .keyframes
        .iter()
        .map(|keyframes| {
            segment_for(segments, keyframes.location.start).map(|index| {
                let segment = &segments[index];
                (segment.order_tied, segment.order_group)
            })
        })
        .collect();
    let mut keyframes_tied_first = BTreeMap::new();
    for (index, group) in keyframes_groups.iter().enumerate() {
        if let Some((true, order_group)) = group {
            keyframes_tied_first
                .entry(*order_group)
                .or_insert_with(Vec::new)
                .push(cascade.model.keyframes[index].source_order);
        }
    }
    let keyframes_tied_order: BTreeMap<u32, u32> = keyframes_tied_first
        .into_iter()
        .map(|(group, orders)| (group, orders.into_iter().min().unwrap_or_default()))
        .collect();
    for (index, keyframes) in cascade.model.keyframes.iter_mut().enumerate() {
        if let Some((true, order_group)) = keyframes_groups.get(index).copied().flatten() {
            keyframes.source_order = keyframes_tied_order
                .get(&order_group)
                .copied()
                .unwrap_or(keyframes.source_order);
        }
        remap(&mut keyframes.location);
        for declaration in keyframes
            .frames
            .iter_mut()
            .flat_map(|frame| &mut frame.declarations)
        {
            remap(&mut declaration.from.location);
        }
    }
    let mut ids = BTreeMap::new();
    for ((file, start, end), rule_ids) in std::mem::take(&mut cascade.ids) {
        let mut location = m::Location {
            file,
            line: 1,
            column: 1,
            start,
            end,
        };
        remap(&mut location);
        ids.entry((location.file, location.start, location.end))
            .or_insert_with(Vec::new)
            .extend(rule_ids);
    }
    cascade.ids = ids;
}

pub fn line_starts(src: &str) -> BTreeMap<usize, (u32, u32)> {
    // Maps a byte offset to its one-based line and column. Column is Unicode characters,
    // matching the adapters' source locations.
    let mut out = BTreeMap::new();
    let mut line = 1u32;
    let mut column = 1u32;
    for (byte, ch) in src.char_indices() {
        out.insert(byte, (line, column));
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    out.insert(src.len(), (line, column));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_file_combining_preserves_segment_order_evidence() {
        let combined = combine_sources(&[
            StylesheetSource {
                path: "a.css",
                src: ".a{color:red}",
                order_tied: false,
                order_group: 0,
            },
            StylesheetSource {
                path: "b.css",
                src: ".b{color:blue}",
                order_tied: true,
                order_group: 1,
            },
        ])
        .expect("combine");
        assert_eq!(combined.src, ".a{color:red}\n.b{color:blue}\n");
        assert_eq!(combined.segments.len(), 2);
        assert_eq!(combined.segments[1].start, 14);
        assert!(combined.segments[1].order_tied);
    }

    #[test]
    fn remapping_restores_file_line_and_byte_locations() {
        let combined = combine_sources(&[
            StylesheetSource {
                path: "a.css",
                src: ".a{color:red}\n",
                order_tied: false,
                order_group: 0,
            },
            StylesheetSource {
                path: "b.css",
                src: ".b{color:blue}\n",
                order_tied: false,
                order_group: 1,
            },
        ])
        .expect("combine");
        let mut location = m::Location {
            file: "<dui-built-css>.css".into(),
            line: 1,
            column: 1,
            start: 18,
            end: 24,
        };
        remap_location(&combined.segments, &mut location, &combined.line_maps);
        assert_eq!(location.file, "b.css");
        assert_eq!(location.start, 3);
        assert_eq!(location.end, 9);
        assert_eq!((location.line, location.column), (1, 4));
    }

    #[test]
    fn keyframe_declarations_are_remapped_to_their_sheet() {
        let combined = combine_sources(&[
            StylesheetSource {
                path: "a.css",
                src: ".a{color:red}\n",
                order_tied: false,
                order_group: 0,
            },
            StylesheetSource {
                path: "b.css",
                src: "@keyframes fade{to{opacity:.5}}\n",
                order_tied: false,
                order_group: 1,
            },
        ])
        .expect("combine");
        let file =
            crate::StylesheetFile::parse("<dui-runtime-css>.css", combined.src).expect("parse");
        let starts: Vec<u32> = combined.segments.iter().map(|s| s.start).collect();
        let mut parsed = crate::parse_concatenated_file(&file, &starts);
        finish_concatenated_cascade(&mut parsed, &combined.segments, &combined.line_maps);
        let keyframes = &parsed.model.keyframes[0];
        let declaration = &keyframes.frames[0].declarations[0];
        assert_eq!(keyframes.location.file, "b.css");
        assert_eq!(declaration.from.location.file, "b.css");
        assert_eq!(declaration.from.location.start, 19);
    }
}
