//! Package only the public, anonymous responses referenced by saved HTML.
//! No network, JavaScript runtime, or project build is involved.
mod document;
mod headers;
mod scripts;

use crate::Result;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
use url::Url;

const DOCUMENT_LIMIT: usize = 16 * 1024 * 1024;
const PACKAGE_LIMIT: usize = 64 * 1024 * 1024;
const MISSING: &str = "Missing, linked or oversized capture input";

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let info = path.symlink_metadata().map_err(|_| MISSING)?;
    if !info.is_file() || info.len() > limit as u64 {
        return Err(MISSING.into());
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    File::open(path)?
        .take(info.len() + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != info.len() {
        return Err("Capture size changed".into());
    }
    Ok(bytes)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    url: String,
    final_url: String,
    redirected: bool,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access_control_allow_origin: Option<String>,
    sha256: String,
    #[serde(skip)]
    digest: [u8; 32],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    version: u8,
    html_sha256: &'a str,
    responses: Vec<&'a Response>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    documents: usize,
    requests: usize,
    with_integrity: usize,
    distinct_urls: usize,
    files: usize,
}

#[derive(Default)]
struct Package {
    files: BTreeMap<String, Vec<u8>>,
    seen: BTreeMap<Url, Response>,
    bytes: usize,
    summary: Summary,
}

impl Package {
    fn add(&mut self, name: String, bytes: Vec<u8>) -> Result {
        if let Some(previous) = self.files.get(&name) {
            if previous != &bytes {
                return Err("Incompatible document bindings".into());
            }
            return Ok(());
        }
        if bytes.len() > PACKAGE_LIMIT - self.bytes {
            return Err("Package byte limit".into());
        }
        self.bytes += bytes.len();
        self.files.insert(name, bytes);
        Ok(())
    }

    fn capture(&mut self, root: &Path, url: &Url) -> Result {
        if self.seen.contains_key(url) {
            return Ok(());
        }
        let address = url.as_str().as_bytes();
        let key = root.join(format!("{:x}", Sha256::digest(address)));
        if read(&key.with_extension("url"), 8192)? != address {
            return Err("Capture URL mismatch".into());
        }
        let fields = headers::parse(&read(&key.with_extension("headers"), 65_536)?)?;
        let bytes = read(
            &key.with_extension("body"),
            scripts::MAX_BODY.min(PACKAGE_LIMIT - self.bytes),
        )?;
        fields.check_length(bytes.len())?;
        let digest = Sha256::digest(&bytes);
        let sha256 = format!("{digest:x}");
        self.add(format!("{sha256}.js"), bytes)?;
        self.seen.insert(
            url.clone(),
            Response {
                url: url.to_string(),
                final_url: url.to_string(),
                redirected: false,
                status: 200,
                content_type: fields.content_type,
                access_control_allow_origin: fields.allow_origin,
                sha256,
                digest: digest.into(),
            },
        );
        Ok(())
    }

    fn page(&mut self, root: &Path, location: &str, file: &Path) -> Result {
        let page = Url::parse(location).map_err(|_| "Invalid URL")?;
        scripts::check_page(&page)?;
        let bytes = read(file, DOCUMENT_LIMIT)?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let requests = document::requests(scripts::decode_utf8(&bytes)?, &page, |url| {
            self.capture(root, url)
        })?;
        scripts::check_request_count(requests.len())?;

        // Preserve first request order, including across pages that share a body.
        let mut listed = BTreeSet::new();
        let records: Vec<_> = requests
            .iter()
            .filter(|(url, _)| listed.insert(url))
            .map(|(url, _)| &self.seen[url])
            .collect();
        let manifest = Manifest {
            version: 1,
            html_sha256: &hash,
            responses: records,
        };
        let binding = serde_json::to_vec(&manifest)?;
        if binding.len() > scripts::MAX_MANIFEST {
            return Err("Script package limit".into());
        }
        for record in manifest.responses {
            scripts::check_response(
                record.content_type.as_deref(),
                record.access_control_allow_origin.as_deref(),
            )?;
        }
        let mut bodies = scripts::DocumentBodies::default();
        for (url, attrs) in &requests {
            scripts::check_request(attrs, url)?;
            let record = &self.seen[url];
            bodies.check_body(
                attrs,
                record.digest,
                &self.files[&format!("{}.js", record.sha256)],
            )?;
            self.summary.with_integrity += usize::from(attrs.contains_key("integrity"));
        }
        self.add(format!("{hash}.json"), binding)?;
        self.summary.documents += 1;
        self.summary.requests += requests.len();
        Ok(())
    }

    fn write_files(&self, dest: &Path) -> Result {
        // Bodies precede every manifest that can refer to them.
        for extension in [".js", ".json"] {
            for (name, bytes) in self.files.iter().filter(|(n, _)| n.ends_with(extension)) {
                let mut options = OpenOptions::new();
                #[cfg(unix)]
                std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
                options
                    .create_new(true)
                    .write(true)
                    .open(dest.join(name))?
                    .write_all(bytes)?;
            }
        }
        Ok(())
    }

    fn publish(mut self, dest: &Path) -> Result<Summary> {
        let mut directory = DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
        directory.create(dest)?;
        if let Err(error) = self.write_files(dest) {
            let _ = fs::remove_dir_all(dest);
            return Err(error);
        }
        self.summary.distinct_urls = self.seen.len();
        self.summary.files = self.files.len();
        Ok(self.summary)
    }
}

pub(super) fn run(args: &[String]) -> Result {
    const USAGE: &str = "usage: package-viewer-scripts CAPTURES NEW_DIR URL HTML [URL HTML ...]";
    let [captures, dest, pairs @ ..] = args else {
        return Err(USAGE.into());
    };
    if captures.is_empty() || dest.is_empty() || pairs.is_empty() || !pairs.len().is_multiple_of(2)
    {
        return Err(USAGE.into());
    }
    if pairs.len() > 2048 {
        return Err("Expected 1 to 1024 documents".into());
    }
    let root = Path::new(captures).canonicalize()?;
    let mut package = Package::default();
    for [url, file] in pairs.as_chunks::<2>().0 {
        package.page(&root, url, Path::new(file))?;
    }
    let summary = package.publish(Path::new(dest))?;
    println!("{}", serde_json::to_string(&summary)?);
    Ok(())
}
