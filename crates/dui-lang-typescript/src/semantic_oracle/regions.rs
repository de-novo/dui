//! Recover the precise type-only spans that cover another parser's errors.
//! Only the project compiler identifies a type, declaration, or assertion.
use dui_ports::CompilerTextRange;
use serde::Deserialize;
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

struct Positions {
    bytes: Vec<usize>,
    errors: Vec<(usize, usize)>,
}

impl Positions {
    fn new(text: &str, ranges: &[(u32, u32)]) -> Self {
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
        let position = |byte: u32| {
            let (mut low, mut high) = (0, bytes.len() - 1);
            while low < high {
                let middle = low + (high - low).div_ceil(2);
                if bytes[middle] <= byte as usize {
                    low = middle;
                } else {
                    high = middle - 1;
                }
            }
            low
        };
        let errors = ranges
            .iter()
            .map(|&(a, b)| {
                let (a, b) = (position(a), position(b));
                (a.min(b), a.max(b))
            })
            .collect();
        Self { bytes, errors }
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

pub(super) fn recover(value: &Value, errors: &[(u32, u32)]) -> Vec<CompilerTextRange> {
    let Some(text) = value["text"].as_str() else {
        return Vec::new();
    };
    let positions = Positions::new(text, errors);
    let mut ranges: Vec<_> = value["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| positions.range(text, serde_json::from_value(item.clone()).ok()?))
        .collect();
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
