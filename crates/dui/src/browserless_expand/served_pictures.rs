//! Keeps the pictures that a running server gave a page. Its address says nothing about a file: a
//! server also makes pictures on request, as `/_image?href=…` or `/_next/image?url=…`.

use serde_json::{Value, json};
use std::{fs, io::Read as _, path::Path};

/// Where the digest of a kept picture stands in the evidence of its element.
pub(super) const DIGEST: &str = "sha256";
/// Where the reason stands for which an answered picture was not kept.
pub(super) const NOT_KEPT: &str = "notKept";

/// Stores the bytes behind each loaded picture of `output` under their digest, and writes that
/// digest into the evidence of the picture. `root` is the folder where the run kept the answers of
/// the server. A picture that cannot be kept gets the reason instead.
pub(super) fn keep(output: &mut Value, root: &Path, page: &str) {
    let Ok(folder) = root.join("served").canonicalize() else {
        return;
    };
    let answers = Answers::of(output, page);
    let kept: Vec<_> = (output["images"].as_array().into_iter().flatten())
        .map(|image| {
            let loaded = image["status"] == "loaded";
            let url = image["url"].as_str().filter(|_| loaded)?;
            answers.keep(url, &folder)
        })
        .collect();
    let images = output["images"].as_array_mut().into_iter().flatten();
    for (image, kept) in images.zip(kept) {
        if let (Some(image), Some(kept)) = (image.as_object_mut(), kept) {
            let (key, value) = match kept {
                Ok(digest) => (DIGEST, json!(digest)),
                Err(reason) => (NOT_KEPT, json!(reason)),
            };
            image.insert(key.into(), value);
        }
    }
}

/// The picture answers of the server, by their absolute address.
struct Answers<'a> {
    page: Option<url::Url>,
    digests: Vec<(&'a str, &'a str)>,
    files: Vec<(&'a str, &'a str)>,
}

impl<'a> Answers<'a> {
    fn of(output: &'a Value, page: &str) -> Self {
        let pairs = |list: &'a Value, kind: &str, wanted: &str, second: &str| {
            let list = list.as_array().into_iter().flatten();
            list.filter(|one| one[kind] == wanted)
                .filter_map(|one| Some((one["url"].as_str()?, one[second].as_str()?)))
                .collect()
        };
        Self {
            page: url::Url::parse(page).ok(),
            digests: pairs(&output["served"]["inputs"], "destination", "image", DIGEST),
            files: pairs(&output["network"]["answered"], "type", "img", "file"),
        }
    }

    fn absolute(&self, url: &str) -> Option<url::Url> {
        let mut url = self.page.as_ref()?.join(url).ok()?;
        url.set_fragment(None);
        Some(url)
    }

    /// The digest of the kept picture at `url`, or why it was not kept. `None` when the server
    /// answered no such picture. It can have answered one address twice, and the digest belongs to
    /// the last answer.
    fn keep(&self, url: &str, folder: &Path) -> Option<Result<String, String>> {
        let url = self.absolute(url)?;
        let is_same = |other: &str| self.absolute(other).as_ref() == Some(&url);
        let (_, digest) = self.digests.iter().rfind(|(other, _)| is_same(other))?;
        let mut reason = "its answer is not there any more".to_owned();
        for (_, file) in self.files.iter().rev().filter(|(other, _)| is_same(other)) {
            let stored = read(Path::new(file), folder)
                .and_then(|bytes| dui_built_css::remote::store_blob(digest, &bytes));
            match stored {
                Ok(()) => return Some(Ok((*digest).to_owned())),
                Err(error) => reason = error,
            }
        }
        Some(Err(reason))
    }
}

/// An answer in `folder` that is not larger than a picture may be. No error names the file.
fn read(file: &Path, folder: &Path) -> Result<Vec<u8>, String> {
    let limit = crate::expand_image_assets::MAX_IMAGE_BYTES;
    let file = file.canonicalize().map_err(|error| error.to_string())?;
    if !file.starts_with(folder) {
        return Err("its answer is outside the folder of the run".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("it is larger than {} MiB", limit / (1024 * 1024)));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture over the limit says why it is missing, and names no folder.
    #[test]
    fn a_picture_that_is_too_large_says_so() {
        let root = tempfile::tempdir().expect("a folder");
        let folder = root.path().join("served");
        fs::create_dir(&folder).expect("the folder of the answers");
        let file = folder.join("picture");
        let bytes = vec![0; crate::expand_image_assets::MAX_IMAGE_BYTES as usize + 1];
        fs::write(&file, bytes).expect("an answer");
        let url = "http://localhost:4321/_image?href=a";
        let mut output = json!({
            "images": [
                {"url": "/_image?href=a", "status": "loaded"},
                {"url": "/_image?href=b", "status": "loaded"},
            ],
            "served": {"inputs": [{"url": url, "destination": "image", "sha256": "0"}]},
            "network": {"answered": [{"url": url, "type": "img", "file": file}]},
        });
        keep(&mut output, root.path(), "http://localhost:4321/");
        assert_eq!(output["images"][0][NOT_KEPT], "it is larger than 8 MiB");
        assert_eq!(output["images"][0].get(DIGEST), None);
        // Nothing is said about a picture that the server did not answer.
        assert_eq!(output["images"][1].get(NOT_KEPT), None);
    }
}
