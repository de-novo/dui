//! The page of a running local server, saved as the document an execution starts from.

use crate::{
    browserless_expand::ExecuteOptions,
    loopback::{self, Server},
};
use dui_ports::TimeZone;
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};
use url::{Position, Url};

/// The origin of `server`, which must be an http server on this computer.
pub(crate) fn local_origin(server: &str) -> Result<Url, String> {
    let url = Url::parse(server).map_err(|error| error.to_string())?;
    if url.scheme() != "http" || server_at(&url).is_none() {
        return Err("expected the http origin of a server on this computer".to_owned());
    }
    url.join("/").map_err(|error| error.to_string())
}

/// The server that `url` names; nothing when it is not on this computer.
pub(crate) fn server_at(url: &Url) -> Option<Server> {
    Server::named(url.host_str()?, url.port_or_known_default()?)
}

/// The folder keeps what the server answers as long as the results that name its files are used.
pub(crate) struct ServedPage {
    directory: tempfile::TempDir,
    html: PathBuf,
    url: Url,
    missing: Option<MissingPage>,
}

/// The address of a page that the server answered with status 404.
#[derive(Clone)]
pub(crate) struct MissingPage(Url);

impl MissingPage {
    /// Whether the server has the page now.
    pub(crate) fn is_there(&self, cancel: &AtomicBool) -> bool {
        let target = &self.0[Position::BeforePath..Position::AfterQuery];
        server_at(&self.0)
            .and_then(|server| loopback::get_page(server, target, Some(cancel)).ok())
            .is_some_and(|page| page.status != 404)
    }
}

impl ServedPage {
    /// A live route can be superseded before the server sends any HTML.
    pub(crate) fn open(origin: &Url, route: &str, cancel: &AtomicBool) -> Result<Self, String> {
        Self::read(origin, route, None, Some(cancel))
    }

    pub(crate) fn open_with_limits(
        origin: &Url,
        route: &str,
        limits: Option<loopback::Limits>,
    ) -> Result<Self, String> {
        Self::read(origin, route, limits, None)
    }

    fn read(
        origin: &Url,
        route: &str,
        limits: Option<loopback::Limits>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Self, String> {
        let url = origin.join(route).map_err(|error| error.to_string())?;
        if limits.is_some() && (!url.username().is_empty() || url.password().is_some()) {
            return Err("a replay server must have no embedded credentials".into());
        }
        if url.origin() != origin.origin() {
            return Err(format!("{route} is not a page of {origin}"));
        }
        let target = &url[Position::BeforePath..Position::AfterQuery];
        let server = server_at(&url).ok_or("no server on this computer")?;
        let page = match limits {
            Some(_) => loopback::get_with_limits(server, target, "document", limits),
            None => loopback::get_page(server, target, cancel),
        };
        let page = page.map_err(|error| error.to_string())?;
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let html = directory.path().join("index.html");
        fs::write(&html, page.body).map_err(|error| error.to_string())?;
        Ok(Self {
            directory,
            html,
            missing: (page.status == 404).then(|| MissingPage(url.clone())),
            url,
        })
    }

    /// The page that the server does not have, when this one only says so.
    pub(crate) fn missing(&self) -> Option<&MissingPage> {
        self.missing.as_ref()
    }

    /// Makes the page the document that `options` execute.
    pub(crate) fn select(&self, options: &mut ExecuteOptions) {
        options.enabled = true;
        options.served = true;
        options.is_missing_page = self.missing.is_some();
        options.served_address = server_at(&self.url).and_then(|server| server.address());
        options.time_zone = TimeZone::Computer;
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
        let page = ServedPage::open(&origin, "//example.org/settings", &AtomicBool::new(false));
        assert!(page.is_err_and(|reason| reason.contains("is not a page of")));
    }
}
