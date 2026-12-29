//! Structural checks on the supplied bytes. Only decompression crosses back
//! to the Node host. A decoder never gets an unchecked offset or output size.
use super::DESCRIPTION;
pub const INFLATE: i32 = 1;
pub const BROTLI: i32 = 2;
use std::{cell::RefCell, collections::BTreeMap, ops::Range};

const MIB: usize = 1024 * 1024;
type Tag = [u8; 4];
type Result<T> = std::result::Result<T, String>;
const REQUIRED: [Tag; 5] = [*b"cmap", *b"head", *b"hhea", *b"hmtx", *b"maxp"];

fn short(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}
fn tag(bytes: &[u8], at: usize) -> Tag {
    [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
}
fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes(tag(bytes, at)) as usize
}
fn name(t: Tag) -> String {
    t.into_iter().map(char::from).collect()
}
fn flavor(t: Tag) -> Option<&'static str> {
    match &t {
        b"\0\x01\0\0" | b"true" | b"typ1" => Some("truetype"),
        b"OTTO" => Some("opentype"),
        _ => None,
    }
}

#[derive(Default)]
struct Font {
    bytes: Vec<u8>,
    tables: BTreeMap<Tag, Option<Range<usize>>>,
    format: &'static str,
    blocks: Vec<Block>,
    next: usize,
}
struct Block {
    tag: Tag,
    input: Range<usize>,
    output: Range<usize>,
}

impl Font {
    fn directory(&mut self) -> Result<()> {
        let b = &self.bytes;
        if b.is_empty() {
            return Err("font data is empty".into());
        }
        if b.len() > 4 * MIB {
            return Err("font data exceeds the 4194304-byte executor bound".into());
        }
        if b.starts_with(b"wOF2") {
            return self.woff2();
        }
        let woff = b.starts_with(b"wOFF");
        let (start, stride, count) = if woff {
            if b.len() < 44 || word(b, 8) != b.len() {
                return Err("the WOFF length field does not match the byte length".into());
            }
            flavor(tag(b, 4)).ok_or("the WOFF sfnt flavor is unsupported")?;
            self.format = "woff";
            (44, 20, short(b, 12))
        } else {
            if b.len() < 12 {
                return Err("font data is shorter than an sfnt offset table".into());
            }
            if b.starts_with(b"ttcf") {
                return Err("font collections are unsupported by the bounded executor".into());
            }
            self.format = flavor(tag(b, 0))
                .ok_or("font data has no supported sfnt, WOFF, or WOFF2 signature")?;
            (12, 16, short(b, 4))
        };
        let kind = if woff { "WOFF" } else { "sfnt" };
        if count == 0 || start + count * stride > b.len() {
            return Err(format!("the {kind} table directory is truncated"));
        }
        let mut total = 0;
        let mut end = b.len();
        for i in 0..count {
            let at = start + i * stride;
            let t = tag(b, at);
            let offset = word(b, at + if woff { 4 } else { 8 });
            let size = word(b, at + 12);
            let stored = if woff { word(b, at + 8) } else { size };
            if offset > b.len()
                || stored > b.len() - offset
                || (woff && (stored > size || size > 8 * MIB))
            {
                return Err(if woff {
                    format!("WOFF table {} has inconsistent bounds", name(t))
                } else {
                    format!("font table {} lies outside the file", name(t))
                });
            }
            if self.tables.contains_key(&t) {
                return Err(format!(
                    "{} table {} is duplicated",
                    if woff { "WOFF" } else { "font" },
                    name(t)
                ));
            }
            if woff {
                total += size;
                if total > 16 * MIB {
                    return Err("the decoded WOFF table data exceeds the executor bound".into());
                }
            }
            let input = offset..offset + stored;
            let range = if stored < size {
                let output = end..end + size;
                self.blocks.push(Block {
                    tag: t,
                    input,
                    output: output.clone(),
                });
                end += size;
                output
            } else {
                input
            };
            self.tables.insert(t, Some(range));
        }
        self.bytes.resize(end, 0);
        Ok(())
    }

