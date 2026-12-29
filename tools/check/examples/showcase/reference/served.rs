//! Answer a page's requests from the pinned build. Everything else is blocked.
use crate::{
    Result,
    catalog::{Kind, Project},
    chrome::Event,
    files,
    prepare::Build,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use url::Url;

const CONTENT_TYPES: &str = include_str!("../../../../../rules/served-content-types.v1.json");

/// Decodes a URL path. A malformed escape has no file.
pub(super) fn decoded(path: &str) -> Option<String> {
    let mut bytes = path.bytes();
    let mut out = Vec::with_capacity(path.len());
    while let Some(byte) = bytes.next() {
        out.push(if byte == b'%' {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let value = digit(bytes.next()?)? * 16 + digit(bytes.next()?)?;
            u8::try_from(value).ok()?
        } else {
            byte
        });
    }
    String::from_utf8(out).ok()
}

/// A file inside a build directory, with links resolved before the check.
pub(super) fn build_file(directory: &Path, relative: &str) -> Option<PathBuf> {
    let root = directory.canonicalize().ok()?;
    let file = root.join(relative).canonicalize().ok()?;
    (file.starts_with(&root) && file.is_file()).then_some(file)
}

pub(super) struct Served {
    origin: Url,
    document: String,
    html: Option<Vec<u8>>,
    roots: Vec<(&'static str, PathBuf)>,
    types: BTreeMap<String, String>,
}

impl Served {
    pub(super) fn new(spec: &Project, build: &Build, url: &Url, html: &[u8]) -> Result<Self> {
        let mut document = url.clone();
        document.set_fragment(None);
        let mut rules: Value = serde_json::from_str(CONTENT_TYPES)?;
        Ok(Self {
            origin: url.clone(),
            document: document.into(),
            html: Some(html.to_owned()),
            roots: match spec.kind {
                Kind::NextStart => vec![
                    ("/_next/static/", build.build_root.join("static")),
                    ("/", build.project_root.join("public")),
                ],
                Kind::VitePreview => vec![("/", build.build_root.join("client"))],
                Kind::Static => vec![("/", build.build_root.clone())],
            },
            types: serde_json::from_value(rules["extensions"].take())?,
        })
    }

    fn content(&mut self, request: &Value, resource: &Value) -> Option<(Vec<u8>, &str)> {
        let url = Url::parse(request["url"].as_str()?).ok()?;
        if request["method"] != "GET" || url.origin() != self.origin.origin() {
            return None;
        }
        if resource == "Document"
            && url.as_str() == self.document
            && let Some(html) = self.html.take()
        {
            return Some((html, self.types.get(".html")?));
        }
        let file = self.roots.iter().find_map(|(prefix, root)| {
            build_file(root, &decoded(url.path().strip_prefix(prefix)?)?)
        })?;
        let extension = file.extension().and_then(|s| s.to_str()).unwrap_or("");
        let mime = self
            .types
            .get(&format!(".{}", extension.to_ascii_lowercase()))
            .map_or("application/octet-stream", String::as_str);
        Some((files::read(&file).ok()?, mime))
    }

    pub(super) fn answer(&mut self, event: &Event) -> Option<(&'static str, Value)> {
        if event.method != "Fetch.requestPaused" {
            return None;
        }
        let id = &event.params["requestId"];
        Some(
            match self.content(&event.params["request"], &event.params["resourceType"]) {
                Some((body, mime)) => (
                    "Fetch.fulfillRequest",
                    json!({
                        "requestId": id,
                        "responseCode": 200,
                        "responseHeaders": [{"name":"Content-Type","value":mime}],
                        "body": STANDARD.encode(body),
                    }),
                ),
                None => (
                    "Fetch.failRequest",
                    json!({"requestId":id,"errorReason":"BlockedByClient"}),
                ),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Served, build_file, decoded};
    use crate::{chrome::Event, tests::fixture::Checkout};
    use serde_json::{Value, json};

    fn answer(served: &mut Served, method: &str, url: &str, kind: &str) -> (&'static str, Value) {
        let event = Event {
            method: "Fetch.requestPaused".into(),
            params: json!({
                "requestId": "1",
                "request": {"url":url,"method":method},
                "resourceType": kind,
            }),
        };
        served.answer(&event).expect("answer")
    }

    #[test]
    fn only_the_build_answers_and_the_document_is_served_once() {
        let app = Checkout::new();
        app.put("apps/main/dist/app.JS", "built");
        app.put("apps/main/dist/a b.css", "style");
        app.put("apps/main/secret.txt", "private");
        let build = crate::prepare::verify(&app.spec, &app.root).expect("build");
        let url = super::super::address(&app.spec).expect("url");
        let mut served = Served::new(&app.spec, &build, &url, b"frozen").expect("served");
        let base = url.as_str().to_owned();
        let body = |reply: &(&str, Value)| {
            assert_eq!(reply.0, "Fetch.fulfillRequest");
            (
                reply.1["body"].as_str().expect("body").to_owned(),
                reply.1["responseHeaders"][0]["value"]
                    .as_str()
                    .expect("type")
                    .to_owned(),
            )
        };
        let first = answer(&mut served, "GET", &base, "Document");
        assert_eq!(
            body(&first),
            ("ZnJvemVu".into(), "text/html; charset=utf-8".into())
        );
        let script = answer(&mut served, "GET", &format!("{base}app.JS"), "Script");
        assert_eq!(
            body(&script),
            ("YnVpbHQ=".into(), "text/javascript; charset=utf-8".into())
        );
        let style = answer(
            &mut served,
            "GET",
            &format!("{base}a%20b.css"),
            "Stylesheet",
        );
        assert_eq!(body(&style).0, "c3R5bGU=");
        for (method, url) in [
            ("GET", base.clone()),
            ("POST", format!("{base}app.JS")),
            ("GET", format!("{base}missing.js")),
            ("GET", format!("{base}%ZZ")),
            ("GET", format!("{base}..%2fsecret.txt")),
            ("GET", "http://127.0.0.1:1/app.JS".into()),
            ("GET", "https://example.org/app.JS".into()),
        ] {
            assert_eq!(
                answer(&mut served, method, &url, "Document").0,
                "Fetch.failRequest",
                "{method} {url}"
            );
        }
        assert!(
            served
                .answer(&Event {
                    method: "Page.loadEventFired".into(),
                    params: Value::Null
                })
                .is_none()
        );
    }

    #[test]
    fn a_file_outside_the_build_is_not_found() {
        let dir = tempfile::tempdir().expect("directory");
        let root = dir.path().join("dist");
        std::fs::create_dir(&root).expect("root");
        std::fs::write(dir.path().join("secret"), "private").expect("secret");
        std::fs::write(root.join("page"), "public").expect("page");
        assert!(build_file(&root, "page").is_some());
        for name in ["", "../secret", "/etc/hostname", "absent"] {
            assert_eq!(build_file(&root, name), None, "{name}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path().join("secret"), root.join("link")).expect("link");
            assert_eq!(build_file(&root, "link"), None);
        }
        assert_eq!(decoded("/%EA%B0%80"), Some("/가".into()));
        for bad in ["%", "%4", "%zz", "%FF"] {
            assert_eq!(decoded(bad), None);
        }
    }
}
