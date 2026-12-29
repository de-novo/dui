//! Read only the pinned sources. An explicit directory never falls back to a download.
use crate::{Result, pins};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::PathBuf, time::Duration};

const MAX_BYTES: u64 = 8 * 1024 * 1024;

pub(super) enum Inputs {
    Local(PathBuf),
    Remote(ureq::Agent),
}

impl Inputs {
    pub(super) fn new(dir: Option<PathBuf>) -> Self {
        if let Some(dir) = dir {
            return Self::Local(dir);
        }
        let agent = ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into();
        Self::Remote(agent)
    }

    pub(super) fn read(&self, file: &str, expected: &str) -> Result<String> {
        let bytes = match self {
            Self::Local(dir) => {
                let path = dir.join(file);
                let src = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                if !src.metadata()?.is_file() {
                    return Err(format!("expected file {}", path.display()).into());
                }
                let mut data = Vec::new();
                src.take(MAX_BYTES + 1).read_to_end(&mut data)?;
                if data.len() as u64 > MAX_BYTES {
                    return Err(format!("{file} exceeds {MAX_BYTES} bytes").into());
                }
                data
            }
            Self::Remote(agent) => {
                let gitiles = file.ends_with("dict.txt");
                let url = if gitiles {
                    format!(
                        "https://chromium.googlesource.com/chromium/deps/icu/+/{}/source/data/brkitr/dictionaries/{file}?format=TEXT",
                        pins::ICU
                    )
                } else {
                    format!(
                        "https://raw.githubusercontent.com/hyphenation/tex-hyphen/{}/hyph-utf8/tex/generic/hyph-utf8/patterns/tex/{file}",
                        pins::TEX
                    )
                };
                let data = agent
                    .get(&url)
                    .call()
                    .and_then(|mut response| {
                        response
                            .body_mut()
                            .with_config()
                            .limit(MAX_BYTES)
                            .read_to_vec()
                    })
                    .map_err(|e| format!("{url}: {e}"))?;
                if gitiles {
                    STANDARD.decode(data.trim_ascii())?
                } else {
                    data
                }
            }
        };
        let actual = format!("{:x}", Sha256::digest(&bytes));
        if actual != expected {
            return Err(format!("{file} has sha256 {actual}, expected {expected}").into());
        }
        Ok(String::from_utf8(bytes)?)
    }
}
