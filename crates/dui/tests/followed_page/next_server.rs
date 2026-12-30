//! The cards of a Next.js app whose development server runs and that nobody built.

use super::developer_server::{Server, Viewer, is_current};

const ROUTES: [&str; 2] = ["/", "/orders"];

/// What the server sends for a route: its markup and a script that takes it over.
fn page(text: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Shop</title></head>\
         <body><main>{text} from the server</main><script src=\"/main.js\"></script></body></html>"
    )
}

#[test]
fn a_running_server_needs_no_production_build() {
    let server = Server::default();
    let script = "document.querySelector('main').append(' and the script');";
    server.give("/main.js", Some(script.to_owned()));
    for route in ROUTES {
        server.give(route, Some(page(&format!("text of {route}"))));
    }
    let source = "export default function Page() { return <main>source</main>; }";
    let viewer = Viewer::over(
        &server,
        &[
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
            ("app/page.tsx", source),
            ("app/orders/page.tsx", source),
        ],
    );
    let cards = viewer.until_all("all pages end", |card| card.condition != "loading");
    for route in ROUTES {
        let card = &cards[&format!("route:{route}")];
        assert!(is_current(card), "{route}: {card:?}");
        let shown = format!("text of {route} from the server");
        let picture = viewer.picture(card);
        assert!(picture.contains(&shown), "{route}");
        assert!(picture.contains("and the script"), "{route}");
    }
}
