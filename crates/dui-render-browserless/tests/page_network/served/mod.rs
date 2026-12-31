//! Exercise real HTTP, event streams and WebSockets using loopback fixtures.
#[path = "../../../../dui-loopback/src/held_port.rs"]
mod held_port;
mod page;
mod pages;
mod server;

use held_port::HeldPort;
use page::Page;
use serde_json::{Value, json};
use server::Server;
use std::net::{TcpListener, ToSocketAddrs};
use std::time::{Duration, Instant};

const LOCAL: &str = "127.0.0.1";

fn held(hosts: &[&str]) -> HeldPort {
    let addresses: Vec<_> = hosts
        .iter()
        .map(|host| host.parse().expect("address"))
        .collect();
    HeldPort::at(&addresses)
}

fn hosted(html: &str, follow: bool, seconds: u64) -> (Server, Page) {
    let server = Server::new(LOCAL, html, "");
    let page = Page::start(&server.origin(LOCAL), None, follow, json!({}), seconds);
    if follow {
        page.expect("opened");
    }
    (server, page)
}

fn text(page: &Page, fact: &Value) -> String {
    let result = page.result(fact);
    let html = result["html"].as_str().expect("page HTML");
    html.split_once("<p>")
        .and_then(|(_, rest)| rest.split_once("</p>"))
        .unwrap_or_else(|| panic!("{html}"))
        .0
        .to_owned()
}

/// The HTML of a page that is loaded once.
fn loaded_once(html: &str, name: &'static str) -> String {
    let server = Server::new(LOCAL, html, name);
    let mut page = Page::start(&server.origin(LOCAL), None, false, json!({}), 20);
    page.ended();
    let result = page.result(&Value::Null);
    result["html"].as_str().expect("page HTML").to_owned()
}

/// The client of `next dev` draws a missing page only after its server has sent the rest.
#[test]
fn an_empty_page_that_is_loaded_once_waits_for_its_server() {
    let html = loaded_once(pages::EMPTY, "Page not found");
    assert!(html.contains("<p>Page not found</p>"), "{html}");
    // A server that says nothing leaves the page as it is.
    let html = loaded_once(pages::EMPTY, "");
    assert!(!html.contains("<p>"), "{html}");
}

/// What a server says at once belongs to every page that connects, as in a browser.
#[test]
fn only_an_empty_page_that_is_loaded_once_waits_for_later_words() {
    let page = pages::EMPTY.replace("/events", "/events?later");
    let html = loaded_once(&page.replace("<body>", "<body>first"), "");
    assert!(html.contains("first"), "{html}");
    assert!(html.contains("<p>greeting</p>"), "{html}");
    assert!(!html.contains("<p>later</p>"), "{html}");
    // The same server, and a page that draws nothing before the last word.
    let waits = "if (data !== 'later') return;\n        const shown";
    let html = loaded_once(&page.replace("const shown", waits), "");
    assert!(html.contains("<p>later</p>"), "{html}");
}

/// Some servers drop an update for good when they are asked for a document at the wrong time.
#[test]
fn an_empty_page_that_is_loaded_once_asks_for_no_document_again() {
    let html = pages::EMPTY.replace(
        "document.body.append(shown);",
        "fetch(location.href); location.reload();",
    );
    let server = Server::new(LOCAL, &html, "saved");
    let mut page = Page::start(&server.origin(LOCAL), None, false, json!({}), 20);
    page.ended();
    let result = page.result(&Value::Null);
    let asked: Vec<_> = server
        .requests()
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(asked, ["/", "/events"]);
    let pending = &result["network"]["pending"][0];
    assert_eq!(pending["type"], "fetch", "{}", result["network"]);
}

#[test]
fn public_asset_does_not_answer_script_requests() {
    let url = "https://cdn.example/image";
    let server = Server::new(LOCAL, pages::ASSET, "");
    let mut page = Page::start(
        &server.origin(LOCAL),
        None,
        false,
        json!({"environment":{"remoteResources":{(url):{"status":"fetched","body":"asset","accessControlAllowOrigin":"*"}}}}),
        20,
    );
    page.ended();
    let result = page.result(&Value::Null);
    let mut pending: Vec<_> = result["network"]["pending"]
        .as_array()
        .expect("pending")
        .iter()
        .filter(|e| e["url"] == url)
        .map(|e| e["type"].as_str().expect("kind"))
        .collect();
    pending.sort_unstable();
    assert_eq!(pending, ["XMLHttpRequest", "fetch"]);
}

#[test]
fn busy_pages_keep_the_first_localhost_connection() {
    let addresses: Vec<_> = ("localhost", 0)
        .to_socket_addrs()
        .expect("localhost")
        .collect();
    if addresses.len() < 2 {
        return;
    }
    let host = addresses[0].ip().to_string();
    let server = Server::new(&host, pages::BUSY, "");
    let pages: Vec<_> = (0..4)
        .map(|_| {
            Page::start(
                &server.origin("localhost"),
                Some(&host),
                true,
                json!({}),
                30,
            )
        })
        .collect();
    for page in pages {
        assert_eq!(text(&page, &page.expect("opened")), "first open");
    }
}
#[test]
fn refused_websocket_reports_error_before_close() {
    let server = Server::new(LOCAL, pages::REFUSED, "");
    let page = Page::start(&server.origin(LOCAL), None, true, json!({}), 20);
    let opened = page.expect("opened");
    assert_eq!(text(&page, &opened), "first error close 1006 false 3");
}

