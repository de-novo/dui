//! Signatures and encryption whose random parts come from the seed.
use super::{
    BYTES, HASH, KEEP, NOTE, USE_ECDSA, USE_PSS,
    host::{Reply, ask},
    integer::Integer,
    keys::{Curve, Given, Source},
};

/// How a signature of WebCrypto gets its random part. The fields are the
/// algorithm and the curve of the key, the size is the length of the salt.
pub fn web(given: &Given) -> u32 {
    match given.field(0) {
        b"ECDSA" if Curve::named(given.field(1)).is_some() => USE_ECDSA,
        b"RSA-PSS" if given.size > 0. => USE_PSS,
        name if [&b"HMAC"[..], b"KMAC", b"RSA", b"Ed"]
            .iter()
            .any(|known| name.starts_with(known)) =>
        {
            KEEP
        }
        _ => NOTE,
    }
}

/// Whether a signature of `node:crypto` has a random part. The field is the
/// type of the key, the option its padding.
pub fn node(given: &Given) -> u32 {
    const PKCS1: f64 = 1.;
    match given.field(0) {
        b"ed25519" | b"ed448" => KEEP,
        b"rsa" if given.option.is_nan() || given.option == PKCS1 => KEEP,
        _ => NOTE,
    }
}

/// FIPS 186-5 §6.4.1. The fields are the curve, the private value and the digest.
pub async fn ecdsa(mut source: Source, given: Given) -> Reply {
    let curve = Curve::named(given.field(0)).expect("a curve that `web` named");
    let order = curve.order();
    let d = Integer::from_bytes(given.field(1));
    let digest = given.field(2);
    let e = Integer::from_bytes(&digest[..digest.len().min(curve.bytes)]);
    loop {
        let k = curve.scalar(&mut source);
        let (x, _) = curve.point(&k).await;
        let r = Integer::from_bytes(&x).modulo(&order);
        let s = k
            .inverse(&order)
            .times(&e.plus(&r.times(&d)))
            .modulo(&order);
        if !r.is_zero() && !s.is_zero() {
            return (BYTES, [r.bytes(curve.bytes), s.bytes(curve.bytes)].concat());
        }
    }
}

/// The mask of RFC 8017 §B.2.1, applied to `bytes`.
async fn masked(seed: &[u8], mut bytes: Vec<u8>) -> Vec<u8> {
    let mut offset = 0;
    let mut counter = 0_u32;
    while offset < bytes.len() {
        let block = ask(HASH, [seed, &counter.to_be_bytes()].concat()).await;
        for (byte, mask) in bytes[offset..].iter_mut().zip(&block) {
            *byte ^= mask;
        }
        offset += block.len();
        counter += 1;
    }
    bytes
}

/// RSASSA-PSS (RFC 8017 §9.1.1), without the power of the private key. The
/// field is the digest, the size is the length of the modulus, the option that of the salt.
pub async fn pss(mut source: Source, given: Given) -> Reply {
    let length = given.size as usize;
    let bits = length - 1;
    let salt = source.draw(given.option as usize);
    let digest = ask(HASH, [&[0; 8], given.field(0), &salt].concat()).await;
    let mut block = vec![0; bits.div_ceil(8) - digest.len() - 1];
    let start = block.len() - salt.len();
    block[start - 1] = 1;
    block[start..].copy_from_slice(&salt);
    let mut block = masked(&digest, block).await;
    block[0] &= 0xff >> (bits.div_ceil(8) * 8 - bits);
    // A modulus of one bit more than whole bytes has a byte that the block does not fill.
    let head = vec![0; length.div_ceil(8) - bits.div_ceil(8)];
    (BYTES, [head, block, digest, vec![0xbc]].concat())
}

/// RSAES-OAEP (RFC 8017 §7.1.1), without the power of the public key. The
/// fields are the label and the message, the size is the length of the modulus.
pub async fn oaep(mut source: Source, given: Given) -> Reply {
    let label = ask(HASH, given.field(0).to_vec()).await;
    let data = given.field(1);
    let length = (given.size as usize).div_ceil(8);
    let mut block = vec![0; length - label.len() - 1];
    block[..label.len()].copy_from_slice(&label);
    let start = block.len() - data.len();
    block[start - 1] = 1;
    block[start..].copy_from_slice(data);
    let seed = source.draw(label.len());
    let block = masked(&seed, block).await;
    let seed = masked(&block, seed).await;
    (BYTES, [vec![0], seed, block].concat())
}
