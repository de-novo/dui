use super::{host::Reply, integer::Integer, keys::*, *};
use std::cell::RefCell;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn number(digits: &str) -> Integer {
    let bytes: Vec<u8> = (0..digits.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).expect("digits"))
        .collect();
    Integer::from_bytes(&bytes)
}

fn put(bytes: &[u8]) {
    let address = dui_key_buffer(bytes.len());
    // The only pointer into the buffer until the next call.
    unsafe { std::slice::from_raw_parts_mut(address, bytes.len()) }.copy_from_slice(bytes);
}

fn taken() -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(dui_key_address(), dui_key_length()) }.to_vec()
}

/// Runs an operation through its exports. `answer` stands in for OpenSSL.
fn run(
    (operation, size, option): (u32, f64, f64),
    fields: &[&[u8]],
    mut answer: impl FnMut(u32, &[u8]) -> Vec<u8>,
) -> Reply {
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend((field.len() as u32).to_le_bytes());
        bytes.extend(*field);
    }
    put(&bytes);
    let mut code = dui_key_start(operation, 7, size, option);
    while code >= PRIME {
        put(&answer(code, &taken()));
        code = dui_key_resume();
    }
    (code, taken())
}

fn nobody(_: u32, _: &[u8]) -> Vec<u8> {
    panic!("no request expected")
}

#[test]
fn a_draw_takes_whole_words_low_byte_first() {
    // The words of seed 7 in the input rules, 50271532 and 266108690.
    let mut source = Source::new(7);
    assert_eq!(source.draw(3), 50271532_u32.to_le_bytes()[..3]);
    assert_eq!(source.draw(2), 266108690_u32.to_le_bytes()[..2]);
    assert!(source.draw(0).is_empty());
}

#[test]
fn integers_keep_their_value_across_limbs() {
    let a = number("0123456789abcdef0123456789abcdef01");
    let b = number("fedcba9876543211");
    assert_eq!(a.times(&b).plus(&b).modulo(&a), b.clone().modulo(&a));
    assert_eq!(a.times(&b).minus(&a).plus(&a), b.times(&a));
    let carried = number("ffffffffffffffff").plus(&1.into());
    assert_eq!(hex(&carried.bytes(0)), "010000000000000000");
    assert_eq!(carried.minus(&1.into()), number("ffffffffffffffff"));
    assert_eq!(hex(&Integer::from(258).bytes(4)), "00000102");
    assert!(Integer::from_bytes(&[0; 9]).is_zero());
    assert_eq!(Integer::from(0).bytes(1), [0]);
    assert_eq!(a.modulo_small(3_989), {
        let rest = a.clone().modulo(&3_989.into()).bytes(4);
        u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]])
    });
}

#[test]
fn an_inverse_multiplies_to_one() {
    let modulus = Curve::named(b"P-521").expect("curve").order();
    for digits in [
        "02",
        "010001",
        "0fedcba9876543210fedcba9876543210fedcba98765",
    ] {
        let value = number(digits);
        let product = value.clone().inverse(&modulus).times(&value);
        assert_eq!(product.modulo(&modulus), 1.into(), "{digits}");
    }
    assert_eq!(Integer::from(3).inverse(&7.into()), 5.into());
}

#[test]
fn the_host_can_tell_requests_from_results() {
    let requests = CODES.iter().filter(|(_, code)| *code >= PRIME);
    let names: Vec<_> = requests.map(|(name, _)| *name).collect();
    assert_eq!(names, ["PRIME", "HASH", "POINT"]);
    let mut curves = Vec::new();
    for name in POINTS {
        run(
            (NODE_KEY, f64::NAN, f64::NAN),
            &[b"ec", name.as_bytes()],
            |code, _| {
                curves.push(POINTS[(code - POINT) as usize]);
                vec![4; 133]
            },
        );
    }
    assert_eq!(curves, POINTS);
}

#[test]
fn names_of_both_interfaces_choose_the_replacement() {
    let web = |name: &str, curve: &str| {
        let fields = [name.as_bytes(), curve.as_bytes(), &[1, 0, 1]];
        run((WEB_KEY, f64::NAN, f64::NAN), &fields, |_, _| vec![4; 133])
    };
    let node = |name: &str, curve: &str| {
        let fields = [name.as_bytes(), curve.as_bytes()];
        run((NODE_KEY, f64::NAN, f64::NAN), &fields, |_, _| vec![4; 133])
    };
    assert_eq!(web("ML-DSA-44", "").1.len(), 32);
    assert_eq!(web("ML-KEM-768", "").1.len(), 64);
    assert_eq!(web("Ed448", ""), node("ed448", ""));
    assert_eq!(web("X25519", "").1.len(), 48);
    assert_eq!(web("ECDH", "P-256"), node("ec", "prime256v1"));
    assert_eq!(node("ec", "P-384"), node("ec", "secp384r1"));
    // The type decides in `node:crypto`, not a curve that it does not take.
    assert_eq!(node("ed25519", "P-256").0, PKCS8);
    for (name, curve) in [
        ("ec", "secp256k1"),
        ("rsa-pss", ""),
        ("dsa", ""),
        ("Ed25519", ""),
    ] {
        assert_eq!(node(name, curve), (NOTE, Vec::new()), "{name}");
    }
    // No size of a whole number of bytes for each prime.
    assert_eq!(web("RSA-PSS", "").0, NOTE);
    let odd = run((WEB_KEY, 1032., f64::NAN), &[b"RSA-PSS", b"", &[3]], nobody);
    assert_eq!(odd.0, NOTE);
}

