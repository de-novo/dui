//! The seeded sequence of 32-bit words. The scalar inputs of a page and the
//! keys that replace those of OpenSSL draw from the same generator.

pub fn advance(cursor: u32) -> u32 {
    cursor.wrapping_add(0x6d2b79f5)
}

pub fn word(cursor: u32) -> u32 {
    let z = (cursor ^ (cursor >> 15)).wrapping_mul(cursor | 1);
    let z = z ^ z.wrapping_add((z ^ (z >> 7)).wrapping_mul(z | 61));
    z ^ (z >> 14)
}
