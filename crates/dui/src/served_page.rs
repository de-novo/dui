//! The page of a running local server, saved as the document an execution starts from.

use crate::{browserless_expand::ExecuteOptions, loopback};
use std::{fs, path::PathBuf};
use url::{Position, Url};

/// The origin of `server`, which must be an http server on this computer.
pub(crate) fn local_origin(server: &str) -> Result<Url, String> {
    let url = Url::parse(server).map_err(|error| error.to_string())?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if url.scheme() != "http" || !local {
        return Err("expected the http origin of a server on this computer".to_owned());
    }
    url.join("/").map_err(|error| error.to_string())
}

/// The folder keeps what the server answers as long as the results that name its files are used.
pub(crate) struct ServedPage {
    directory: tempfile::TempDir,
    html: PathBuf,
    url: Url,
}

impl ServedPage {
    /// Reads what the server answers for `route`.
    pub(crate) fn open(origin: &Url, route: &str) -> Result<Self, String> {
        let url = origin.join(route).map_err(|error| error.to_string())?;
        if url.origin() != origin.origin() {
            return Err(format!("{route} is not a page of {origin}"));
        }
        let target = &url[Position::BeforePath..Position::AfterQuery];
        let port = url.port().unwrap_or(80);
        let page = loopback::get(port, target, "document").map_err(|error| error.to_string())?;
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let html = directory.path().join("index.html");
        fs::write(&html, page.body).map_err(|error| error.to_string())?;
        Ok(Self {
            directory,
            html,
            url,
        })
    }

    /// Makes the page the document that `options` execute.
    pub(crate) fn select(&self, options: &mut ExecuteOptions) {
        options.enabled = true;
        options.served = true;
        options.artifact_root = Some(self.directory.path().to_owned());
        options.html = Some(self.html.clone());
        options.base_url = Some(self.url.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_http_server_on_this_computer_is_followed() {
        for server in [
            "http://localhost:5173",
            "http://127.0.0.1:3000/app",
            "http://[::1]:8080",
        ] {
            assert_eq!(local_origin(server).expect("local").path(), "/");
        }
        for server in [
            "https://localhost:5173",
            "http://example.org",
            "http://localhost.example.org",
            "file:///etc/hosts",
            "localhost:5173",
        ] {
            assert!(local_origin(server).is_err(), "{server}");
        }
    }

    #[test]
    fn a_route_never_leaves_the_server() {
        let origin = local_origin("http://127.0.0.1:9").expect("local");
        let page = ServedPage::open(&origin, "//example.org/settings");
        assert!(page.is_err_and(|reason| reason.contains("is not a page of")));
    }
}
