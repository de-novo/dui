//! Populate a private, disposable cache before offline Pages expansion.
use dui_built_css::remote::{self, RequestMode};
use serde_json::Value;

fn verify(pin: &Value, response: &remote::RemoteResource) -> Result<(), String> {
    if response.status != 200
        || response.url != response.final_url
        || pin["url"] != response.url
        || pin["sha256"] != response.sha256
        || pin["bytes"] != response.bytes.len()
        || !matches!(
            response.content_type.as_deref(),
            Some("image/jpeg" | "image/png" | "image/webp")
        )
    {
        return Err("Pages image did not match the pinned response".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let pins: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/showcase/public-images.json"
    ))
    .map_err(|e| e.to_string())?;
    let cache = std::env::var_os("DUI_REMOTE_CACHE").ok_or("missing private cache directory")?;
    if !std::path::Path::new(&cache).is_dir() {
        return Err("missing private cache directory".into());
    }
    for pin in pins {
        let url = pin["url"]
            .as_str()
            .filter(|url| url.starts_with("https://"))
            .ok_or("expected HTTPS")?;
        let bytes = pin["bytes"]
            .as_u64()
            .filter(|n| (1..=8 * 1024 * 1024).contains(n))
            .ok_or("invalid image size")?;
        let response = remote::fetch(url, bytes, RequestMode::NoCors)?;
        verify(&pin, &response)?;
        println!(
            "Verified private Pages image {} bytes {}",
            bytes, response.sha256
        );
    }
    Ok(())
}
