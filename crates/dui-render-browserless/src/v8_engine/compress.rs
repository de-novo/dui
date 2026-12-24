//! Streaming compression in Rust, for CompressionStream, DecompressionStream and zlib's stream
//! functions: deflate, deflate-raw and gzip both ways through flate2, brotli decompression through
//! brotli-decompressor. Each codec is a number; every write returns what it has produced so far.

use super::bind::{Thrown, bytes_of, set_function, text, throw, uint8_array, whole};
use super::state::host;
use std::io::Write as _;

/// One codec writing into a growing buffer that each call drains.
pub(super) enum Codec {
    Deflate(flate2::write::ZlibEncoder<Vec<u8>>),
    DeflateRaw(flate2::write::DeflateEncoder<Vec<u8>>),
    Gzip(flate2::write::GzEncoder<Vec<u8>>),
    Inflate(flate2::write::ZlibDecoder<Vec<u8>>),
    InflateRaw(flate2::write::DeflateDecoder<Vec<u8>>),
    Gunzip(flate2::write::GzDecoder<Vec<u8>>),
    BrotliDecompress(Box<brotli_decompressor::DecompressorWriter<Vec<u8>>>),
}

impl Codec {
    fn new(kind: &str) -> Option<Self> {
        let level = flate2::Compression::default();
        Some(match kind {
            "deflate" => Self::Deflate(flate2::write::ZlibEncoder::new(Vec::new(), level)),
            "deflate-raw" => {
                Self::DeflateRaw(flate2::write::DeflateEncoder::new(Vec::new(), level))
            }
            "gzip" => Self::Gzip(flate2::write::GzEncoder::new(Vec::new(), level)),
            "inflate" => Self::Inflate(flate2::write::ZlibDecoder::new(Vec::new())),
            "inflate-raw" => Self::InflateRaw(flate2::write::DeflateDecoder::new(Vec::new())),
            "gunzip" => Self::Gunzip(flate2::write::GzDecoder::new(Vec::new())),
            "brotli-decompress" => Self::BrotliDecompress(Box::new(
                brotli_decompressor::DecompressorWriter::new(Vec::new(), 4096),
            )),
            _ => return None,
        })
    }

    /// Writes `bytes` and returns the output produced so far.
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<Vec<u8>> {
        match self {
            Self::Deflate(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::DeflateRaw(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::Gzip(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::Inflate(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::InflateRaw(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::Gunzip(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
            Self::BrotliDecompress(codec) => codec
                .write_all(bytes)
                .map(|()| std::mem::take(codec.get_mut())),
        }
    }

    /// Ends the stream and returns the rest of the output.
    fn finish(self) -> std::io::Result<Vec<u8>> {
        match self {
            Self::Deflate(codec) => codec.finish(),
            Self::DeflateRaw(codec) => codec.finish(),
            Self::Gzip(codec) => codec.finish(),
            Self::Inflate(codec) => codec.finish(),
            Self::InflateRaw(codec) => codec.finish(),
            Self::Gunzip(codec) => codec.finish(),
            Self::BrotliDecompress(codec) => codec
                .into_inner()
                .map_err(|_| std::io::Error::other("unexpected end of brotli data")),
        }
    }
}

fn answer(
    scope: &mut v8::PinScope<'_, '_>,
    rv: &mut v8::ReturnValue<'_>,
    output: std::io::Result<Vec<u8>>,
) {
    match output {
        Ok(bytes) => {
            if let Some(array) = uint8_array(scope, bytes) {
                rv.set(array.into());
            }
        }
        Err(error) => throw(
            scope,
            Thrown::Type,
            &error.to_string(),
            Some("Z_DATA_ERROR"),
        ),
    }
}

/// `codecOpen(kind)`: a new codec's number; kinds are those of [`Codec::new`].
fn open<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let kind = text(scope, args.get(0));
    let Some(codec) = Codec::new(&kind) else {
        return throw(
            scope,
            Thrown::Type,
            &format!("dui's V8 host has no codec {kind}"),
            Some("ERR_INVALID_ARG_VALUE"),
        );
    };
    let Some(host) = host(scope) else { return };
    host.next_codec += 1;
    let id = host.next_codec;
    host.codecs.insert(id, codec);
    rv.set(v8::Number::new(scope, id as f64).into());
}

/// `codecWrite(id, bytes)`: the output so far.
fn write<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let bytes = bytes_of(args.get(1)).unwrap_or_default();
    let output = whole(args.get(0))
        .and_then(|id| {
            host(scope)?
                .codecs
                .get_mut(&id)
                .map(|codec| codec.write(&bytes))
        })
        .unwrap_or_else(|| Err(std::io::Error::other("the codec is closed")));
    answer(scope, &mut rv, output);
}

/// `codecFinish(id)`: the rest of the output; the codec is gone afterwards.
fn finish<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let output = whole(args.get(0))
        .and_then(|id| host(scope)?.codecs.remove(&id).map(Codec::finish))
        .unwrap_or_else(|| Err(std::io::Error::other("the codec is closed")));
    answer(scope, &mut rv, output);
}

/// `codecClose(id)`: drops a codec without output, as a cancelled stream does.
fn close<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    if let Some(id) = whole(args.get(0))
        && let Some(host) = host(scope)
    {
        host.codecs.remove(&id);
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "codecOpen", open);
    set_function(scope, object, "codecWrite", write);
    set_function(scope, object, "codecFinish", finish);
    set_function(scope, object, "codecClose", close);
}
