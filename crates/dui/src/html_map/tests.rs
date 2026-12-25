use super::*;
use std::io::{BufRead, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

#[test]
fn directory_expansion_selects_only_the_owning_sequence() {
    use dui_core::source_model as m;
    let dir = tempfile::tempdir().expect("directory");
    let root = dir.path();
    fs::write(root.join("a.css"), "p{width:31px}").expect("a");
    fs::write(root.join("b.css"), "p{width:45px}").expect("b");
    let a = "<link rel=stylesheet href=a.css>";
    let b = "<link rel=stylesheet href=b.css>";
    let fixtures = [
        ("ab", format!("{a}{b}"), Some(45.0)),
        ("ba", format!("{b}{a}"), Some(31.0)),
        ("aba", format!("{a}{b}{a}"), Some(31.0)),
        ("same", format!("{a}{b}"), Some(45.0)),
        ("inline", "<style>p{width:62px}</style>".into(), Some(62.0)),
        (
            "missing",
            format!("{a}<link rel=stylesheet href=missing.css>"),
            None,
        ),
        (
            "remote",
            format!("{a}<link rel=stylesheet href=https://example.invalid/b.css>"),
            None,
        ),
        (
            "media",
            format!("{a}<link rel=stylesheet media=print href=b.css>"),
            None,
        ),
    ];
    for (name, head, _) in &fixtures {
        fs::write(root.join(format!("{name}.html")),format!(
            "<!doctype html><html><head><title>Page</title>{head}</head><body><p>target</p></body></html>"
        )).expect("page");
    }
    let original = dui_lang_html::extract_directory(root, Path::new("."))
        .expect("map")
        .model;
    assert!(original.built_css_cascade.is_none());
    let pages = original
        .document_style
        .as_ref()
        .and_then(|d| d.page_styles.as_ref())
        .expect("groups");
    assert_eq!((pages.sources.len(), pages.groups.len()), (3, 7));
    let bytes = serde_json::to_vec(&original).expect("archive");
    drop(dir);
    let model: m::SourceModel = serde_json::from_slice(&bytes).expect("read");
    fn find_p(n: &m::Node) -> Option<&m::Element> {
        if let m::Node::Element(e) = n
            && e.tag == "p"
        {
            return Some(e);
        }
        n.children().into_iter().find_map(find_p)
    }
    for (name, _, expected) in &fixtures {
        let expanded = dui_expand::expand_model(
            &model,
            &dui_expand::ExpandOptions {
                component: format!("{name}.html#document"),
                values: Default::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expand")
        .model;
        m::validate(&expanded).expect("valid output");
        assert!(
            expanded
                .document_style
                .as_ref()
                .is_none_or(|d| d.page_styles.is_none())
        );
        let width = find_p(&expanded.components[0].root)
            .expect("paragraph")
            .style
            .iter()
            .find(|s| s.property == m::StyleProperty::Width)
            .expect("width");
        match (&width.value, expected) {
            (m::StyleValue::Length { value, .. }, Some(w)) => assert_eq!(value, w, "{name}"),
            (m::StyleValue::Unresolved { .. }, None) => assert!(
                !expanded
                    .built_css_cascade
                    .as_ref()
                    .expect("cascade")
                    .unknown_sheets
                    .is_empty()
            ),
            other => panic!("{name}: {other:?}"),
        }
        if *name == "inline" {
            assert_eq!(width.from.location.file, "inline.html");
        }
    }
    let mut corrupt = model.clone();
    let pages = corrupt
        .document_style
        .as_mut()
        .and_then(|d| d.page_styles.as_mut())
        .expect("groups");
    pages.groups[0].documents.push("ba.html".into());
    assert!(m::validate(&corrupt).is_err());
    assert!(dui_expand::select_page_styles(&mut corrupt, "ba.html#document").is_err());
    let mut corrupt = model.clone();
    let pages = corrupt
        .document_style
        .as_mut()
        .and_then(|d| d.page_styles.as_mut())
        .expect("groups");
    pages.groups[0].order.push(usize::MAX);
    assert!(m::validate(&corrupt).is_err());

    let mut bad_offset = model.clone();
    let pages = bad_offset
        .document_style
        .as_mut()
        .and_then(|d| d.page_styles.as_mut())
        .expect("groups");
    let inline_source = pages
        .sources
        .iter_mut()
        .find(|s| s.file == "inline.html")
        .expect("inline source");
    let saved_offset = inline_source.offset.expect("inline offset");
    assert_eq!(inline_source.css, "p{width:62px}");
    inline_source.offset = Some(m::PageStyleOffset {
        byte: saved_offset.byte,
        line: 0,
        column: 1,
    });
    assert!(m::validate(&bad_offset).is_err());
    assert!(dui_expand::select_page_styles(&mut bad_offset, "inline.html#document").is_err());

    let mut css_offset = model.clone();
    let pages = css_offset
        .document_style
        .as_mut()
        .and_then(|d| d.page_styles.as_mut())
        .expect("groups");
    let linked_source = pages
        .sources
        .iter_mut()
        .find(|s| s.file == "a.css")
        .expect("linked source");
    linked_source.offset = Some(m::PageStyleOffset {
        byte: 0,
        line: 1,
        column: 1,
    });
    assert!(m::validate(&css_offset).is_err());
}

#[test]
fn inline_page_style_offsets_and_over_budget_degradation_expand_honestly() {
    use dui_core::source_model as m;
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    fs::write(root.join("ok.css"), "p { width: 24px }").expect("css");
    let inline_html = "<!doctype html>\n<html><head><title>한글</title><style>p { width: 36px; }\nspan { height: 18px; }</style></head><body><p>A</p><span>B</span></body></html>";
    fs::write(root.join("inline.html"), inline_html).expect("inline");
    fs::write(
        root.join("ok.html"),
        "<!doctype html><html><head><title>OK</title><link rel=stylesheet href=ok.css></head><body><p>OK</p></body></html>",
    )
    .expect("ok");
    let mut many_styles = String::new();
    for i in 0..=m::PageStyles::MAX_SHEETS + 2 {
        many_styles.push_str(&format!("<style>.s{i}{{width:1px}}</style>"));
    }
    many_styles.push_str("<style>p { width: 50px }</style>");
    fs::write(
        root.join("many.html"),
        format!(
            "<!doctype html><html><head><title>Many</title>{many_styles}</head><body><p>Many</p></body></html>"
        ),
    )
    .expect("many");

    let model = dui_lang_html::extract_directory(root, Path::new("."))
        .expect("map")
        .model;
    let bytes = serde_json::to_vec(&model).expect("archive");
    drop(dir);
    let archived: m::SourceModel = serde_json::from_slice(&bytes).expect("read");
    m::validate(&archived).expect("valid archive");

    fn find_tag<'a>(n: &'a m::Node, tag: &str) -> Option<&'a m::Element> {
        if let m::Node::Element(e) = n
            && e.tag == tag
        {
            return Some(e);
        }
        n.children().into_iter().find_map(|c| find_tag(c, tag))
    }

    let expand = |component: &str| {
        dui_expand::expand_model(
            &archived,
            &dui_expand::ExpandOptions {
                component: component.into(),
                values: Default::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expand")
        .model
    };

    let inline_expanded = expand("inline.html#document");
    m::validate(&inline_expanded).expect("valid inline expanded");
    let p_width = find_tag(&inline_expanded.components[0].root, "p")
        .expect("p")
        .style
        .iter()
        .find(|s| s.property == m::StyleProperty::Width)
        .expect("width");
    assert!(matches!(
        p_width.value,
        m::StyleValue::Length { value, .. } if (value - 36.0).abs() < f64::EPSILON
    ));
    let decl_start = inline_html.find("width: 36px").expect("width offset") as u32;
    assert_eq!(p_width.from.location.file, "inline.html");
    assert_eq!(p_width.from.location.line, 2);
    assert_eq!(p_width.from.location.start, decl_start);
    assert_eq!(
        p_width.from.location.end,
        decl_start + "width: 36px;".len() as u32
    );
    let span_height = find_tag(&inline_expanded.components[0].root, "span")
        .expect("span")
        .style
        .iter()
        .find(|s| s.property == m::StyleProperty::Height)
        .expect("height");
    assert_eq!(span_height.from.location.line, 3);
    assert_eq!(span_height.from.location.column, 8);

    let ok_expanded = expand("ok.html#document");
    let ok_width = find_tag(&ok_expanded.components[0].root, "p")
        .expect("p")
        .style
        .iter()
        .find(|s| s.property == m::StyleProperty::Width)
        .expect("width");
    assert!(matches!(
        ok_width.value,
        m::StyleValue::Length { value, .. } if (value - 24.0).abs() < f64::EPSILON
    ));

    let many_expanded = expand("many.html#document");
    m::validate(&many_expanded).expect("valid many expanded");
    assert!(
        many_expanded
            .built_css_cascade
            .as_ref()
            .expect("cascade")
            .unknown_sheets
            .iter()
            .any(|u| u.reason.contains("page stylesheet count budget exceeded"))
    );
    let many_p = find_tag(&many_expanded.components[0].root, "p").expect("p");
    assert!(
        !many_p.style.iter().any(|s| {
            s.property == m::StyleProperty::Width && matches!(s.value, m::StyleValue::Length { .. })
        }),
        "over-budget page must not claim a proven width: {:?}",
        many_p.style
    );
}

#[test]
fn directory_font_assets_keep_their_page_owner() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let out = tempfile::tempdir().expect("archive");
    let font = [b"wOF2".as_slice(), &[4u8; 32]].concat();
    fs::write(root.join("face.woff2"), &font).expect("font");
    fs::write(
        root.join("face.css"),
        "@font-face{font-family:Test;src:url(face.woff2) format('woff2')}",
    )
    .expect("css");
    for (name, head) in [
        ("with", "<link rel=stylesheet href=face.css>"),
        ("without", ""),
    ] {
        fs::write(root.join(format!("{name}.html")),format!(
            "<!doctype html><html><head><title>Page</title>{head}</head><body><p>target</p></body></html>"
        )).expect("page");
    }
    let model = dui_lang_html::extract_directory(root, Path::new("."))
        .expect("map")
        .model;
    crate::tsx_map::copy_font_assets(root, out.path(), &model).expect("copy");
    for (page, count) in [("with", 1), ("without", 0)] {
        let mut selected = model.clone();
        dui_expand::select_page_styles(&mut selected, &format!("{page}.html#document"))
            .expect("select");
        let document = selected.document_style.unwrap_or_default();
        assert_eq!(document.font_faces.len(), count);
        for face in document.font_faces {
            let dui_core::source_model::FontSource::Asset { asset, .. } = &face.sources[0] else {
                panic!("asset")
            };
            assert_eq!(fs::read(out.path().join(asset)).expect("copied"), font);
        }
    }
}

#[test]
fn local_font_bytes_are_copied_into_an_html_archive() {
    let project = tempfile::tempdir().expect("project");
    let out = tempfile::tempdir().expect("out");
    let mut font = b"wOF2".to_vec();
    font.extend(std::iter::repeat_n(4u8, 32));
    fs::write(project.path().join("mark.woff2"), &font).expect("font");
    fs::write(
        project.path().join("style.css"),
        r#"@font-face{font-family:"Archive Sans";src:url("./mark.woff2") format("woff2");font-weight:400}html{color:black}"#,
    )
    .expect("css");
    fs::write(
        project.path().join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><p>Mark</p></body></html>"#,
    )
    .expect("html");
    let extraction = dui_lang_html::extract_with_assets(project.path(), Path::new("index.html"))
        .expect("extract");
    fs::write(out.path().join("graph.json"), r#"{"nodes":[],"edges":[]}"#).expect("graph");
    let mut report = json!({});
    if let Err((_, error)) = integrate_extraction(
        project.path(),
        Path::new("index.html"),
        &extraction,
        out.path(),
        &mut report,
        &[],
    ) {
        panic!("integrate failed: {error}");
    }
    let document = extraction.model.document_style.expect("document");
    let asset = match &document.font_faces[0].sources[0] {
        dui_core::source_model::FontSource::Asset { asset, .. } => asset,
        other => panic!("external source: {other:?}"),
    };
    assert_eq!(fs::read(out.path().join(asset)).expect("asset"), font);
}

fn read_request(stream: &TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    for line in BufReader::new(stream).lines() {
        if line.expect("request header").is_empty() {
            return;
        }
    }
    panic!("connection closed before the request headers ended");
}

/// A server that answers each request with the next of `responses`.
fn serve(responses: Vec<&'static str>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        for response in responses {
            let (mut stream, _) = listener.accept().expect("accept");
            read_request(&stream);
            stream.write_all(response.as_bytes()).expect("write");
        }
    });
    port
}

