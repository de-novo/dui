//! Recover the precise type-only spans that cover another parser's errors.
//! Only the project compiler identifies a type, declaration, or assertion.
use dui_ports::CompilerTextRange;
use serde::Deserialize;
#[cfg(test)]
use serde_json::Value;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    kind: String,
    start: usize,
    end: usize,
    annotation_start: Option<usize>,
    arguments: Option<[usize; 2]>,
}

#[derive(Default)]
pub(super) struct Positions {
    pub bytes: Vec<usize>,
    errors: Vec<(usize, usize)>,
}

impl Positions {
    pub fn new(text: &str, ranges: &[(u32, u32)]) -> Self {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        for (offset, ch) in text.char_indices() {
            bytes.push(offset);
            // The Uint32Array used by the host leaves the interior of a
            // surrogate pair unset. Keep its exact binary search behavior.
            if ch.len_utf16() == 2 {
                bytes.push(0);
            }
        }
        bytes.push(text.len());
        let mut result = Self {
            bytes,
            errors: Vec::new(),
        };
        let errors = ranges
            .iter()
            .map(|&(a, b)| {
                let (a, b) = (result.position(a as f64), result.position(b as f64));
                (a.min(b), a.max(b))
            })
            .collect();
        result.errors = errors;
        result
    }
    pub fn position(&self, byte: f64) -> usize {
        let bytes = &self.bytes;
        let (mut low, mut high) = (0, bytes.len() - 1);
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if bytes[middle] as f64 <= byte {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        low
    }

    fn overlaps(&self, start: usize, end: usize) -> bool {
        self.errors.iter().any(|&(a, b)| {
            if a == b {
                (start..=end).contains(&a)
            } else {
                a < end && b > start
            }
        })
    }

    fn range(&self, text: &str, c: Candidate) -> Option<CompilerTextRange> {
        if c.start >= c.end || !self.overlaps(c.start, c.end) {
            return None;
        }
        let mut start = *self.bytes.get(c.start)?;
        let mut end = *self.bytes.get(c.end)?;
        if let Some(pos) = c.annotation_start {
            if !self.overlaps(pos, c.end) {
                return None;
            }
            start = before(text, start, *self.bytes.get(pos)?, ':')?;
        }
        if let Some([first, last]) = c.arguments {
            start = before(text, start, *self.bytes.get(first)?, '<')?;
            end = after(text, *self.bytes.get(last)?, end, '>')?;
            // Walk only the trivia between the compiler node and the delimiter.
            let open =
                first.checked_sub(text.get(start..self.bytes[first])?.encode_utf16().count())?;
            let close = last + text.get(self.bytes[last]..end)?.encode_utf16().count();
            if !self.overlaps(open, close) {
                return None;
            }
        }
        Some(CompilerTextRange {
            start: start.try_into().ok()?,
            end: end.try_into().ok()?,
            kind: c.kind,
        })
    }
}

// ECMAScript WhiteSpace and LineTerminator include BOM but exclude NEL.
fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

fn before(text: &str, limit: usize, at: usize, token: char) -> Option<usize> {
    let mut prefix = text.get(limit..at)?;
    loop {
        prefix = prefix.trim_end_matches(space);
        if let Some(rest) = prefix.strip_suffix(token) {
            return Some(limit + rest.len());
        }
        prefix = prefix.strip_suffix("*/")?.rsplit_once("/*")?.0;
    }
}

fn after(text: &str, at: usize, limit: usize, token: char) -> Option<usize> {
    let mut suffix = text.get(at..limit)?;
    loop {
        suffix = suffix.trim_start_matches(space);
        if let Some(rest) = suffix.strip_prefix(token) {
            return Some(limit - rest.len());
        }
        suffix = suffix.strip_prefix("/*")?.split_once("*/")?.1;
    }
}

#[cfg(test)]
pub(super) fn recover(value: &Value, errors: &[(u32, u32)]) -> Vec<CompilerTextRange> {
    let Some(text) = value["text"].as_str() else {
        return Vec::new();
    };
    let positions = Positions::new(text, errors);
    let ranges: Vec<_> = value["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| positions.range(text, serde_json::from_value(item.clone()).ok()?))
        .collect();
    merge(ranges)
}
fn merge(mut ranges: Vec<CompilerTextRange>) -> Vec<CompilerTextRange> {
    ranges.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut merged: Vec<CompilerTextRange> = Vec::new();
    for range in ranges {
        if let Some(previous) = merged.last_mut()
            && range.start <= previous.end
        {
            previous.end = previous.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}

use super::{binding::Id, source::Source};
impl Source {
    pub fn type_regions(&self, declaration: bool, errors: &[(u32, u32)]) -> Vec<CompilerTextRange> {
        if errors.is_empty() {
            return Vec::new();
        }
        let positions = Positions::new(&self.text, errors);
        let mut stack: Vec<Id> = self.order.first().copied().into_iter().collect();
        let mut ranges = Vec::new();
        while let Some(i) = stack.pop() {
            let node = &self[i];
            let kind = node.kind.as_str();
            let start = self.start(i);
            let end = self.end(i);
            if !positions.overlaps(start, end) {
                continue;
            }
            let mut add = |start, end, kind: String, annotation_start, arguments| {
                if let Some(r) = positions.range(
                    &self.text,
                    Candidate {
                        start,
                        end,
                        kind,
                        annotation_start,
                        arguments,
                    },
                ) {
                    ranges.push(r);
                }
            };
            if matches!(kind, "TypeAliasDeclaration" | "InterfaceDeclaration")
                || (matches!(kind, "ExportDeclaration" | "ImportEqualsDeclaration")
                    && node.is_type_only)
                || (kind == "ImportDeclaration" && self[node.import_clause].is_type_only)
                || (kind == "ModuleDeclaration" && declaration)
                || node
                    .modifiers
                    .iter()
                    .any(|m| self[*m].kind == "DeclareKeyword")
            {
                add(start, end, kind.into(), None, None);
                continue;
            }
            if matches!(kind, "AsExpression" | "SatisfiesExpression")
                && node.ty != 0
                && node.expression != 0
            {
                add(
                    self.end(node.expression),
                    self.end(node.ty),
                    kind.into(),
                    None,
                    None,
                );
                stack.push(node.expression);
                continue;
            }
            if node.ty != 0 {
                add(
                    start,
                    self.end(node.ty),
                    format!("{kind}.type"),
                    Some(self.start(node.ty)),
                    None,
                );
            }
            for (label, items) in [
                ("typeArguments", &node.type_arguments),
                ("typeParameters", &node.type_parameters),
            ] {
                if let (Some(&first), Some(&last)) = (items.first(), items.last()) {
                    add(
                        start,
                        end,
                        format!("{kind}.{label}"),
                        None,
                        Some([self.start(first), self.end(last)]),
                    );
                }
            }
            stack.extend(
                node.children
                    .iter()
                    .rev()
                    .filter(|&&child| child != node.ty),
            );
        }
        merge(ranges)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn comments_and_ecmascript_spaces_can_surround_types_but_not_intervening_tokens() {
        let text = "한글 < /* x */ T /* y */ > (x: \u{feff}/* : */ T)";
        let pos = |token: &str| {
            text.split_once(token)
                .expect("marker")
                .0
                .encode_utf16()
                .count()
        };
        let param = pos("T /*");
        let annotation = pos("T)");
        let candidates = json!({"text":text,"candidates":[
            {"kind":"params","start":0,"end":text.encode_utf16().count(),"arguments":[param,param+1]},
            {"kind":"annotation","start":pos("x:"),"end":annotation+1,"annotationStart":annotation}
        ]});
        let end = text.len() as u32;
        let spans = recover(&candidates, &[(end, 0)]);
        let slice = |span: &CompilerTextRange| &text[span.start as usize..span.end as usize];
        assert_eq!(spans.len(), 2);
        assert_eq!(slice(&spans[0]), "< /* x */ T /* y */ >");
        assert_eq!(slice(&spans[1]), ": \u{feff}/* : */ T");
        assert!(recover(&candidates, &[(0, 1)]).is_empty());
        assert_eq!(
            recover(&candidates, &[(spans[0].end, spans[0].end)]).len(),
            1
        );
        assert_eq!(before(": x T", 0, 4, ':'), None);
        assert_eq!(after("/* missing >", 0, 12, '>'), None);
        assert_eq!(before(":\u{85}", 0, 3, ':'), None);
    }
}