    fn woff2(&mut self) -> Result<()> {
        let b = &self.bytes;
        self.format = "woff2";
        if b.len() < 48 || &b[4..8] == b"ttcf" || word(b, 8) != b.len() {
            return Err("the WOFF2 header is a collection or has the wrong length".into());
        }
        let count = short(b, 12);
        if !(1..=256).contains(&count) {
            return Err("the WOFF2 table count is invalid".into());
        }
        let mut pos = 48;
        let mut end = b.len();
        for _ in 0..count {
            let flag = *b.get(pos).ok_or("the WOFF2 table directory is truncated")?;
            pos += 1;
            let id = usize::from(flag & 63);
            let t = if id == 63 {
                if pos + 4 > b.len() {
                    return Err("a custom WOFF2 table tag is truncated".into());
                }
                pos += 4;
                tag(b, pos - 4)
            } else {
                TAGS[id]
            };
            let size = base128(b, &mut pos).ok_or("a WOFF2 table length is invalid")?;
            let transform = flag >> 6;
            let transformed = match &t {
                b"glyf" | b"loca" => transform == 0,
                b"hmtx" => transform == 1,
                _ => transform != 0,
            };
            let stored = if transformed {
                base128(b, &mut pos).ok_or("a transformed WOFF2 table length is invalid")?
            } else {
                size
            };
            if stored > 8 * MIB - (end - b.len()) || self.tables.contains_key(&t) {
                return Err("the WOFF2 table data exceeds bounds or is duplicated".into());
            }
            self.tables
                .insert(t, (!transformed).then_some(end..end + stored));
            end += stored;
        }
        let len = word(b, 20);
        if len > b.len() - pos {
            return Err("the WOFF2 compressed data is truncated".into());
        }
        self.blocks.push(Block {
            tag: *b"wOF2",
            input: pos..pos + len,
            output: b.len()..end,
        });
        self.bytes.resize(end, 0);
        Ok(())
    }

    fn validate(&self) -> Result<&'static str> {
        for t in REQUIRED {
            if !self.tables.contains_key(&t) {
                return Err(format!("required font table {} is missing", name(t)));
            }
        }
        let raw = |t: &Tag| {
            self.tables[t]
                .as_ref()
                .map_or(&[][..], |r| &self.bytes[r.clone()])
        };
        let head = raw(b"head");
        let hhea = raw(b"hhea");
        let maxp = raw(b"maxp");
        let cmap = raw(b"cmap");
        let bad_head = head.len() < 54 || short(head, 18) == 0;
        if self.tables[b"hmtx"].is_none() {
            if bad_head || hhea.len() < 36 || maxp.len() < 6 || cmap.len() < 4 {
                return Err("a required untransformed WOFF2 table is truncated".into());
            }
            return Ok(self.format);
        }
        if bad_head {
            return Err(
                "the font head table is missing, truncated, or has a zero unitsPerEm".into(),
            );
        }
        if hhea.len() < 36 {
            return Err("the font hhea table is missing or truncated".into());
        }
        if maxp.len() < 6 {
            return Err("the font maxp table is missing or truncated".into());
        }
        let glyphs = short(maxp, 4);
        let metrics = short(hhea, 34);
        if metrics == 0 || metrics > glyphs {
            return Err(
                "the font horizontal metric count is inconsistent with its glyph count".into(),
            );
        }
        if raw(b"hmtx").len() < (metrics + glyphs) * 2 {
            return Err("the font hmtx table is truncated for its glyph metrics".into());
        }
        if cmap.len() < 4 {
            return Err("the font cmap table is missing or truncated".into());
        }
        let count = short(cmap, 2);
        if count == 0 || 4 + count * 8 > cmap.len() {
            return Err("the font cmap encoding directory is truncated".into());
        }
        if (0..count).any(|i| word(cmap, 8 + i * 8) > cmap.len() - 2) {
            return Err("a font cmap subtable is outside the cmap table".into());
        }
        Ok(self.format)
    }
}

fn base128(bytes: &[u8], pos: &mut usize) -> Option<usize> {
    let mut n = 0u32;
    for i in 0..5 {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        if (i == 0 && byte == 128) || n > u32::MAX >> 7 {
            return None;
        }
        n = (n << 7) | u32::from(byte & 127);
        if byte < 128 {
            return Some(n as usize);
        }
    }
    None
}
const TAGS: [Tag; 63] = [
    *b"cmap", *b"head", *b"hhea", *b"hmtx", *b"maxp", *b"name", *b"OS/2", *b"post", *b"cvt ",
    *b"fpgm", *b"glyf", *b"loca", *b"prep", *b"CFF ", *b"VORG", *b"EBDT", *b"EBLC", *b"gasp",
    *b"hdmx", *b"kern", *b"LTSH", *b"PCLT", *b"VDMX", *b"vhea", *b"vmtx", *b"BASE", *b"GDEF",
    *b"GPOS", *b"GSUB", *b"EBSC", *b"JSTF", *b"MATH", *b"CBDT", *b"CBLC", *b"COLR", *b"CPAL",
    *b"SVG ", *b"sbix", *b"acnt", *b"avar", *b"bdat", *b"bloc", *b"bsln", *b"cvar", *b"fdsc",
    *b"feat", *b"fmtx", *b"fvar", *b"gvar", *b"hsty", *b"just", *b"lcar", *b"mort", *b"morx",
    *b"opbd", *b"prop", *b"trak", *b"Zapf", *b"Silf", *b"Glat", *b"Gloc", *b"Feat", *b"Sill",
];

