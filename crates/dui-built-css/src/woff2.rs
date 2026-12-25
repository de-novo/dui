//! Bounded access to untransformed tables in a single WOFF2 font.
//! The concatenated Brotli stream is decoded once. No outlines are reconstructed.
use std::{collections::BTreeMap, io::Read, ops::Range};

fn read_base128(data: &[u8], pos: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for index in 0..5 {
        let byte = *data.get(*pos)?;
        *pos += 1;
        if (index == 0 && byte == 0x80) || value & 0xfe00_0000 != 0 {
            return None;
        }
        value = (value << 7) | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

const WOFF2_TAGS: &[&[u8; 4]] = &[
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

pub struct Tables {
    block: Vec<u8>,
    ranges: BTreeMap<[u8; 4], Option<Range<usize>>>,
}

impl Tables {
    pub fn get(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        self.block.get(self.ranges.get(tag)?.clone()?)
    }

    pub fn decoded_len(&self) -> usize {
        self.block.len()
    }

    /// Give shapers an sfnt directory over just the decoded tables. This is a
    /// view for reading metrics, not a loadable font: transformed data (e.g.
    /// outlines) stays inaccessible and no checksums are manufactured.
    pub fn into_shaping_data(self) -> Vec<u8> {
        let count = self.ranges.values().flatten().count();
        let start = 12 + 16 * count;
        let mut bytes = vec![0; start];
        bytes[..4].copy_from_slice(&[0, 1, 0, 0]);
        bytes[4..6].copy_from_slice(&(count as u16).to_be_bytes());
        // The parser limits the directory to 256 entries and the block to
        // 8 MiB. BTreeMap iteration puts the directory in tag order.
        let entries = self
            .ranges
            .into_iter()
            .filter_map(|(tag, range)| Some((tag, range?)));
        for (record, (tag, range)) in bytes[12..].as_chunks_mut::<16>().0.iter_mut().zip(entries) {
            record[..4].copy_from_slice(&tag);
            record[8..12].copy_from_slice(&((start + range.start) as u32).to_be_bytes());
            record[12..].copy_from_slice(&(range.len() as u32).to_be_bytes());
        }
        bytes.extend_from_slice(&self.block);
        bytes
    }

    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < 48
            || !data.starts_with(b"wOF2")
            || &data[4..8] == b"ttcf"
            || u32::from_be_bytes(data[8..12].try_into().ok()?) as usize != data.len()
        {
            return None;
        }
        let count = u16::from_be_bytes([data[12], data[13]]) as usize;
        let compressed_len = u32::from_be_bytes(data[20..24].try_into().ok()?) as usize;
        let mut pos = 48;
        if !(1..=256).contains(&count) {
            return None;
        }
        let mut ranges = BTreeMap::new();
        let mut block_offset = 0usize;
        for _ in 0..count {
            let flag = *data.get(pos)?;
            pos += 1;
            let tag_index = flag & 0x3f;
            let transform = flag >> 6;
            let tag: [u8; 4] = if tag_index == 0x3f {
                let custom: &[u8; 4] = data.get(pos..pos + 4)?.try_into().ok()?;
                pos += 4;
                *custom
            } else {
                **WOFF2_TAGS.get(tag_index as usize)?
            };
            let original = read_base128(data, &mut pos)? as usize;
            // In WOFF2 the glyf/loca pair is transformed at version 0 and untransformed at
            // version 3; every other table is transformed when its version is non-zero. The
            // decompressed concatenation has no padding between table entries.
            let is_transformed = match (&tag, transform) {
                (b"glyf" | b"loca", 0) | (b"hmtx", 1) => true,
                (b"glyf" | b"loca", 3) => false,
                (_, 0) => false,
                _ => return None,
            };
            let stored = if is_transformed {
                read_base128(data, &mut pos)? as usize
            } else {
                original
            };
            let end = block_offset.checked_add(stored)?;
            if end > 8 * 1024 * 1024
                || ranges
                    .insert(tag, (!is_transformed).then_some(block_offset..end))
                    .is_some()
            {
                return None;
            }
            block_offset = end;
        }
        let compressed = data.get(pos..pos.checked_add(compressed_len)?)?;
        let decoder = brotli_decompressor::Decompressor::new(compressed, 4096);
        let mut block = Vec::new();
        decoder
            .take(block_offset as u64 + 1)
            .read_to_end(&mut block)
            .ok()?;
        (block.len() == block_offset).then_some(Self { block, ranges })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(directory: &[u8]) -> Vec<u8> {
        let mut data = vec![0; 48];
        data[..4].copy_from_slice(b"wOF2");
        data[4..8].copy_from_slice(&[0, 1, 0, 0]);
        data[13] = 2;
        data[23] = 10;
        data.extend_from_slice(directory);
        // Single uncompressed Brotli block containing ABCDEF.
        data.extend_from_slice(&[139, 2, 128, 65, 66, 67, 68, 69, 70, 3]);
        let len = data.len() as u32;
        data[8..12].copy_from_slice(&len.to_be_bytes());
        data
    }

    #[test]
    fn skips_transforms_without_losing_following_tables() {
        let data = fixture(&[0x43, 9, 2, 5, 4]);
        let tables = Tables::parse(&data).expect("bounded font");
        assert_eq!(tables.get(b"hmtx"), None);
        assert_eq!(tables.get(b"name"), Some(&b"CDEF"[..]));
        let bytes = tables.into_shaping_data();
        assert_eq!(&bytes[4..6], &1u16.to_be_bytes());
        assert_eq!(&bytes[12..16], b"name");
        assert_eq!(&bytes[20..24], &30u32.to_be_bytes());
        assert_eq!(&bytes[24..28], &4u32.to_be_bytes());
        assert_eq!(&bytes[30..], b"CDEF");
        for len in 0..data.len() {
            assert!(Tables::parse(&data[..len]).is_none());
        }
    }

    #[test]
    fn rejects_overflow_duplicates_and_wrong_output_length() {
        for dir in [
            &[0, 3, 0, 3][..],
            &[0, 3, 1, 1],
            &[0, 3, 1, 4],
            &[0, 0x90, 0x80, 0x80, 0x80, 3, 1, 3],
            &[0, 0x84, 0x80, 0x80, 1, 1, 1],
        ] {
            assert!(Tables::parse(&fixture(dir)).is_none());
        }
    }
}
