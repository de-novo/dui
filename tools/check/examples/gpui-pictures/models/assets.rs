use super::{HashMap, Path, Result, Value, fs, safe};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use sha2::{Digest, Sha256};

fn decode(data: &str) -> Result<Vec<u8>> {
    let mut bytes = data.bytes();
    let mut result = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || {
                bytes
                    .next()
                    .and_then(|b| char::from(b).to_digit(16))
                    .ok_or("invalid percent escape")
            };
            result.push((digit()? * 16 + digit()?) as u8);
        } else {
            result.push(byte);
        }
    }
    std::str::from_utf8(&result)?;
    Ok(result)
}

fn extract(src: &str, dir: &Path) -> Result<Option<String>> {
    let Some(data) = src.strip_prefix("data:image/") else {
        return Ok(None);
    };
    let Some(ext) = ["svg", "png", "jpeg"]
        .into_iter()
        .find(|ext| data.starts_with(*ext))
    else {
        return Ok(None);
    };
    let (header, body) = data.split_once(',').ok_or("missing image data separator")?;
    let bytes = if header.ends_with(";base64") {
        let encoded = body.split_ascii_whitespace().collect::<String>();
        STANDARD
            .decode(&encoded)
            .or_else(|_| STANDARD_NO_PAD.decode(&encoded))?
    } else {
        decode(body)?
    };
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let name = format!("asset-{}.{ext}", &digest[..16]);
    fs::write(dir.join(&name), bytes)?;
    Ok(Some(name))
}

pub(super) fn images(value: &mut Value, dir: &Path) -> Result<()> {
    if let Some(src) = value.pointer_mut("/props/assetSrc/value")
        && let Some(text) = src.as_str()
        && let Some(name) = extract(text, dir)?
    {
        *src = Value::String(name);
    }
    match value {
        Value::Array(items) => {
            for item in items {
                images(item, dir)?;
            }
        }
        Value::Object(items) => {
            for item in items.values_mut() {
                images(item, dir)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

fn array(value: &Value) -> Result<&[Value]> {
    if value.is_null() {
        return Ok(&[]);
    }
    Ok(value.as_array().ok_or("expected font array")?)
}

type Fonts = HashMap<String, Vec<u8>>;
pub(super) fn fonts(
    model: &Value,
    fixtures: &Path,
    dir: &Path,
    cache: &mut Option<Fonts>,
) -> Result<()> {
    for face in array(&model["documentStyle"]["fontFaces"])? {
        if !face.is_object() {
            return Err("expected font face object".into());
        }
        for source in array(&face["sources"])? {
            if source["kind"] != "asset" {
                continue;
            }
            let asset = safe(source["asset"].as_str().ok_or("missing font asset")?)?;
            let hash = source["sha256"].as_str().ok_or("missing font digest")?;
            if cache.is_none() {
                let mut fonts = Fonts::new();
                for entry in fs::read_dir(fixtures.join("cell-fonts"))? {
                    let path = entry?.path();
                    if path.extension().is_some_and(|ext| ext == "ttf") {
                        let bytes = fs::read(path)?;
                        fonts.insert(format!("{:x}", Sha256::digest(&bytes)), bytes);
                    }
                }
                *cache = Some(fonts);
            }
            let target = dir.join(asset);
            if let Some(bytes) = cache.as_ref().and_then(|fonts| fonts.get(hash))
                && !target.try_exists()?
            {
                fs::write(target, bytes)?;
            }
        }
    }
    Ok(())
}
