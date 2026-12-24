//! Bytes in, bytes out: hashes, compression and text encodings, done in Rust.

use super::bind::{Thrown, bytes_of, set_function, string, text, throw, uint8_array};
use sha2::Digest as _;
use std::io::Read as _;

/// The bytes of argument `index`: a typed array as is, any other value as UTF-8 text.
fn input(
    scope: &mut v8::PinScope<'_, '_>,
    args: &v8::FunctionCallbackArguments<'_>,
    index: i32,
) -> Vec<u8> {
    let value = args.get(index);
    bytes_of(value).unwrap_or_else(|| text(scope, value).into_bytes())
}

fn answer_bytes(scope: &mut v8::PinScope<'_, '_>, rv: &mut v8::ReturnValue<'_>, bytes: Vec<u8>) {
    if let Some(array) = uint8_array(scope, bytes) {
        rv.set(array.into());
    }
}

/// `digest(algorithm, data)`: the digest bytes of SHA-256, SHA-384 or SHA-512.
fn digest<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let algorithm = text(scope, args.get(0)).to_ascii_uppercase();
    let data = input(scope, &args, 1);
    let digest = match algorithm.as_str() {
        "SHA-256" => sha2::Sha256::digest(data).to_vec(),
        "SHA-384" => sha2::Sha384::digest(data).to_vec(),
        "SHA-512" => sha2::Sha512::digest(data).to_vec(),
        other => {
            return throw(
                scope,
                Thrown::Error,
                &format!("dui's V8 host has no digest {other}"),
                Some("ERR_CRYPTO_INVALID_DIGEST"),
            );
        }
    };
    answer_bytes(scope, &mut rv, digest);
}

/// `inflate(data, raw)`: zlib or raw deflate data, decompressed.
fn inflate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let data = input(scope, &args, 0);
    let decoded = if args.get(1).boolean_value(scope) {
        miniz_oxide::inflate::decompress_to_vec(&data)
    } else {
        miniz_oxide::inflate::decompress_to_vec_zlib(&data)
    };
    match decoded {
        Ok(bytes) => answer_bytes(scope, &mut rv, bytes),
        Err(error) => throw(
            scope,
            Thrown::Error,
            &format!("incorrect data check: {error}"),
            Some("Z_DATA_ERROR"),
        ),
    }
}

/// `deflate(data, level)`: zlib data at `level` (0 to 9).
fn deflate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let data = input(scope, &args, 0);
    let level = super::bind::whole(args.get(1)).map_or(6, |level| level.min(9) as u8);
    let encoded = miniz_oxide::deflate::compress_to_vec_zlib(&data, level);
    answer_bytes(scope, &mut rv, encoded);
}

fn brotli_decompress<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let data = input(scope, &args, 0);
    let mut decoded = Vec::new();
    match brotli_decompressor::Decompressor::new(data.as_slice(), 4096).read_to_end(&mut decoded) {
        Ok(_) => answer_bytes(scope, &mut rv, decoded),
        Err(error) => throw(
            scope,
            Thrown::Error,
            &format!("Decompression failed: {error}"),
            Some("ERR_BROTLI_DECOMPRESSION_FAILED"),
        ),
    }
}

/// `encodeText(text)`: UTF-8 bytes; lone surrogates become U+FFFD, as TextEncoder does.
fn encode_text<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let bytes = text(scope, args.get(0)).into_bytes();
    answer_bytes(scope, &mut rv, bytes);
}

/// The characters of windows-1252 at 0x80 to 0x9F, from the WHATWG Encoding index; the other
/// bytes are their own code points.
const WINDOWS_1252_HIGH: [u16; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => char::from_u32(u32::from(WINDOWS_1252_HIGH[usize::from(byte - 0x80)]))
            .unwrap_or(char::REPLACEMENT_CHARACTER),
        other => char::from(other),
    }
}

/// Node's limit above which text decoded from bytes becomes an external string (`EXTERN_APEX`).
const EXTERNAL_FROM: usize = 0xFBEE9;

/// Large decoded text as Node keeps it: outside the JS heap, one byte per character when every
/// character fits, else two. Script sources read from files are such text.
fn external_string<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    decoded: &str,
) -> Option<v8::Local<'s, v8::String>> {
    if decoded.len() <= EXTERNAL_FROM {
        return None;
    }
    if decoded.is_ascii() {
        return v8::String::new_external_onebyte(scope, decoded.as_bytes().into());
    }
    let latin1: Option<Vec<u8>> = decoded
        .chars()
        .map(|c| u8::try_from(u32::from(c)).ok())
        .collect();
    match latin1 {
        Some(bytes) => v8::String::new_external_onebyte(scope, bytes.into_boxed_slice()),
        None => v8::String::new_external_twobyte(scope, decoded.encode_utf16().collect()),
    }
}

/// `decodeText(bytes, encoding, fatal)`: text of UTF-8, UTF-16, Latin-1 or windows-1252 bytes.
fn decode_text<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let bytes = bytes_of(args.get(0)).unwrap_or_default();
    let encoding = text(scope, args.get(1));
    let fatal = args.get(2).boolean_value(scope);
    let decoded = match encoding.as_str() {
        "utf-8" if fatal => match String::from_utf8(bytes) {
            Ok(decoded) => decoded,
            Err(_) => {
                return throw(
                    scope,
                    Thrown::Type,
                    "The encoded data was not valid for encoding utf-8",
                    Some("ERR_ENCODING_INVALID_ENCODED_DATA"),
                );
            }
        },
        "utf-8" => String::from_utf8_lossy(&bytes).into_owned(),
        "utf-16le" | "utf-16be" => {
            let little = encoding == "utf-16le";
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| {
                    if little {
                        u16::from_le_bytes(*pair)
                    } else {
                        u16::from_be_bytes(*pair)
                    }
                })
                .collect();
            let mut decoded = String::from_utf16_lossy(&units);
            if bytes.len() % 2 == 1 {
                decoded.push(char::REPLACEMENT_CHARACTER);
            }
            decoded
        }
        "latin1" => bytes.iter().map(|byte| char::from(*byte)).collect(),
        "windows-1252" => bytes.iter().map(|byte| windows_1252(*byte)).collect(),
        other => {
            return throw(
                scope,
                Thrown::Range,
                &format!("The \"{other}\" encoding is not supported"),
                Some("ERR_ENCODING_NOT_SUPPORTED"),
            );
        }
    };
    if let Some(external) = external_string(scope, &decoded) {
        rv.set(external.into());
    } else {
        rv.set(string(scope, &decoded).into());
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "digest", digest);
    set_function(scope, object, "inflate", inflate);
    set_function(scope, object, "deflate", deflate);
    set_function(scope, object, "brotliDecompress", brotli_decompress);
    set_function(scope, object, "encodeText", encode_text);
    set_function(scope, object, "decodeText", decode_text);
}