#[test]
fn a_prime_is_the_first_candidate_that_openssl_accepts() {
    let asked = RefCell::new(Vec::new());
    let fields: [&[u8]; 3] = [b"RSA-OAEP", b"", &[1, 0, 1]];
    let (code, key) = run((WEB_KEY, 512., f64::NAN), &fields, |code, bytes| {
        assert_eq!(code, PRIME);
        let mut asked = asked.borrow_mut();
        asked.push(bytes.to_vec());
        vec![u8::from(asked.len().is_multiple_of(3))]
    });
    let asked = asked.into_inner();
    assert_eq!((code, asked.len()), (JWK, 6));
    for candidate in &asked {
        assert_eq!(
            (candidate.len(), candidate[0] >> 6, candidate[31] & 1),
            (32, 3, 1)
        );
        let candidate = Integer::from_bytes(candidate);
        assert!(
            [3, 5, 7, 3_989]
                .iter()
                .all(|&prime| candidate.modulo_small(prime) != 0)
        );
    }
    assert!(asked[0] < asked[1] && asked[1] < asked[2]);
    let text = String::from_utf8(key).expect("JWK");
    assert!(
        text.starts_with(r#"{"kty":"RSA","n":""#) && text.contains(r#""e":"AQAB""#),
        "{text}"
    );
}

#[test]
fn a_secret_key_is_rounded_as_its_interface_does() {
    for (operation, name, size, expected) in [
        (WEB_SECRET, "HMAC", 100., (RAW, 13)),
        (WEB_SECRET, "AES-GCM", 128., (RAW, 16)),
        (WEB_SECRET, "AES-OCB", 128., (RAW_SECRET, 16)),
        (WEB_SECRET, "HMAC-X", 8., (RAW_SECRET, 1)),
        (WEB_SECRET, "ChaCha20-Poly1305", 256., (RAW_SECRET, 32)),
        (NODE_SECRET, "", 100., (RAW, 12)),
    ] {
        let (code, bytes) = run((operation, size, f64::NAN), &[name.as_bytes()], nobody);
        assert_eq!((code, bytes.len()), expected, "{name}");
    }
}

#[test]
fn only_signatures_with_a_random_part_are_replaced_or_noted() {
    for (name, curve, salt, expected) in [
        ("ECDSA", "P-256", f64::NAN, USE_ECDSA),
        ("ECDSA", "secp256k1", f64::NAN, NOTE),
        ("RSA-PSS", "", 32., USE_PSS),
        ("RSA-PSS", "", 0., KEEP),
        ("RSASSA-PKCS1-v1_5", "", f64::NAN, KEEP),
        ("HMAC", "", f64::NAN, KEEP),
        ("KMAC128", "", f64::NAN, KEEP),
        ("Ed25519", "", f64::NAN, KEEP),
        ("ML-DSA-65", "", f64::NAN, NOTE),
    ] {
        let fields = [name.as_bytes(), curve.as_bytes()];
        assert_eq!(
            run((WEB_SIGN, salt, f64::NAN), &fields, nobody).0,
            expected,
            "{name}"
        );
    }
    for (name, padding, expected) in [
        ("rsa", f64::NAN, KEEP),
        ("rsa", 1., KEEP),
        ("rsa", 6., NOTE),
        ("rsa-pss", f64::NAN, NOTE),
        ("ed448", f64::NAN, KEEP),
        ("ec", f64::NAN, NOTE),
    ] {
        let fields = [name.as_bytes()];
        assert_eq!(
            run((NODE_SIGN, f64::NAN, padding), &fields, nobody).0,
            expected,
            "{name}"
        );
    }
}

/// A digest that depends on every byte and its place.
fn hash(code: u32, bytes: &[u8]) -> Vec<u8> {
    assert_eq!(code, HASH);
    let sum = bytes.iter().fold(7_u32, |sum, &byte| {
        sum.wrapping_mul(31).wrapping_add(byte.into())
    });
    let mut source = Source::new(sum);
    source.draw(20)
}

#[test]
fn padded_blocks_open_again() {
    let unmask = |seed: &[u8], bytes: &[u8]| -> Vec<u8> {
        let mask = (0..9_u32).flat_map(|n| hash(HASH, &[seed, &n.to_be_bytes()].concat()));
        bytes
            .iter()
            .zip(mask)
            .map(|(byte, mask)| byte ^ mask)
            .collect()
    };
    let (code, message) = run((OAEP, 1024., f64::NAN), &[b"label", b"data"], hash);
    assert_eq!((code, message.len(), message[0]), (BYTES, 128, 0));
    let seed = unmask(&message[21..], &message[1..21]);
    let block = unmask(&seed, &message[21..]);
    assert_eq!(block[..20], hash(HASH, b"label"));
    assert!(block[20..102].iter().all(|&byte| byte == 0));
    assert_eq!(block[102..], *b"\x01data");
    // One bit more than whole bytes leaves the first byte of the modulus empty.
    for (length, head) in [(1024, 0), (1025, 1)] {
        let (code, block) = run((PSS, length.into(), 11.), &[b"digest"], hash);
        assert_eq!(
            (code, block.len(), block[block.len() - 1]),
            (BYTES, 128 + head, 0xbc)
        );
        let digest = &block[block.len() - 21..block.len() - 1];
        let mut salted = unmask(digest, &block[head..block.len() - 21]);
        assert!(block[..head].iter().all(|&byte| byte == 0));
        assert!(head == 1 || block[0] < 0x80);
        salted[0] &= 0x7f;
        let (zeros, salt) = salted.split_at(salted.len() - 11);
        assert_eq!(
            (
                zeros[zeros.len() - 1],
                zeros[..zeros.len() - 1].iter().max()
            ),
            (1, Some(&0))
        );
        assert_eq!(
            *digest,
            hash(HASH, &[&[0; 8], &b"digest"[..], salt].concat())
        );
    }
}