#[test]
fn follows_a_redirect_and_reads_a_chunked_page() {
    let port = serve(vec![
        "HTTP/1.1 301 Moved\r\nLocation: /docs/\r\nContent-Length: 0\r\n\r\n",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n10\r\n<a href=\"cli\">x<\r\n5\r\n/a>ok\r\n0\r\n\r\n",
    ]);
    let mut links = HtmlLinks::new(Box::new(move || Ok(Some((port, Box::new(()) as _)))));
    let obs = links
        .capture(
            &json!({"path": "/docs"}),
            &json!({}),
            1280,
            Path::new("x.png"),
        )
        .expect("visit");
    assert_eq!(obs["path"], "/docs/");
    assert_eq!(obs["redirectedTo"], "/docs/");
    assert_eq!(obs["links"], json!(["/docs/cli"]));
    assert_eq!(obs["renderer"], "html");
}

#[test]
fn a_server_that_keeps_the_connection_open_still_answers() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        read_request(&stream);
        let body = "<a href=\"/b\">b</a>";
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .expect("write");
        std::thread::sleep(Duration::from_secs(60));
    });
    let started = std::time::Instant::now();
    let page =
        crate::loopback::get(crate::loopback::Server::own(port), "/", "document").expect("page");
    assert_eq!(page.path, "/");
    assert_eq!(page.body, b"<a href=\"/b\">b</a>");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn an_app_without_html_of_its_own_has_no_links() {
    let mut links = HtmlLinks::new(Box::new(|| Ok(None)));
    let obs = links
        .capture(
            &json!({"path": "/orders"}),
            &json!({}),
            375,
            Path::new("x.png"),
        )
        .expect("visit");
    assert_eq!(obs["links"], json!([]));
    assert_eq!(obs["ready"], true);
}
