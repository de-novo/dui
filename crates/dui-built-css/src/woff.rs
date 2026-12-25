//! Bounded decoding of a WOFF 1.0 font (<https://www.w3.org/TR/WOFF/>) into the OpenType file
//! it was made from. Every table is a zlib stream of its own, or stored as it is.

const HEADER: usize = 44;
const ENTRY: usize = 20;
const MAX_DECODED: usize = 8 * 1024 * 1024;

struct Table {
    tag: [u8; 4],
    checksum: [u8; 4],
    data: Vec<u8>,
}

fn number(data: &[u8], at: usize) -> Option<usize> {
    let bytes: [u8; 4] = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(bytes)).ok()
}

fn table(file: &[u8], entry: usize, room: usize) -> Option<Table> {
    let offset = number(file, entry + 4)?;
    let stored = number(file, entry + 8)?;
    let length = number(file, entry + 12)?;
    let bytes = file.get(offset..offset.checked_add(stored)?)?;
    if length > room {
        return None;
    }
    // §5: a table is stored as it is when compression does not make it smaller.
    let data = match stored.cmp(&length) {
        std::cmp::Ordering::Equal => bytes.to_vec(),
        std::cmp::Ordering::Less => {
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, length + 1).ok()?
        }
        std::cmp::Ordering::Greater => return None,
    };
    (data.len() == length).then_some(Table {
        tag: file.get(entry..entry + 4)?.try_into().ok()?,
        checksum: file.get(entry + 16..entry + 20)?.try_into().ok()?,
        data,
    })
}

/// The OpenType file inside a WOFF 1.0 file. `None` when the file is damaged or too large.
pub fn decode(file: &[u8]) -> Option<Vec<u8>> {
    if !file.starts_with(b"wOFF") || number(file, 8)? != file.len() {
        return None;
    }
    let flavor = file.get(4..8)?;
    let count = u16::from_be_bytes(file.get(12..14)?.try_into().ok()?);
    if !(1..=256).contains(&count) {
        return None;
    }
    let mut size = 12 + 16 * usize::from(count);
    let mut tables = Vec::new();
    for index in 0..usize::from(count) {
        let table = table(file, HEADER + ENTRY * index, MAX_DECODED.checked_sub(size)?)?;
        size += table.data.len().next_multiple_of(4);
        tables.push(table);
    }
    // OpenType 1.9 table directory: the search fields follow from the number of tables.
    let selector = count.ilog2();
    let range = 16 * (1u16 << selector);
    let mut out = Vec::with_capacity(size);
    out.extend(flavor);
    out.extend(count.to_be_bytes());
    out.extend(range.to_be_bytes());
    out.extend(u16::try_from(selector).ok()?.to_be_bytes());
    out.extend((16 * count - range).to_be_bytes());
    let mut offset = 12 + 16 * usize::from(count);
    for table in &tables {
        out.extend(table.tag);
        out.extend(table.checksum);
        out.extend(u32::try_from(offset).ok()?.to_be_bytes());
        out.extend(u32::try_from(table.data.len()).ok()?.to_be_bytes());
        offset += table.data.len().next_multiple_of(4);
    }
    for table in &tables {
        out.extend(&table.data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec_zlib;

    /// Two tables: the first one compressed, the second one stored as it is.
    fn fixture() -> Vec<u8> {
        let packed = compress_to_vec_zlib(&[7; 50], 9);
        let mut file = vec![0; HEADER + 2 * ENTRY];
        file[..8].copy_from_slice(b"wOFF\x00\x01\x00\x00");
        file[13] = 2;
        for (index, (tag, stored, length)) in [
            (b"head", packed.as_slice(), 50u32),
            (b"name", b"abc".as_slice(), 3),
        ]
        .into_iter()
        .enumerate()
        {
            let entry = HEADER + ENTRY * index;
            let offset = file.len() as u32;
            file[entry..entry + 4].copy_from_slice(tag);
            file[entry + 4..entry + 8].copy_from_slice(&offset.to_be_bytes());
            file[entry + 8..entry + 12].copy_from_slice(&(stored.len() as u32).to_be_bytes());
            file[entry + 12..entry + 16].copy_from_slice(&length.to_be_bytes());
            file[entry + 19] = 9;
            file.extend(stored);
        }
        let length = file.len() as u32;
        file[8..12].copy_from_slice(&length.to_be_bytes());
        file
    }

    #[test]
    fn unpacks_every_table_into_an_opentype_file() {
        let font = decode(&fixture()).expect("font");
        assert_eq!(&font[..12], [0, 1, 0, 0, 0, 2, 0, 32, 0, 1, 0, 0]);
        assert_eq!(&font[12..28], b"head\0\0\0\x09\0\0\0\x2c\0\0\0\x32");
        assert_eq!(&font[28..44], b"name\0\0\0\x09\0\0\0\x60\0\0\0\x03");
        assert_eq!(&font[44..94], [7; 50]);
        assert_eq!(&font[96..], b"abc\0");
    }

    #[test]
    fn refuses_a_damaged_file() {
        let file = fixture();
        for length in 0..file.len() {
            assert_eq!(decode(&file[..length]), None);
        }
        // The size that a table states has to be the size that it unpacks to.
        for wrong in [49, 51, u8::MAX] {
            let mut file = file.clone();
            file[HEADER + 15] = wrong;
            assert_eq!(decode(&file), None, "{wrong}");
        }
        let mut large = file;
        large[HEADER + 12] = 1;
        assert_eq!(decode(&large), None);
    }
}
