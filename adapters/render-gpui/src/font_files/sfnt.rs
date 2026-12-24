//! The table directory of an OpenType font (OpenType §5 "Organization of an OpenType font"):
//! read one face of a font or a collection into its tables, and write tables back into a
//! single font file with valid checksums.

use std::collections::BTreeMap;

/// A table tag, such as `*b"name"`.
pub(crate) type Tag = [u8; 4];

/// The tables of one face, by tag. Writing sorts them by tag, as the directory requires.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tables {
    /// The face's sfnt version: `0x00010000` or `true` for TrueType outlines, `OTTO` for CFF.
    pub version: [u8; 4],
    pub tables: BTreeMap<Tag, Vec<u8>>,
}

pub(crate) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn i16_at(data: &[u8], at: usize) -> Option<i16> {
    u16_at(data, at).map(|value| value as i16)
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn set_u16(data: &mut [u8], at: usize, value: u16) -> Option<()> {
    data.get_mut(at..at + 2)?
        .copy_from_slice(&value.to_be_bytes());
    Some(())
}

pub(crate) fn set_i16(data: &mut [u8], at: usize, value: i16) -> Option<()> {
    set_u16(data, at, value as u16)
}

impl Tables {
    /// The face at `index` of a font file or collection (`ttcf`). Table offsets in a
    /// collection count from the start of the file.
    pub fn read(file: &[u8], index: usize) -> Result<Self, String> {
        let start = if file.starts_with(b"ttcf") {
            let count = u32_at(file, 8).ok_or("the collection header is cut short")? as usize;
            if index >= count {
                return Err(format!("the collection has no face {index}"));
            }
            u32_at(file, 12 + 4 * index).ok_or("the collection header is cut short")? as usize
        } else {
            0
        };
        let short = || "the table directory is cut short".to_owned();
        let version: [u8; 4] = file
            .get(start..start + 4)
            .ok_or_else(short)?
            .try_into()
            .map_err(|_| short())?;
        if !matches!(&version, [0, 1, 0, 0] | b"true" | b"OTTO") {
            return Err("the bytes are not an OpenType or TrueType font".to_owned());
        }
        let count = u16_at(file, start + 4).ok_or_else(short)? as usize;
        let mut tables = BTreeMap::new();
        for entry in 0..count {
            let at = start + 12 + 16 * entry;
            let tag: Tag = file
                .get(at..at + 4)
                .ok_or_else(short)?
                .try_into()
                .map_err(|_| short())?;
            let offset = u32_at(file, at + 8).ok_or_else(short)? as usize;
            let length = u32_at(file, at + 12).ok_or_else(short)? as usize;
            let bytes = offset
                .checked_add(length)
                .and_then(|end| file.get(offset..end))
                .ok_or_else(|| format!("the {} table lies outside the file", tag_name(&tag)))?;
            tables.insert(tag, bytes.to_vec());
        }
        Ok(Self { version, tables })
    }

    pub fn get(&self, tag: &Tag) -> Option<&[u8]> {
        self.tables.get(tag).map(Vec::as_slice)
    }

    pub fn get_mut(&mut self, tag: &Tag) -> Option<&mut Vec<u8>> {
        self.tables.get_mut(tag)
    }

    /// One font file with these tables, each padded to four bytes, and `head`'s checksum
    /// adjustment set so that the whole file sums to `0xB1B0AFBA`.
    pub fn write(&self) -> Vec<u8> {
        let count = self.tables.len();
        let power = (0..16)
            .rev()
            .find(|bit| 1usize << bit <= count.max(1))
            .unwrap_or(0);
        let search = 16u16 << power;
        let mut out = Vec::new();
        out.extend_from_slice(&self.version);
        for value in [
            count as u16,
            search,
            power as u16,
            (count as u16 * 16).saturating_sub(search),
        ] {
            out.extend_from_slice(&value.to_be_bytes());
        }
        let mut offset = 12 + 16 * count;
        let mut body = Vec::new();
        let mut head_at = None;
        for (tag, data) in &self.tables {
            let mut data = data.clone();
            if tag == b"head" && data.len() >= 12 {
                data[8..12].fill(0);
                head_at = Some(offset);
            }
            out.extend_from_slice(tag);
            out.extend_from_slice(&checksum(&data).to_be_bytes());
            out.extend_from_slice(&(offset as u32).to_be_bytes());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let padded = data.len().div_ceil(4) * 4;
            body.extend_from_slice(&data);
            body.resize(body.len() + padded - data.len(), 0);
            offset += padded;
        }
        out.extend_from_slice(&body);
        if let Some(at) = head_at {
            let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
            out[at + 8..at + 12].copy_from_slice(&adjustment.to_be_bytes());
        }
        out
    }
}

/// The sum of a table's big-endian 32-bit words, the last one padded with zeros.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

pub(crate) fn tag_name(tag: &Tag) -> String {
    String::from_utf8_lossy(tag).trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Tables {
        let mut tables = BTreeMap::new();
        tables.insert(*b"head", vec![0; 54]);
        tables.insert(*b"name", vec![1, 2, 3]);
        Tables {
            version: [0, 1, 0, 0],
            tables,
        }
    }

    #[test]
    fn writes_tables_that_read_back_with_a_whole_file_checksum() {
        let file = sample().write();
        assert_eq!(checksum(&file), 0xB1B0_AFBA);
        let read = Tables::read(&file, 0).expect("font");
        assert_eq!(read.get(b"name"), Some(&[1, 2, 3][..]));
        assert_eq!(read.tables.len(), 2);
    }

    #[test]
    fn reads_a_face_of_a_collection() {
        let face = sample().write();
        let mut file = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10".to_vec();
        // The face's own table offsets count from its start; a collection's count from the
        // start of the file, so they move by the collection header.
        let mut moved = face.clone();
        for entry in 0..2 {
            let at = 12 + 16 * entry + 8;
            let offset = u32_at(&moved, at).expect("offset") + 16;
            moved[at..at + 4].copy_from_slice(&offset.to_be_bytes());
        }
        file.extend_from_slice(&moved);
        let read = Tables::read(&file, 0).expect("face");
        assert_eq!(read.get(b"name"), Some(&[1, 2, 3][..]));
        assert!(Tables::read(&file, 1).is_err());
    }
}
