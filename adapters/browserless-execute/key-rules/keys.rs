//! Which key replaces one that OpenSSL generated, and its value.
use super::{
    JWK, NOTE, PKCS8, POINT, PRIME, RAW, RAW_SECRET, SEED,
    host::{Reply, ask},
    integer::Integer,
    words,
};

/// Random bytes of its own, which one operation takes when it is called.
/// Operations run on threads and end in any order; the values each one draws
/// must not depend on that.
pub struct Source(u32);

impl Source {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// Whole words, low byte first. A draw drops the rest of its last word.
    pub fn draw(&mut self, length: usize) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(length + 3);
        while bytes.len() < length {
            self.0 = words::advance(self.0);
            bytes.extend(words::word(self.0).to_le_bytes());
        }
        bytes.truncate(length);
        bytes
    }
}

/// What the host says about an operation.
pub struct Given {
    fields: Vec<Vec<u8>>,
    /// The length of a modulus, a secret key or a salt.
    pub size: f64,
    pub option: f64,
}

impl Given {
    pub fn new(bytes: Vec<u8>, size: f64, option: f64) -> Self {
        let mut fields = Vec::new();
        let mut rest = bytes.as_slice();
        while let Some((length, tail)) = rest.split_first_chunk() {
            let length = u32::from_le_bytes(*length) as usize;
            let (field, tail) = tail.split_at(length.min(tail.len()));
            fields.push(field.to_vec());
            rest = tail;
        }
        Self {
            fields,
            size,
            option,
        }
    }

    pub fn field(&self, index: usize) -> &[u8] {
        self.fields.get(index).map_or(&[], Vec::as_slice)
    }
}

pub struct Curve {
    name: &'static str,
    pub bytes: usize,
    order: &'static str,
    point: u32,
}

/// The names of the curves in OpenSSL, in the order of the point requests.
pub const POINTS: [&str; 3] = ["prime256v1", "secp384r1", "secp521r1"];
const CURVES: [Curve; 3] = [
    Curve {
        name: "P-256",
        bytes: 32,
        order: "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551",
        point: POINT,
    },
    Curve {
        name: "P-384",
        bytes: 48,
        order: "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf\
                581a0db248b0a77aecec196accc52973",
        point: POINT + 1,
    },
    Curve {
        name: "P-521",
        bytes: 66,
        order: "01fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffa\
                51868783bf2f966b7fcc0148f709a5d03bb5c9b8899c47aebb6fb71e91386409",
        point: POINT + 2,
    },
];

impl Curve {
    pub fn named(name: &[u8]) -> Option<&'static Self> {
        CURVES.iter().find(|curve| curve.name.as_bytes() == name)
    }

    pub fn order(&self) -> Integer {
        Integer::from_bytes(&hex(self.order))
    }

    pub fn scalar(&self, source: &mut Source) -> Integer {
        // Eight bytes more than the order has make the remainder uniform enough (FIPS 186-5 §A.2.1).
        Integer::from_bytes(&source.draw(self.bytes + 8))
            .modulo(&self.order().minus(&1.into()))
            .plus(&1.into())
    }

    /// The coordinates of the point that belongs to a private value.
    pub async fn point(&self, factor: &Integer) -> (Vec<u8>, Vec<u8>) {
        let point = ask(self.point, factor.bytes(self.bytes)).await;
        // The first byte says that both coordinates follow.
        let (x, y) = point[1..].split_at(self.bytes);
        (x.to_vec(), y.to_vec())
    }
}

fn hex(digits: &str) -> Vec<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16).expect("hexadecimal digit") as u8;
    digits
        .as_bytes()
        .chunks(2)
        .map(|pair| digit(pair[0]) << 4 | digit(pair[1]))
        .collect()
}

