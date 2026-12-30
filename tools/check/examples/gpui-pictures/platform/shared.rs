//! Shared by native-map proof tests and the Flutter replay example.
//! Preserve key order through native conversion. Only the converter needs a live host.
use serde_json::Value;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[path = "content.rs"]
pub mod content;
#[path = "json.rs"]
pub mod json;
#[path = "native.rs"]
pub mod native;
#[path = "styles.rs"]
pub mod styles;

fn dimensions(bytes: &[u8]) -> Result<(usize, usize)> {
    let reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    let (width, height) = reader.info().size();
    Ok((width as usize, height as usize))
}

pub fn trees<'a>(
    repo: &Path,
    platform: &str,
    inputs: impl IntoIterator<Item = &'a Value>,
) -> Result<Vec<Value>> {
    let native = native::Native::new(repo);
    let styles = styles::Styles {
        repo,
        native: &native,
        dimensions,
    };
    inputs
        .into_iter()
        .map(|case| {
            let input = json::parse(&case.to_string())?;
            let tree = styles.fact_tree(platform, &input, None)?;
            Ok(serde_json::from_str(&tree.text())?)
        })
        .collect()
}
