//! Keeps the pictures that a running server gave a page. Its address says nothing about a file: a
//! server also makes pictures on request, as `/_image?href=…` or `/_next/image?url=…`.

use serde_json::{Value, json};
use std::{fs, io::Read as _, path::Path};

/// Where the digest of a kept picture stands in the evidence of its element.
pub(super) const DIGEST: &str = "sha256";

/// Stores the bytes behind each loaded picture of `output` under their digest, and writes that
/// digest into the evidence of the picture. `root` is the folder where the run kept the answers of
/// the server. A picture that cannot be kept stays without a digest.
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
    for (image, digest) in images.zip(kept) {
        if let (Some(image), Some(digest)) = (image.as_object_mut(), digest) {
            image.insert(DIGEST.into(), json!(digest));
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

    /// The server can have answered one address twice. The digest belongs to the last answer.
    fn keep(&self, url: &str, folder: &Path) -> Option<&'a str> {
        let url = self.absolute(url)?;
        let is_same = |other: &str| self.absolute(other).as_ref() == Some(&url);
        let (_, digest) = self.digests.iter().rfind(|(other, _)| is_same(other))?;
        let answers = self.files.iter().rev().filter(|(other, _)| is_same(other));
        for (_, file) in answers {
            if let Some(bytes) = read(Path::new(file), folder)
                && dui_built_css::remote::store_blob(digest, &bytes).is_ok()
            {
                return Some(digest);
            }
        }
        None
    }
}

/// An answer in `folder` that is not larger than a picture may be.
fn read(file: &Path, folder: &Path) -> Option<Vec<u8>> {
    let limit = crate::expand_image_assets::MAX_IMAGE_BYTES;
    let file = file.canonicalize().ok()?;
    let file = file
        .starts_with(folder)
        .then(|| fs::File::open(file))?
        .ok()?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}
