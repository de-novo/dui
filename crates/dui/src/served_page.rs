//! The page of a running local server, saved as the document an execution starts from.

use crate::{
    browserless_expand::ExecuteOptions,
    loopback::{self, Failure, Server},
};
use dui_ports::TimeZone;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool, time::SystemTime};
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
    answer: Value,
}

/// The address of a page that the server answered with status 404.
#[derive(Clone)]
pub(crate) struct MissingPage(Url);

impl MissingPage {
    /// Whether the server has the page now. This asks for a document: see `Inner::wait_for_quiet`.
    pub(crate) fn is_there(&self, cancel: &AtomicBool) -> bool {
        let target = &self.0[Position::BeforePath..Position::AfterQuery];
        server_at(&self.0)
            .and_then(|server| loopback::get_page(server, target, Some(cancel)).ok())
            .is_some_and(|page| page.status != 404)
    }
}

impl ServedPage {
    /// A live route can be superseded before the server sends any HTML.
    pub(crate) fn open(origin: &Url, route: &str, cancel: &AtomicBool) -> Result<Self, Failure> {
        Self::read(origin, route, None, Some(cancel))
    }

    pub(crate) fn open_with_limits(
        origin: &Url,
        route: &str,
        limits: Option<loopback::Limits>,
    ) -> Result<Self, String> {
        Self::read(origin, route, limits, None).map_err(|failure| failure.to_string())
    }

    fn read(
        origin: &Url,
        route: &str,
        limits: Option<loopback::Limits>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Self, Failure> {
        let url = origin.join(route).map_err(refusal)?;
        if limits.is_some() && (!url.username().is_empty() || url.password().is_some()) {
            return Err(refusal("a replay server must have no embedded credentials"));
        }
        if url.origin() != origin.origin() {
            return Err(refusal(format!("{route} is not a page of {origin}")));
        }
        let (body, answer) = ask(&url, limits, cancel)?;
        let directory = tempfile::tempdir().map_err(refusal)?;
        let page = Self {
            html: directory.path().join("index.html"),
            directory,
            url,
            answer,
        };
        page.keep(&body, &page.answer).map_err(refusal)?;
        Ok(page)
    }

    /// The page that the server does not have, when this one only says so.
    pub(crate) fn missing(&self) -> Option<MissingPage> {
        (self.answer["status"] == 404).then(|| MissingPage(self.url.clone()))
    }

    /// The document as the last execution had it from the server, or the first answer before any.
    pub(crate) fn text(&self) -> Option<Vec<u8>> {
        fs::read(&self.html).ok()
    }

    /// Has the page run with this document. Without this, its process asks the server once more,
    /// which not every server may be asked at that time.
    pub(crate) fn give(&self) -> Result<(), String> {
        let given = self.html.with_extension("html.answer");
        fs::copy(self.origin(), given)
            .map(drop)
            .map_err(|error| error.to_string())
    }

    /// Where it is kept how the server answered for the document that is here now: the first
    /// answer, or that of the execution which asked last.
    fn origin(&self) -> PathBuf {
        self.html.with_extension("html.from")
    }

    fn keep(&self, body: &[u8], answer: &Value) -> Result<(), String> {
        fs::write(&self.html, body)
            .and_then(|()| fs::write(self.origin(), answer.to_string()))
            .map_err(|error| error.to_string())
    }

    /// Gives the document that the server has by now. The same one keeps the time that it has.
    pub(crate) fn renew(&self, cancel: &AtomicBool) -> Result<(), String> {
        let (body, answer) =
            ask(&self.url, None, Some(cancel)).map_err(|failure| failure.to_string())?;
        if self.text().as_ref() != Some(&body) {
            self.keep(&body, &answer)?;
        }
        self.give()
    }

    /// Makes the page the document that `options` execute.
    pub(crate) fn select(&self, options: &mut ExecuteOptions) {
        options.enabled = true;
        options.served = true;
        options.served_address = server_at(&self.url).and_then(|server| server.address());
        options.time_zone = TimeZone::Computer;
        options.artifact_root = Some(self.directory.path().to_owned());
        options.html = Some(self.html.clone());
        options.base_url = Some(self.url.to_string());
    }
}

fn refusal(reason: impl ToString) -> Failure {
    Failure::Refused(reason.to_string())
}

/// The document at `url`, and how the server answered: its status, where the document came from
/// after redirects, its type, the `Date` and when that was here. The worker writes the same.
fn ask(
    url: &Url,
    limits: Option<loopback::Limits>,
    cancel: Option<&AtomicBool>,
) -> Result<(Vec<u8>, Value), Failure> {
    let target = &url[Position::BeforePath..Position::AfterQuery];
    let server = server_at(url).ok_or_else(|| refusal("no server on this computer"))?;
    let page = match limits {
        Some(_) => loopback::get_with_limits(server, target, "document", limits),
        None => loopback::get_page(server, target, cancel),
    };
    let page = page?;
    let address = url.join(&page.path).map_err(refusal)?;
    let received_at = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis());
    let answer = json!({
        "status": page.status, "final": address.as_str(), "type": page.kind,
        "date": page.date, "receivedAt": u64::try_from(received_at).unwrap_or(u64::MAX),
    });
    Ok((page.body, answer))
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
        assert!(page.is_err_and(|reason| reason.to_string().contains("is not a page of")));
    }
}
