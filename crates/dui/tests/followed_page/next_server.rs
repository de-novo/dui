//! The cards of a Next.js app follow its development server, whatever a build has.

use super::developer_server::{Server, Viewer, is_current};

const SOURCE: &str = "export default function Page() { return <main>source</main>; }";
const APP: [(&str, &str); 4] = [
    (
        "package.json",
        r#"{"name":"shop","private":true,"dependencies":{"next":"16.0.0","react":"19.0.0"}}"#,
    ),
    (
        "app/layout.tsx",
        "export default function Layout({ children }: { children: React.ReactNode }) {
  return <html lang=\"en\"><body>{children}</body></html>;
}",
    ),
    ("app/page.tsx", SOURCE),
    ("app/orders/page.tsx", SOURCE),
];
/// A build that has a document for `/`, and a server that renders `/orders`.
const BUILD: [(&str, &str); 4] = [
    (
        ".next/server/app/index.html",
        "<!doctype html><html><head><title>Shop</title></head><body><main>old build</main></body></html>",
    ),
    (
        ".next/app-path-routes-manifest.json",
        r#"{"/page":"/","/orders/page":"/orders"}"#,
    ),
    (
        ".next/server/app-paths-manifest.json",
        r#"{"/page":"app/page.js","/orders/page":"app/orders/page.js"}"#,
    ),
    (
        ".next/server/app/orders/page.js",
        "throw new Error('old build');",
    ),
];

/// Every card of the app with these `files` has what the running server sends.
fn shows_the_server(files: &[(&str, &str)]) {
    let server = Server::default();
    let script = "document.querySelector('main').append(' and the script');";
    server.give("/main.js", Some(script.to_owned()));
    let routes = ["/", "/orders"];
    for route in routes {
        let page = format!(
            "<!doctype html><html><head><title>Shop</title></head><body>\
             <main>text of {route} from the server</main><script src=\"/main.js\"></script></body></html>"
        );
        server.give(route, Some(page));
    }
    let viewer = Viewer::over(&server, files);
    let cards = viewer.until_all("all pages end", |card| card.condition != "loading");
    for route in routes {
        let card = &cards[&format!("route:{route}")];
        assert!(is_current(card), "{route}: {card:?}");
        let picture = viewer.picture(card);
        let shown = format!("text of {route} from the server");
        assert!(picture.contains(&shown), "{route}");
        assert!(picture.contains("and the script"), "{route}");
    }
}

#[test]
fn a_running_server_needs_no_production_build() {
    shows_the_server(&APP);
}

#[test]
fn a_running_server_is_shown_and_not_an_older_build() {
    shows_the_server(&[APP, BUILD].concat());
}
