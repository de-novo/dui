//! Proves which stylesheets a combined stylesheet consists of, byte by byte.

use std::collections::{BTreeMap, BTreeSet};

/// Remove the trailing source-map comment emitted with a built stylesheet. Concatenated build
/// output omits the constituents' map comments and replaces them with one comment for the combined
/// artifact, so this normalization is required before byte containment can be used as evidence.
pub(crate) fn without_source_map_comment(bytes: &[u8]) -> &[u8] {
    let trimmed_len = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map(|index| index + 1)
        .unwrap_or(0);
    let trimmed = &bytes[..trimmed_len];
    const MARKER: &[u8] = b"/*# sourceMappingURL=";
    if trimmed.ends_with(b"*/")
        && trimmed.len() >= MARKER.len() + 2
        && trimmed
            .windows(MARKER.len())
            .rposition(|window| window == MARKER)
            .is_some_and(|start| start + MARKER.len() <= trimmed.len())
    {
        let start = trimmed
            .windows(MARKER.len())
            .rposition(|window| window == MARKER)
            .unwrap_or(trimmed.len());
        return &trimmed[..start];
    }
    bytes
}

/// Exact byte concatenation in build output is order evidence. When one artifact is tiled exactly
/// by two or more smaller artifacts, keep the smaller artifacts and use their positions inside the
/// combined artifact as the cascade order. The combined artifact itself is redundant output: using
/// both it and its constituents would count the same rules twice.
pub(crate) fn concatenation_proof(contents: &[Vec<u8>]) -> BTreeMap<usize, Vec<usize>> {
    let mut chains = BTreeMap::new();
    for (combined_index, combined) in contents.iter().enumerate() {
        if combined.is_empty() {
            continue;
        }
        let mut offset = 0usize;
        let mut chain = Vec::new();
        while offset < combined.len() {
            let mut found = None;
            for (index, part) in contents.iter().enumerate() {
                if index == combined_index
                    || part.is_empty()
                    || part.len() > combined.len() - offset
                {
                    continue;
                }
                if combined[offset..].starts_with(part)
                    && found.is_none_or(|(_, len)| part.len() > len)
                {
                    found = Some((index, part.len()));
                }
            }
            let Some((index, len)) = found else {
                break;
            };
            chain.push(index);
            offset += len;
        }
        let unique = chain.iter().copied().collect::<BTreeSet<_>>().len();
        if offset == combined.len() && chain.len() >= 2 && unique == chain.len() {
            chains.insert(combined_index, chain);
        }
    }
    chains
}

// A successful tiling strictly decreases artifact size at each step.
pub(crate) fn expand_artifact(
    index: usize,
    chains: &BTreeMap<usize, Vec<usize>>,
    out: &mut Vec<usize>,
) {
    let mut pending = vec![index];
    while let Some(current) = pending.pop() {
        if let Some(parts) = chains.get(&current) {
            pending.extend(parts.iter().rev());
        } else {
            out.push(current);
        }
    }
}