thread_local! {
    static FONT: RefCell<Font> = RefCell::new(Font::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_buffer(length: usize) -> *mut u8 {
    FONT.with_borrow_mut(|f| {
        *f = Font::default();
        if length > 4 * MIB {
            return std::ptr::null_mut();
        }
        f.bytes.resize(length, 0);
        f.bytes.as_mut_ptr()
    })
}

// The host copies one block into its reserved range. No JS callback runs
// with a borrowed Rust slice. A negative length means decoder failure.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_decode(first: bool, length: i32) -> i32 {
    FONT.with_borrow_mut(|f| {
        let result = if first {
            if length < 0 {
                Err("font data exceeds the 4194304-byte executor bound".into())
            } else {
                f.directory()
            }
        } else if let Some(block) = f.blocks.get(f.next) {
            let w2 = f.format == "woff2";
            f.next += 1;
            if length < 0 {
                Err(if w2 {
                    "the WOFF2 compressed data does not decompress".into()
                } else {
                    format!("WOFF table {} does not decompress", name(block.tag))
                })
            } else if length as usize != block.output.len() {
                Err(if w2 {
                    "the WOFF2 decoded table data has the wrong length".into()
                } else {
                    format!("WOFF table {} decoded to the wrong length", name(block.tag))
                })
            } else {
                Ok(())
            }
        } else {
            Err("missing font block".into())
        };
        if result.is_ok()
            && let Some(block) = f.blocks.get(f.next)
        {
            super::FIELDS.with_borrow_mut(|v| {
                v.clear();
                v.extend([
                    block.input.start as u32,
                    block.input.end as u32,
                    block.output.len() as u32,
                    (f.bytes.as_ptr() as usize + block.output.start) as u32,
                ]);
            });
            return if f.format == "woff2" { BROTLI } else { INFLATE };
        }
        let answer = result.and_then(|()| f.validate());
        *f = Font::default();
        DESCRIPTION.with_borrow_mut(|out| match answer {
            Ok(format) => {
                *out = format.into();
                out.len() as i32
            }
            Err(reason) => {
                *out = reason;
                -(out.len() as i32)
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(bytes: &[u8]) -> String {
        let mut font = Font {
            bytes: bytes.to_vec(),
            ..Default::default()
        };
        font.directory().expect_err("must reject directory")
    }

    #[test]
    fn short_headers_and_large_offsets_fail_before_decompression() {
        assert_eq!(directory(&[]), "font data is empty");
        for signature in [b"wOFF", b"wOF2"] {
            for length in 4..44 {
                let mut bytes = vec![0; length];
                bytes[..4].copy_from_slice(signature);
                assert!(directory(&bytes).contains("length"));
            }
        }
        let mut sfnt = [0; 28];
        sfnt[..6].copy_from_slice(b"OTTO\0\x01");
        sfnt[12..16].copy_from_slice(b"head");
        sfnt[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(directory(&sfnt), "font table head lies outside the file");
        assert!(dui_font_buffer(4 * MIB + 1).is_null());
        assert!(dui_font_decode(true, -1) < 0);
    }

    #[test]
    fn transformed_lengths_and_compressed_blocks_are_bounded() {
        assert_eq!(base128(&[128, 1], &mut 0), None);
        assert_eq!(base128(&[255; 5], &mut 0), None);
        assert_eq!(base128(&[129, 0], &mut 0), Some(128));
        let mut font = vec![0; 48];
        font[..4].copy_from_slice(b"wOF2");
        font[12..14].copy_from_slice(&1u16.to_be_bytes());
        font.extend([10, 1, 0x84, 0x80, 0x80, 0x01]);
        let size = font.len() as u32;
        font[8..12].copy_from_slice(&size.to_be_bytes());
        assert!(directory(&font).contains("exceeds bounds"));
        font[53] = 0;
        font[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(directory(&font).contains("compressed data is truncated"));
    }

    #[test]
    fn decoder_replies_cannot_reuse_a_previous_directory() {
        let mut bytes = vec![0; 50];
        bytes[..4].copy_from_slice(b"wOF2");
        bytes[8..12].copy_from_slice(&50u32.to_be_bytes());
        bytes[12..14].copy_from_slice(&1u16.to_be_bytes());
        bytes[49] = 1;
        FONT.with_borrow_mut(|font| font.bytes = bytes);
        assert_eq!(dui_font_decode(true, 50), BROTLI);
        assert!(dui_font_decode(false, 2) < 0);
        DESCRIPTION.with_borrow(|reason| assert!(reason.contains("wrong length")));
        assert!(dui_font_decode(false, 1) < 0);
        DESCRIPTION.with_borrow(|reason| assert_eq!(reason, "missing font block"));
    }
}