#[test]
fn only_the_document_address_receives_requests() {
    if TcpListener::bind(("::1", 0)).is_err() {
        return;
    }
    for (name, address, other) in [
        ("localhost", "::1", LOCAL),
        ("localhost", LOCAL, "::1"),
        ("[::1]", "::1", LOCAL),
        (LOCAL, LOCAL, "::1"),
    ] {
        let port = held(&[address, other]);
        let own = Server::at(&port, address, pages::ADDRESS, "own");
        let second = Server::at(&port, other, pages::ADDRESS, "other");
        let page = Page::start(&own.origin(name), Some(address), true, json!({}), 20);
        let shown = loop {
            let fact = page.next();
            if fact["result"].is_string() {
                let current = text(&page, &fact);
                if current.matches("=own").count() >= 3 {
                    break current;
                }
            }
        };
        assert!(
            shown.starts_with("own ") && !shown.contains("other"),
            "{shown}"
        );
        assert!(second.requests().is_empty());
        assert_eq!(own.requests()[0].1, format!("{name}:{}", own.port));
    }
}

#[test]
fn lost_once_until_server_returns_without_a_request() {
    let port = held(&[LOCAL]);
    let mut server = Server::at(&port, LOCAL, pages::RECONNECT, "");
    let page = Page::start(&server.origin(LOCAL), None, true, json!({}), 20);
    page.expect("opened");
    let before = server.requests();
    server.stop();
    page.expect("lost");
    assert_eq!(page.within(1500), None);
    let again = Server::at(&port, LOCAL, pages::RECONNECT, "");
    page.expect("reload");
    assert_eq!(server.requests(), before);
    assert!(again.requests().is_empty());
}
#[test]
fn only_localhost_can_return_at_another_address() {
    if TcpListener::bind(("::1", 0)).is_err() {
        return;
    }
    for name in ["localhost", LOCAL] {
        let port = held(&[LOCAL, "::1"]);
        let mut server = Server::at(&port, LOCAL, pages::RECONNECT, "");
        let page = Page::start(&server.origin(name), Some(LOCAL), true, json!({}), 20);
        page.expect("opened");
        server.stop();
        page.expect("lost");
        let _again = Server::at(&port, "::1", pages::RECONNECT, "");
        let later = page.within(2500);
        assert_eq!(
            later.as_ref().and_then(|v| v["follow"].as_str()),
            (name == "localhost").then_some("reload")
        );
    }
}
#[test]
fn deliberate_stream_close_ends_following() {
    let (server, mut page) = hosted(pages::RECONNECT, true, 20);
    server.send("close");
    page.expect("changed");
    page.ended();
}
#[test]
fn closing_after_socket_failure_still_reports_loss() {
    let (server, page) = hosted(pages::FAILED_SOCKET, true, 20);
    server.disconnect();
    page.expect("lost");
    page.expect("reload");
}
#[test]
fn hanging_up_interrupts_a_synchronous_wait() {
    let start = Instant::now();
    let (server, mut page) = hosted(pages::WAIT, true, 12);
    server.send("change");
    while !server
        .requests()
        .iter()
        .any(|(path, _)| path == "/waiting.js")
    {
        assert!(start.elapsed() < Duration::from_secs(12));
        std::thread::sleep(Duration::from_millis(10));
    }
    page.hang_up();
    page.ended();
}
fn timeout(result: &Value, path: &str) {
    let failed = result["network"]["failed"].as_array().expect("failed");
    let record = failed
        .iter()
        .find(|e| e["url"].as_str().is_some_and(|url| url.ends_with(path)))
        .expect("timeout record");
    assert!(
        record["reason"]
            .as_str()
            .is_some_and(|r| r.contains("30 seconds")),
        "{record}"
    );
}
#[test]
fn slow_progress_survives_a_stalled_resource() {
    let (_server, mut page) = hosted(pages::SLOW, false, 50);
    page.ended();
    let result = page.result(&Value::Null);
    assert!(
        result["served"]["inputs"]
            .as_array()
            .expect("inputs")
            .iter()
            .any(|e| e["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/slow.js"))
                && e["sha256"].as_str().is_some_and(|s| !s.is_empty()))
    );
    timeout(&result, "/stalled.js");
}
#[test]
fn idle_stream_survives_an_unanswered_update() {
    let (server, page) = hosted(pages::UPDATE, true, 50);
    server.send("start");
    let fact = page.expect("changed");
    assert_eq!(text(&page, &fact), "failed");
    timeout(&page.result(&fact), "/?stall");
    server.send("still here");
    assert_eq!(text(&page, &page.expect("changed")), "still here");
}