fn base64url(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for group in bytes.chunks(3) {
        let byte = |index| u32::from(group.get(index).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for digit in 0..=group.len() {
            text.push(char::from(DIGITS[(bits >> (18 - 6 * digit)) as usize & 63]));
        }
    }
    text
}

/// None of the values needs an escape.
fn jwk(members: &[(&str, &str)]) -> Reply {
    let members: Vec<_> = members
        .iter()
        .map(|(name, value)| format!(r#""{name}":"{value}""#))
        .collect();
    (JWK, format!("{{{}}}", members.join(",")).into_bytes())
}

/// A pair of WebCrypto. The fields are the algorithm, the curve and the public exponent.
pub async fn web_key(mut source: Source, given: Given) -> Reply {
    let name = given.field(0);
    // The keys of these algorithms are made from a seed (FIPS 203 §7.1, FIPS 204 §5.1).
    if name.starts_with(b"ML-DSA-") {
        return (SEED, source.draw(32));
    }
    if name.starts_with(b"ML-KEM-") {
        return (SEED, source.draw(64));
    }
    if name.starts_with(b"RSA") {
        return rsa(source, given.size, Integer::from_bytes(given.field(2))).await;
    }
    if let Some(curve) = Curve::named(given.field(1)) {
        return elliptic(source, curve).await;
    }
    octets(&mut source, name)
}

/// A pair of `node:crypto`. The fields are its type and the curve, the option is the exponent.
pub async fn node_key(mut source: Source, given: Given) -> Reply {
    match given.field(0) {
        b"rsa" => {
            let exponent = if given.option.is_nan() {
                0x10001
            } else {
                given.option as u32
            };
            rsa(source, given.size, exponent.into()).await
        }
        b"ec" => {
            let name = given.field(1);
            let web = POINTS.iter().position(|point| point.as_bytes() == name);
            match web
                .map(|index| &CURVES[index])
                .or_else(|| Curve::named(name))
            {
                Some(curve) => elliptic(source, curve).await,
                None => (NOTE, Vec::new()),
            }
        }
        b"ed25519" => octets(&mut source, b"Ed25519"),
        b"x25519" => octets(&mut source, b"X25519"),
        b"ed448" => octets(&mut source, b"Ed448"),
        b"x448" => octets(&mut source, b"X448"),
        _ => (NOTE, Vec::new()),
    }
}

async fn elliptic(mut source: Source, curve: &Curve) -> Reply {
    let private = curve.scalar(&mut source);
    let (x, y) = curve.point(&private).await;
    jwk(&[
        ("kty", "EC"),
        ("crv", curve.name),
        ("d", &base64url(&private.bytes(curve.bytes))),
        ("x", &base64url(&x)),
        ("y", &base64url(&y)),
    ])
}

/// The PKCS #8 form of these keys is a fixed head and the random bytes (RFC 8410 §7).
fn octets(source: &mut Source, name: &[u8]) -> Reply {
    let (head, length) = match name {
        b"Ed25519" => ("302e020100300506032b657004220420", 32),
        b"X25519" => ("302e020100300506032b656e04220420", 32),
        b"Ed448" => ("3047020100300506032b6571043b0439", 57),
        b"X448" => ("3046020100300506032b656f043a0438", 56),
        _ => return (NOTE, Vec::new()),
    };
    let mut key = hex(head);
    key.extend(source.draw(length));
    (PKCS8, key)
}

async fn rsa(mut source: Source, length: f64, e: Integer) -> Reply {
    // Lengths that are no whole number of bytes for each prime are left to OpenSSL.
    if length % 16. != 0. {
        return (NOTE, Vec::new());
    }
    let bytes = length as usize / 16;
    let p = prime(&mut source, bytes, &e).await;
    let q = prime(&mut source, bytes, &e).await;
    let one = Integer::from(1);
    let (before_p, before_q) = (p.clone().minus(&one), q.clone().minus(&one));
    let d = e.clone().inverse(&before_p.times(&before_q));
    let text = |value: &Integer| base64url(&value.bytes(1));
    jwk(&[
        ("kty", "RSA"),
        ("n", &text(&p.times(&q))),
        ("e", &text(&e)),
        ("d", &text(&d)),
        ("p", &text(&p)),
        ("q", &text(&q)),
        ("dp", &text(&d.clone().modulo(&before_p))),
        ("dq", &text(&d.clone().modulo(&before_q))),
        ("qi", &text(&q.clone().inverse(&p))),
    ])
}

/// The first prime from a random start that RSA can use with this public exponent.
async fn prime(source: &mut Source, bytes: usize, exponent: &Integer) -> Integer {
    let mut start = source.draw(bytes);
    // Two high bits, so that the product of two primes has its full length.
    start[0] |= 0xc0;
    start[bytes - 1] |= 1;
    let first = Integer::from_bytes(&start);
    let small: Vec<(u32, u32)> = small_primes()
        .into_iter()
        .map(|prime| (prime, first.modulo_small(prime)))
        .collect();
    let mut offset = 0;
    loop {
        if small
            .iter()
            .all(|(prime, rest)| !(rest + offset).is_multiple_of(*prime))
        {
            let candidate = first.plus(&offset.into());
            let before = candidate.clone().minus(&1.into());
            if !before.modulo(exponent).is_zero() && ask(PRIME, candidate.bytes(bytes)).await == [1]
            {
                return candidate;
            }
        }
        offset += 2;
    }
}

/// The odd ones below 4000.
fn small_primes() -> Vec<u32> {
    let mut primes: Vec<u32> = Vec::new();
    for candidate in (3..4_000_u32).step_by(2) {
        if primes.iter().all(|prime| !candidate.is_multiple_of(*prime)) {
            primes.push(candidate);
        }
    }
    primes
}

/// A symmetric key is random bytes; importing seeded ones gives the same kind of key.
pub fn web_secret(source: &mut Source, given: &Given) -> Reply {
    let name = given.field(0);
    let raw = name == b"HMAC" || (name.starts_with(b"AES-") && !name.starts_with(b"AES-OCB"));
    let bytes = source.draw((given.size / 8.).ceil() as usize);
    (if raw { RAW } else { RAW_SECRET }, bytes)
}

pub fn node_secret(source: &mut Source, given: &Given) -> Reply {
    (RAW, source.draw((given.size / 8.).floor() as usize))
}
