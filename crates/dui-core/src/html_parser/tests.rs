//! Trees and recoveries of whole documents.

use super::*;

#[test]
fn the_scripting_flag_changes_noscript_but_keeps_other_raw_text_inert() {
    let html =
        "<body><noscript><b>fallback</b><script src=x></script></noscript><style><i></i></style>";
    let normal = parse(html);
    let disabled = parse_without_scripting(html);
    let tags =
        |doc: &HtmlDocument, tag: &str| doc.nodes.iter().filter(|n| n.tag() == Some(tag)).count();
    for tag in ["b", "script"] {
        assert_eq!(tags(&normal, tag), 0);
        assert_eq!(tags(&disabled, tag), 1);
    }
    assert_eq!(tags(&disabled, "i"), 0);
    assert_eq!(parse(html), normal);
}

#[test]
fn a_head_templates_flow_content_does_not_open_the_document_body() {
    let html = "<head><template>hidden<div><script></script></div></template>\
                <title>page</title></head><body><svg><template/></svg></body>";
    for doc in [parse(html), parse_without_scripting(html)] {
        let children = |tag: &str| {
            let node = doc
                .nodes
                .iter()
                .find(|n| n.is_html_element(tag))
                .expect("HTML element");
            node.children
                .iter()
                .filter_map(|&i| doc.nodes[i].tag())
                .collect::<Vec<_>>()
        };
        assert_eq!(children("head"), ["template", "title"]);
        assert_eq!(children("template"), ["div"]);
        assert_eq!(children("body"), ["svg"]);
        let foreign = doc
            .nodes
            .iter()
            .rev()
            .find(|n| n.tag() == Some("template"))
            .expect("SVG template");
        assert!(!foreign.is_html_element("template"));
    }
}

// HTML §13.2.6.4.7: a rule in a select ends the open option and its group.
#[test]
fn a_rule_in_a_select_stands_between_its_options() {
    let (doc, _) = parse_with_recovery(
        "<body><select><optgroup label=A><option>One<hr><option>Two</select><p>x<hr>",
    );
    let child_tags = |tag: &str| {
        let parent = doc.nodes.iter().find(|node| node.tag() == Some(tag));
        let children = &parent.expect("parent").children;
        let tags = children.iter().filter_map(|&at| doc.nodes[at].tag());
        tags.collect::<Vec<_>>()
    };
    assert_eq!(child_tags("select"), ["optgroup", "hr", "option"]);
    assert_eq!(child_tags("optgroup"), ["option"]);
    assert_eq!(child_tags("body"), ["select", "p", "hr"]);
}

// HTML §13.2.6.4.7: only the end tag of an `<xmp>` ends its text.
#[test]
fn an_xmp_element_holds_text_only() {
    let (doc, _) = parse_with_recovery("<body><xmp><b>x</b></xmp>");
    let xmp = doc.nodes.iter().find(|node| node.tag() == Some("xmp"));
    assert_eq!(xmp.expect("xmp").children.len(), 1);
    assert!(doc.nodes.iter().all(|node| node.tag() != Some("b")));
}

#[test]
fn implicit_paragraph_end_preserves_script_order_without_inventing_a_start_tag() {
    let html = "<body><script>before()</script><p>A<div>B</div> or <div>C</div></p><p>D</p><script>after()</script></body>";
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::ImpliedParagraph);
    let at = html.find("</p>").expect("stray end");
    assert!(doc.parse_errors);
    assert_eq!(doc.first_error_byte, Some(at));
    let body = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("body"))
        .expect("body");
    let tags: Vec<_> = body
        .children
        .iter()
        .filter_map(|&i| doc.nodes[i].tag())
        .collect();
    assert_eq!(tags, ["script", "p", "div", "div", "p", "p", "script"]);
    let implied = doc.nodes.iter().find(|n| n.start == at).expect("implied p");
    assert!(implied.children.is_empty() && implied.start == implied.end);
    assert!(
        matches!(implied.kind,HtmlNodeKind::Element{start_tag_start,start_tag_end,..} if start_tag_start==at && start_tag_end==at)
    );
    for bad in [
        "<p></p><div></div></p>",
        "<p><div></div></p></p>",
        "<p><div></div></p><script>",
        "<p><div></div></p><i data-a data-a></i>",
        "<p><em><div></div></p>",
        "<template><p><div></div></p></template>",
        "<svg><foreignObject><p><div></div></p></foreignObject></svg>",
        "<table><tr><td><p><div></div></p></td></tr></table>",
    ] {
        assert_eq!(
            parse_with_recovery(bad).1,
            HtmlRecovery::Incomplete,
            "{bad}"
        );
    }
}

#[test]
fn a_line_break_after_the_start_tag_of_preformatted_text_is_dropped() {
    // HTML Standard §13.2.6.4.7, start tag "pre", "listing" and "textarea".
    for (html, text) in [
        ("<pre>\none\n</pre>", "one\n"),
        ("<pre>\n\none</pre>", "\none"),
        ("<textarea>\none</textarea>", "one"),
        ("<listing>\r\none</listing>", "one"),
        ("<div>\none</div>", "\none"),
    ] {
        let document = parse(html);
        let found = document
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                HtmlNodeKind::Text { text } => Some((text.as_str(), node.start)),
                _ => None,
            })
            .expect("text");
        assert_eq!(found.0, text, "{html}");
        assert!(html[found.1..].starts_with(text), "{html}");
    }
}

#[test]
fn redundant_data_attributes_preserve_diagnostics_and_exact_tag_spans() {
    let html = r#"<!doctype html><main>한글<i DATA-id="a&amp;b" data-id="a&#38;b" data-x data-x data-x></i></main>"#;
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::RedundantDataAttributes);
    assert_eq!(doc, parse(html));
    assert!(doc.parse_errors);
    let start = html.find("<i ").expect("start");
    let end = html.find("</i>").expect("end");
    assert_eq!(doc.first_error_byte, Some(end));
    let node = doc.nodes.iter().find(|n| n.tag() == Some("i")).expect("i");
    assert_eq!(node.start, start);
    assert_eq!(node.attrs().len(), 2);
    assert_eq!(node.attr("data-id"), Some(Some("a&b")));
    assert_eq!(node.attr("data-x"), Some(None));
    assert_eq!(parse_with_recovery("<i data-x></i>").1, HtmlRecovery::None);
}

#[test]
fn duplicate_classes_keep_the_first_attribute_and_exact_source_range() {
    let html = r#"<main>첫<svg CLASS="original" role="img" class="ignored"><path/></svg><section class class=b></section></main>"#;
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::DuplicateClass);
    assert!(doc.parse_errors);
    assert_eq!(doc.first_error_byte, html.find("<path"));
    let svg = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("svg"))
        .expect("svg");
    assert_eq!(svg.attr("class"), Some(Some("original")));
    assert_eq!(svg.attr("role"), Some(Some("img")));
    assert_eq!(svg.attrs().len(), 2);
    assert_eq!(svg.start, html.find("<svg").expect("start"));
    assert_eq!(svg.end, html.find("<section").expect("end"));
    let section = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("section"))
        .expect("section");
    assert_eq!(section.attr("class"), Some(None));
    for bad in [
        "<script class=a class=b></script>",
        "<svg><path class=a class=b /></svg>",
        "<math class=a class=b></math>",
        "<p id=a id=b>",
        "<i class=a class=b data-x data-x></i>",
        "<p class=a class=b><script src=a src=b></script>",
        "<div class=a class=b>",
        "<span class=a class=b></span><div",
    ] {
        assert_eq!(
            parse_with_recovery(bad).1,
            HtmlRecovery::Incomplete,
            "{bad}"
        );
    }
}

#[test]
fn ignored_flow_end_retains_whitespace_in_the_leaf_until_the_parent_end() {
    let html = "<main><section><span></unused> \n</section><div><canvas></other></div></main>";
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::IgnoredFlowEnd);
    assert!(doc.parse_errors);
    assert_eq!(doc.first_error_byte, html.find("</unused>"));
    let span = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("span"))
        .expect("span");
    assert_eq!(span.end, html.find("</section>").expect("parent end"));
    assert_eq!(span.children.len(), 1);
    assert_eq!(
        doc.nodes[span.children[0]].start,
        html.find(" \n").expect("space")
    );
    assert!(
        doc.nodes
            .iter()
            .all(|n| !matches!(n.tag(), Some("unused" | "other")))
    );
    for bad in [
        "<div><span></unused>",
        "<div><span></unused></other></div>",
        "<div><span></unused>text</div>",
        "<div><span></unused><script></script></div>",
        "<div><span>text</unused></div>",
        "<div><span></p></div>",
        "<div><span></br></div>",
        "<div><span></script></div>",
        "<div><b></unused></div>",
        "<section><div><span></unused></section>",
        "<template><div><span></unused></div></template>",
        "<table><tr><td><div><span></unused></div></td></tr></table>",
        "<div><span></unused></div><article>",
        "<div><span></unused></div><i class=a class=b></i>",
        "<div><span></unused></div><p><div></div></p>",
    ] {
        assert_eq!(
            parse_with_recovery(bad).1,
            HtmlRecovery::Incomplete,
            "{bad}"
        );
    }
}

#[test]
fn a_redundant_marker_never_hides_other_recovery() {
    for fragment in [
        "<p data-x=a data-x=b>",
        "<p data-x=a data-x=a data-x=b>",
        "<p data-x data-x=''>",
        "<p data- data->",
        "<p data-x:y data-x:y>",
        "<p class=a class=a>",
        "<script src=a src=a></script>",
        "<svg data-x data-x></svg>",
        "<svg><path data-x data-x /></svg>",
        "<math data-x data-x></math>",
        "<math><mrow data-x data-x></mrow></math>",
        "<div></div data-x data-x>",
        "<article>",
        "<div",
        "<div></span></div>",
        "<b><i></b></i>",
        "<table>stray</table>",
        "<span>\u{0001}</span>",
    ] {
        let src = format!("<!doctype html><div data-marker data-marker></div>{fragment}");
        let (doc, recovery) = parse_with_recovery(&src);
        assert!(doc.parse_errors);
        assert_eq!(recovery, HtmlRecovery::Incomplete, "{fragment}");
    }
}

#[test]
fn parses_bare_gt_and_unambiguous_ampersand_without_errors() {
    let html = concat!(
        "<!doctype html><html lang=\"en\"><head>",
        "<title>App - Docs & Style Guide</title>",
        "<link rel=\"stylesheet\" crossorigin href=\"/assets/app.css\">",
        "</head><body>",
        "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
        "<p>Free & open source</p>",
        "<script type=\"module\" crossorigin src=\"/assets/index.js\"></script>",
        "</body></html>"
    );
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let title = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("title"))
        .expect("title");
    assert_eq!(title.children.len(), 1);
    let title_text = &html[doc.nodes[title.children[0]].start..doc.nodes[title.children[0]].end];
    assert_eq!(title_text, "App - Docs & Style Guide");
    assert!(
        doc.nodes
            .iter()
            .any(|n| n.tag() == Some("link") && n.attr("href") == Some(Some("/assets/app.css")))
    );
    assert!(doc.nodes.iter().any(|n| n.tag() == Some("script")
        && n.attr("type") == Some(Some("module"))
        && n.attr("crossorigin") == Some(None)
        && n.attr("src") == Some(Some("/assets/index.js"))));
}

#[test]
fn parses_inline_svg_sprites_with_self_closing_and_explicit_end_tags() {
    let html = concat!(
        "<!doctype html><html><body>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
        "<defs><symbol id=\"a\" viewBox=\"0 0 24 24\"><path d=\"M0 0\" fill=\"#fff\"/></symbol>",
        "<symbol id=\"b\"><path d=\"M1 1\"></path><line x1=\"0\" y1=\"0\"></line></symbol></defs>",
        "</svg><div id=\"app\"></div></body></html>"
    );
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let div = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("div"))
        .expect("div");
    assert_eq!(div.attr("id"), Some(Some("app")));
}

#[test]
fn adjusts_foreign_content_attribute_names_and_namespaces() {
    let html = concat!(
        "<!doctype html><html><body>",
        "<svg viewBox=\"0 0 24 24\" preserveAspectRatio=\"xMidYMid meet\" ",
        "xmlns:xlink=\"http://www.w3.org/1999/xlink\">",
        "<linearGradient gradientUnits=\"userSpaceOnUse\" xlink:href=\"#base\" xml:space=\"preserve\">",
        "</linearGradient></svg><math definitionURL=\"#definition\"></math></body></html>"
    );
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let svg = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("svg"))
        .expect("svg");
    let svg_names: Vec<_> = svg
        .attrs()
        .iter()
        .map(HtmlAttribute::qualified_name)
        .collect();
    assert!(svg_names.contains(&"viewBox".to_owned()));
    assert!(svg_names.contains(&"preserveAspectRatio".to_owned()));
    assert!(!svg_names.contains(&"viewbox".to_owned()));
    let gradient = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("linearGradient"))
        .expect("gradient");
    assert!(
        gradient
            .attrs()
            .iter()
            .any(|attr| attr.qualified_name() == "gradientUnits")
    );
    let xlink_href = gradient
        .attrs()
        .iter()
        .find(|attr| attr.qualified_name() == "xlink:href")
        .expect("xlink href");
    assert_eq!(xlink_href.name, "href");
    assert_eq!(xlink_href.prefix, Some("xlink"));
    assert_eq!(xlink_href.namespace, Some(HtmlAttributeNamespace::XLink));
    let xml_space = gradient
        .attrs()
        .iter()
        .find(|attr| attr.qualified_name() == "xml:space")
        .expect("xml space");
    assert_eq!(xml_space.namespace, Some(HtmlAttributeNamespace::Xml));
    let math = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("math"))
        .expect("math");
    assert!(
        math.attrs()
            .iter()
            .any(|attr| attr.qualified_name() == "definitionURL")
    );
}

#[test]
fn parses_script_data_escaped_and_json_and_template() {
    let html = concat!(
        "<!doctype html><html><body>",
        "<template><div class=\"tpl\">hi</div></template>",
        "<script>/* <!-- <script>x</script> --> */ const a = 1;</script>",
        "<script type=\"application/json\" id=\"data\">{\"a\":\"<b>\"}</script>",
        "<input value>",
        "</body></html>"
    );
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let scripts: Vec<_> = doc
        .nodes
        .iter()
        .filter(|n| n.tag() == Some("script"))
        .collect();
    assert_eq!(scripts.len(), 2);
    let range = scripts[0].raw_text_range().expect("script raw text");
    assert_eq!(
        &html[range.0..range.1],
        "/* <!-- <script>x</script> --> */ const a = 1;"
    );
}

#[test]
fn detects_malformed_tags_and_truncated_tails() {
    let malformed =
        "<!doctype html><html><body><div <>Broken</div><a href=\"/p.html\">P</a></body></html>";
    let doc = parse(malformed);
    assert!(doc.parse_errors);
    assert!(
        doc.nodes
            .iter()
            .any(|n| n.tag() == Some("a") && n.attr("href") == Some(Some("/p.html")))
    );

    let truncated_tag = "<!doctype html><html><body><p>ok</p><div class=\"unclosed";
    let doc2 = parse(truncated_tag);
    assert!(doc2.parse_errors);

    let unclosed_div = "<!doctype html><html><body><div><span>tail</body></html>";
    let doc3 = parse(unclosed_div);
    assert!(doc3.parse_errors);

    let unclosed_style = "<!doctype html><html><head><style>body { color: red; ";
    let doc4 = parse(unclosed_style);
    assert!(doc4.parse_errors);
}

#[test]
fn decodes_character_references_once_in_text_and_attributes() {
    let html = concat!(
        "<!doctype html><html><body>",
        "<p title=\"&amp;lt; &NotEqualTilde;\">A &amp;lt; &NotEqualTilde;</p>",
        "</body></html>"
    );
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let p = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("p"))
        .expect("p");
    assert_eq!(
        p.attr("title"),
        Some(Some("&lt; ≂\u{338}")),
        "attribute references are decoded exactly once"
    );
    let text_index = p.children[0];
    let HtmlNodeKind::Text { text } = &doc.nodes[text_index].kind else {
        panic!("expected text child");
    };
    assert_eq!(text, "A &lt; ≂\u{338}");
}

#[test]
fn marks_misnested_formatting_as_recovery_without_reordering() {
    let doc = parse("<!doctype html><html><body><b><i>text</b></i></body></html>");
    assert!(doc.parse_errors);
    assert_eq!(
        doc.first_error_byte,
        html_byte(
            "<!doctype html><html><body><b><i>text</b></i></body></html>",
            "</b>"
        )
    );
}

#[test]
fn marks_non_whitespace_table_text_and_stray_table_elements_as_recovery() {
    let doc =
        parse("<!doctype html><html><body><table>text<tr><td>x</td></tr></table></body></html>");
    assert!(doc.parse_errors);
    let doc = parse("<!doctype html><html><body><table><div>x</div></table></body></html>");
    assert!(doc.parse_errors);
}

#[test]
fn omitted_table_groups_follow_the_first_child_and_stop_at_section_boundaries() {
    let html = "<table><col><col><tr><td>A<tr><td>B<tfoot><tr><td>C</tfoot><tr><td>D</table>";
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::None);
    let table = doc
        .nodes
        .iter()
        .find(|n| n.tag() == Some("table"))
        .expect("table");
    let groups = table
        .children
        .iter()
        .map(|&i| &doc.nodes[i])
        .collect::<Vec<_>>();
    let tags = groups.iter().filter_map(|n| n.tag()).collect::<Vec<_>>();
    assert_eq!(tags, ["colgroup", "tbody", "tfoot", "tbody"]);
    for (g, tag, count) in [
        (groups[0], "col", 2),
        (groups[1], "tr", 2),
        (groups[3], "tr", 1),
    ] {
        assert_eq!(g.children.len(), count);
        assert!(g.children.iter().all(|&i| doc.nodes[i].tag() == Some(tag)));
        let first = &doc.nodes[g.children[0]];
        assert_eq!(g.start, first.start);
        assert!(
            matches!(g.kind, HtmlNodeKind::Element {start_tag_start,start_tag_end,..} if start_tag_start==first.start && start_tag_start==start_tag_end)
        );
    }
    assert_eq!(groups[0].end, groups[1].start);
    assert_eq!(groups[1].end, groups[2].start);
    assert_eq!(groups[3].end, html.find("</table>").expect("end"));
}

#[test]
fn nested_tables_have_independent_groups_and_invalid_content_stays_incomplete() {
    let html = "<table><tbody><tr><td><table><tr><td>nested</table></td></tr></tbody></table>";
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::None);
    let groups = doc
        .nodes
        .iter()
        .filter(|n| n.tag() == Some("tbody"))
        .collect::<Vec<_>>();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].start, html.find("<tbody>").expect("explicit"));
    assert_eq!(groups[1].start, html.rfind("<tr>").expect("nested"));
    for html in [
        "<table><col>stray<tr></tr></table>",
        "<table><tr>text</tr></table>",
        "<table><td>cell</td></table>",
    ] {
        assert_eq!(
            parse_with_recovery(html).1,
            HtmlRecovery::Incomplete,
            "{html}"
        );
    }
}

#[test]
fn trailing_closed_phrasing_keeps_the_proven_paragraph_break() {
    let html = "<article><p><pre>x</pre> note <strong>y</strong></p></article>";
    let (doc, recovery) = parse_with_recovery(html);
    assert_eq!(recovery, HtmlRecovery::ImpliedParagraph);
    let at = html.find("</p>").expect("close");
    assert!(
        doc.nodes
            .iter()
            .any(|n| n.tag() == Some("p") && n.start == at && n.end == at)
    );
    for bad in [
        "<strong>y</strong></p>",
        "<p><pre>x</pre><strong>y</p></strong>",
        "<p><div></div><script></script></p>",
    ] {
        assert_eq!(
            parse_with_recovery(bad).1,
            HtmlRecovery::Incomplete,
            "{bad}"
        );
    }
}

#[test]
fn well_formed_tables_do_not_get_false_recovery_markers() {
    let doc = parse(
        "<!doctype html><html><body><table>\n  <thead><tr><th>H</th></tr></thead>\n  <tbody><tr><td>x</td></tr></tbody>\n</table></body></html>",
    );
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
}

fn html_byte(haystack: &str, needle: &str) -> Option<usize> {
    haystack.find(needle)
}

#[test]
fn synthesizes_measured_optional_document_structure() {
    let doc = parse("<!doctype html><title>Hi</title><p>text</p>");
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let html_index = doc
        .nodes
        .iter()
        .position(|node| node.tag() == Some("html"))
        .expect("html");
    let head = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("head"))
        .expect("head");
    let body = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("body"))
        .expect("body");
    assert!(doc.nodes[0].children.contains(&html_index));
    assert!(
        head.children
            .iter()
            .any(|&child| { doc.nodes[child].tag() == Some("title") })
    );
    assert!(
        body.children
            .iter()
            .any(|&child| { doc.nodes[child].tag() == Some("p") })
    );

    let doc = parse("<!doctype html><html><div>text</div></html>");
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let body = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("body"))
        .expect("body");
    assert!(
        body.children
            .iter()
            .any(|&child| doc.nodes[child].tag() == Some("div"))
    );

    // A division inside an explicit head still closes that head. The later stray
    // `</head>` is parse-error evidence even though the division itself is placed in body.
    let doc = parse("<!doctype html><html><head><div>text</div></head></html>");
    assert!(doc.parse_errors);
}

/// The tree as `tag(children)`, with texts in quotes.
fn shape(doc: &HtmlDocument, at: usize) -> String {
    let node = &doc.nodes[at];
    let children: Vec<_> = node
        .children
        .iter()
        .map(|child| shape(doc, *child))
        .collect();
    match &node.kind {
        HtmlNodeKind::Text { text } => format!("{text:?}"),
        HtmlNodeKind::Document => children.join(" "),
        HtmlNodeKind::Element { tag, .. } if children.is_empty() => tag.clone(),
        HtmlNodeKind::Element { tag, .. } => format!("{tag}({})", children.join(" ")),
    }
}

/// HTML Standard §13.2.6.4.2 to §13.2.6.4.22. A browser has the same trees.
#[test]
fn keeps_blank_text_where_the_standard_keeps_it() {
    for (html, expected) in [
        // Before the head nothing is kept. After it, the root element has the text.
        (
            "\n<!doctype html>\n<html>\n<head> <title>T</title>\n</head>\n  <body>x</body></html>",
            r#"html(head(" " title("T") "\n") "\n  " body("x"))"#,
        ),
        ("<html>\n<body>x</body></html>", r#"html(head body("x"))"#),
        (
            "<head></head> <!--c--> <p>x</p>",
            r#"html(head " " " " body(p("x")))"#,
        ),
        // After the body the text goes on in the body, also after the root element.
        (
            "<body><p>x</p>\n</body>\n</html>\n\n",
            r#"html(head body(p("x") "\n\n\n\n"))"#,
        ),
        (
            "<body><p>x</p></body> </html> ",
            r#"html(head body(p("x") "  "))"#,
        ),
        ("<body>x</html>\n", r#"html(head body("x\n"))"#),
        // A comment before the end tag keeps two texts apart.
        ("<body>x<!--c--></body>\n", r#"html(head body("x" "\n"))"#),
        // A paragraph without an end tag is still open.
        ("<body><p>x</body>\n", r#"html(head body(p("x\n")))"#),
        (
            "<body>x</body>\n<script></script>\n",
            r#"html(head body("x\n" script "\n"))"#,
        ),
        ("<frameset></frameset>", "html(head frameset)"),
    ] {
        let doc = parse(html);
        assert!(!doc.parse_errors, "{html:?}");
        assert_eq!(shape(&doc, 0), expected, "{html:?}");
    }
}

/// HTML Standard §13.2.6.4.6. A browser has the same trees.
#[test]
fn metadata_between_the_head_and_the_body_goes_into_the_head() {
    for (html, expected) in [
        (
            "<head><title>T</title></head>\n<style>a{}</style>\n<body><p>x</p></body>",
            r#"html(head(title("T") style) "\n\n" body(p("x")))"#,
        ),
        (
            "<head></head><meta><link> <script>1</script><title>T</title><p>x",
            r#"html(head(meta link script title("T")) " " body(p("x")))"#,
        ),
        // What a template holds stays in it, and the body begins after it.
        (
            "<head></head><template><p>x</p></template><p>y</p>",
            r#"html(head(template(p("x"))) body(p("y")))"#,
        ),
        // Only what comes before the body.
        (
            "<head></head><p>x</p><style>a{}</style>",
            r#"html(head body(p("x") style))"#,
        ),
        // With scripting this one begins the body.
        (
            "<head></head><noscript>x</noscript>",
            "html(head body(noscript))",
        ),
    ] {
        assert_eq!(shape(&parse(html), 0), expected, "{html:?}");
    }
}

#[test]
fn reprocesses_after_body_content_in_the_same_body() {
    let doc = parse(
        "<!doctype html><html><body><main>x</main></body></html><script type=\"module\">late()</script>",
    );
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    let body = doc
        .nodes
        .iter()
        .find(|node| node.tag() == Some("body"))
        .expect("body");
    assert!(
        body.children
            .iter()
            .any(|&child| doc.nodes[child].tag() == Some("script"))
    );
}

#[test]
fn empty_doctype_document_still_has_document_structure() {
    let doc = parse("<!doctype html>");
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    for tag in ["html", "head", "body"] {
        assert!(
            doc.nodes.iter().any(|node| node.tag() == Some(tag)),
            "missing {tag}: {doc:?}"
        );
    }
}

#[test]
fn doctype_selects_the_document_mode() {
    assert_eq!(
        parse("<!doctype html><p>x</p>").document_mode,
        HtmlDocumentMode::NoQuirks
    );
    assert_eq!(parse("<p>x</p>").document_mode, HtmlDocumentMode::Quirks);
    assert_eq!(
        parse("<!--x--><!DOCTYPE HTML><p>x</p>").document_mode,
        HtmlDocumentMode::NoQuirks
    );
    assert_eq!(
        parse(r#"<!doctype html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN"><p>x</p>"#)
            .document_mode,
        HtmlDocumentMode::Quirks
    );
    assert_eq!(
        parse(
            r#"<!doctype html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd"><p>x</p>"#
        )
        .document_mode,
        HtmlDocumentMode::LimitedQuirks
    );
}

#[test]
fn allows_optional_end_tags_and_unquoted_slash_values() {
    let html = "<!doctype html><html><head><title>Hi</title></head><body><a href=/docs/intro>Intro</a><p>One<p>Two<ul><li>A<li>B</ul></body></html>";
    let doc = parse(html);
    assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    assert!(
        doc.nodes
            .iter()
            .any(|n| n.tag() == Some("a") && n.attr("href") == Some(Some("/docs/intro")))
    );
}

#[test]
fn comments_keep_their_place_without_becoming_nodes() {
    let doc =
        parse("<!doctype html><!--a--><div>x<!--b-->y<!--c--></div></body><!--d--></html><!--e-->");
    let places: Vec<_> = doc
        .comments
        .iter()
        .map(|c| (c.text.as_str(), doc.nodes[c.parent].tag(), c.position))
        .collect();
    let expected = [
        ("a", None, 0),
        ("b", Some("div"), 1),
        ("c", Some("div"), 2),
        ("d", Some("html"), 2),
        ("e", None, 1),
    ];
    assert_eq!(places, expected);
    assert_eq!(doc.doctype.map(|[name, ..]| name).as_deref(), Some("html"));
}

#[test]
fn a_fragment_follows_the_element_that_it_stands_in() {
    let tags = |src: &str, context: &str| {
        let (doc, at) = parse_fragment(src, context);
        assert!(!doc.parse_errors, "{doc:?}");
        let children = doc.nodes[at].children.iter();
        children
            .map(|&child| doc.nodes[child].tag().unwrap_or("#text").to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(tags("a<p>b<p>c", "div"), ["#text", "p", "p"]);
    assert_eq!(tags("<tr><td>1</td></tr>", "tbody"), ["tr"]);
    assert_eq!(tags("<td>1<td>2", "tr"), ["td", "td"]);
    assert_eq!(tags("<tr></tr>", "template"), ["tr"]);
    assert_eq!(tags("a<b>c</b>", "textarea"), ["#text"]);
    assert_eq!(
        tags("<style>a</style><div></div>", "body"),
        ["style", "div"]
    );
    assert_eq!(tags("<tr><td>1", "table"), ["tbody"]);
}

#[test]
fn end_tags_cannot_close_the_fragment_context() {
    for (tag, markup, expected) in [
        ("li", "a</li>b", "<li'ab'>"),
        ("div", "a</div>b", "<div'ab'>"),
        ("p", "a</p>b", "<p'a'<p>'b'>"),
    ] {
        let (doc, at) = parse_fragment(markup, tag);
        assert!(doc.parse_errors);
        assert_eq!(tree(&doc, at), expected);
    }
}

#[test]
fn start_tags_close_real_children_but_never_the_fragment_context() {
    for (tag, markup, expected) in [
        ("td", "a<td>x</td>b", "<td'axb'>"),
        ("th", "a<tr><td>x</td></tr>b", "<th'axb'>"),
        ("caption", "a<td>x</td>b", "<caption'axb'>"),
        (
            "td",
            "<table><tr><td>x</td></tr></table>",
            "<td<table<tbody<tr<td'x'>>>>>",
        ),
        (
            "option",
            "a<option>x<option>y",
            "<option'a'<option'x'><option'y'>>",
        ),
        (
            "optgroup",
            "a<optgroup>x</optgroup>b",
            "<optgroup'a'<optgroup'x'>'b'>",
        ),
        ("rp", "a<rt>x</rt>b", "<rp'a'<rt'x'>'b'>"),
        ("rt", "a<rp>x</rp>b", "<rt'a'<rp'x'>'b'>"),
        ("h1", "a<h2>x</h2>b", "<h1'a'<h2'x'>'b'>"),
        ("colgroup", "<div>x</div><col>", "<colgroup<col>>"),
        (
            "head",
            "<frameset></frameset><title>x</title>",
            "<head<title'x'>>",
        ),
    ] {
        let (doc, at) = parse_fragment(markup, tag);
        assert_eq!(tree(&doc, at), expected, "{tag}: {markup}");
    }
}

#[test]
fn fragment_rows_and_sections_accept_their_children_without_extra_wrappers() {
    let children = |context: &str, input: &str| {
        let (doc, root) = parse_fragment(input, context);
        doc.nodes[root]
            .children
            .iter()
            .map(|&i| tree(&doc, i))
            .collect::<String>()
    };
    let row = "<tr><td>x</td></tr>";
    let groups = format!("<thead>{row}</thead><tfoot>{row}</tfoot>");
    let nested = "<tr><td><table><tbody><tr><td>x</td></tr></tbody></table></td></tr>";
    assert_eq!(children("tr", row), "<td'x'>");
    assert_eq!(children("tr", &groups), "<td'x'><td'x'>");
    assert_eq!(children("tr", nested), "<td<table<tbody<tr<td'x'>>>>>");
    for group in ["tbody", "thead", "tfoot"] {
        let wrapped = format!("<{group}>{row}</{group}>");
        assert_eq!(children(group, &wrapped), "<tr<td'x'>>");
        assert_eq!(children(group, &groups), "<tr<td'x'>><tr<td'x'>>");
        assert_eq!(
            children(group, "<td>x</td><th>y</th>"),
            "<tr<td'x'><th'y'>>"
        );
        assert_eq!(children(group, nested), "<tr<td<table<tbody<tr<td'x'>>>>>>");
    }
}

/// The tree in short: each element with its name, and each text in quotes.
fn tree(doc: &HtmlDocument, at: usize) -> String {
    let node = &doc.nodes[at];
    let inner = node.children.iter().map(|&child| tree(doc, child));
    let inner = inner.collect::<String>();
    match &node.kind {
        HtmlNodeKind::Document => inner,
        HtmlNodeKind::Element { tag, .. } => format!("<{tag}{inner}>"),
        HtmlNodeKind::Text { text } => format!("'{text}'"),
    }
}

/// HTML Standard §13.2.6.4.7 and §13.2.6.4.16. The trees are those of a browser.
#[test]
fn a_tag_that_the_standard_ignores_leaves_the_tree_as_without_it() {
    for (body, expected) in [
        ("<div>a</span>b</div>", "<div'ab'>"),
        ("<div>a</b></div>", "<div'a'>"),
        ("<img></img><div></section></form></div>", "<img><div>"),
        ("<h1>a</h1></h2>", "<h1'a'>"),
        // The search for the open element stops at another one.
        ("<span>a<div>b</span>c</div></span>", "<span'a'<div'bc'>>"),
        ("<ul><li>a<ol></li></ol></li></ul>", "<ul<li'a'<ol>>>"),
        (
            "<div><table><tr><td>a</div>b</td></tr></table></div>",
            "<div<table<tbody<tr<td'ab'>>>>>",
        ),
        // Parts of a table without a table.
        ("<div>a<tr><td>b</td></tr></div>", "<div'ab'>"),
        ("<template><br><td>a</td></template>", "<template<br>'a'>"),
        (
            "<template><html><head></head><body><p>a</p></body></html></template>",
            "<template<p'a'>>",
        ),
        ("<template><body><tr>a</tr></template>", "<template'a'>"),
        (
            "<svg><foreignObject>a<td>b</foreignObject></svg>",
            "<svg<foreignObject'ab'>>",
        ),
    ] {
        let page = format!("<!doctype html><html><head></head><body>{body}</body></html>");
        let (doc, recovery) = parse_with_recovery(&page);
        assert_eq!(recovery, HtmlRecovery::IgnoredTag, "{body}");
        assert!(doc.parse_errors, "{body}");
        let expected = format!("<html<head><body{expected}>>");
        assert_eq!(tree(&doc, 0), expected, "{body}");
    }
}

/// The tree in the body of a page, and its recovery.
fn body_tree(body: &str) -> (String, HtmlRecovery) {
    let page = format!("<!doctype html><html><head></head><body>{body}</body></html>");
    let (doc, recovery) = parse_with_recovery(&page);
    let tree = tree(&doc, 0);
    let tree = tree.strip_prefix("<html<head><body");
    let tree = tree.and_then(|tree| tree.strip_suffix(">>"));
    (tree.expect("a body").to_owned(), recovery)
}

/// The start tags for which HTML Standard §13.2.6.4.7 closes a `p` element in button scope,
/// except `hr` and `plaintext`, which have no end tag.
const ENDS_PARAGRAPH: [&str; 39] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "li",
    "listing",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "ul",
    "xmp",
];

#[test]
fn a_block_ends_the_paragraph_around_it() {
    use HtmlRecovery::{EndedElement, None};
    for tag in ENDS_PARAGRAPH {
        let block = format!("<{tag}></{tag}>");
        // The paragraph is the innermost open element, or holds another one.
        let expected = (format!("<p'a'><{tag}>"), None);
        assert_eq!(body_tree(&format!("<p>a{block}")), expected, "{tag}");
        let expected = (format!("<p<span'a'>><{tag}>"), EndedElement);
        assert_eq!(body_tree(&format!("<p><span>a{block}")), expected, "{tag}");
        // Button scope stops at these elements, so the paragraph outside goes on.
        for (open, close, around) in [
            ("<button>", "</button>", ["<button", ">"]),
            ("<object>", "</object>", ["<object", ">"]),
        ] {
            let body = format!("<p>{open}{block}{close}</p>");
            let expected = (format!("<p{}<{tag}>{}>", around[0], around[1]), None);
            assert_eq!(body_tree(&body), expected, "{tag} in {open}");
        }
        let body = format!("<table><tr><td>{block}</td></tr></table>");
        let expected = format!("<table<tbody<tr<td<{tag}>>>>>");
        assert_eq!(body_tree(&body), (expected, None), "{tag} in a cell");
    }
    let expected = ("<p'a'><hr>'b'".to_owned(), None);
    assert_eq!(body_tree("<p>a<hr>b"), expected);
    // Nothing ends a `plaintext`, so its text goes on to the end of the page.
    let tree = body_tree("<p><span>a<plaintext>b").0;
    assert_eq!(tree, "<p<span'a'>><plaintext'b</body></html>'>");
}

/// §13.2.6.4.7: only a document in quirks mode keeps a table in the paragraph.
#[test]
fn a_table_stays_in_a_paragraph_in_quirks_mode() {
    let page = "<html><head></head><body><p>a<table></table></body></html>";
    for (doctype, expected) in [
        ("", "<html<head><body<p'a'<table>>>>"),
        ("<!doctype html>", "<html<head><body<p'a'><table>>>"),
    ] {
        let doc = parse(&format!("{doctype}{page}"));
        assert_eq!(tree(&doc, 0), expected, "{doctype}");
    }
}

/// The trees are those of a browser. `None` says that the parser met no error.
#[test]
fn an_element_ends_where_a_start_tag_ends_it() {
    use HtmlRecovery::{EndedElement, ImpliedParagraph, Incomplete, None};
    for (body, expected, recovery) in [
        // The end tag of an ended paragraph stands alone and inserts an empty one.
        ("<p>x<li>x</li></p>", "<p'x'><li'x'><p>", ImpliedParagraph),
        (
            "<p><center>y z</center></p>",
            "<p><center'y z'><p>",
            ImpliedParagraph,
        ),
        (
            "<p><summary>x</summary>y</p>",
            "<p><summary'x'>'y'<p>",
            ImpliedParagraph,
        ),
        (
            "<p><label><dl>y z</dl></label></p>",
            "<p<label>><dl'y z'><p>",
            EndedElement,
        ),
        // An item ends through `address`, `div` and `p`, but not through a list.
        (
            "<ul><li><span>a<li>b</ul>",
            "<ul<li<span'a'>><li'b'>>",
            EndedElement,
        ),
        (
            "<ul><li><div>a<li>b</ul>",
            "<ul<li<div'a'>><li'b'>>",
            EndedElement,
        ),
        ("<ul><li><p>a<li>b</ul>", "<ul<li<p'a'>><li'b'>>", None),
        (
            "<ul><li>a<ul><li>b</li></ul></li></ul>",
            "<ul<li'a'<ul<li'b'>>>>",
            None,
        ),
        (
            "<ul><li><section><li>a</li></section></li></ul>",
            "<ul<li<section<li'a'>>>>",
            None,
        ),
        (
            "<dl><dt><label>a<dd>b</dl>",
            "<dl<dt<label'a'>><dd'b'>>",
            EndedElement,
        ),
        // A cell ends with everything open in it.
        (
            "<table><tr><td><p>a<td>b</table>",
            "<table<tbody<tr<td<p'a'>><td'b'>>>>",
            None,
        ),
        (
            "<table><tr><td><div>a<td>b</table>",
            "<table<tbody<tr<td<div'a'>><td'b'>>>>",
            EndedElement,
        ),
        (
            "<table><tr><td><button>a<tr><td>b</table>",
            "<table<tbody<tr<td<button'a'>>><tr<td'b'>>>>",
            EndedElement,
        ),
        (
            "<table><tr><td><svg><foreignObject>a<td>b</table>",
            "<table<tbody<tr<td<svg<foreignObject'a'>>><td'b'>>>>",
            EndedElement,
        ),
        // It forgets the formatting elements in it.
        (
            "<table><tr><td><b>a<td>b</table>",
            "<table<tbody<tr<td<b'a'>><td'b'>>>>",
            EndedElement,
        ),
        // The part of an inner table belongs to that table.
        (
            "<table><tr><td><table><tr><td>a</table><td>b</table>",
            "<table<tbody<tr<td<table<tbody<tr<td'a'>>>>><td'b'>>>>",
            None,
        ),
        // Together with a tag that is ignored.
        (
            "<p><span>a<div>b</span></div>",
            "<p<span'a'>><div'b'>",
            EndedElement,
        ),
    ] {
        let expected = (expected.to_owned(), recovery);
        assert_eq!(body_tree(body), expected, "{body}");
    }
    for body in [
        // The formatting element opens again behind the end.
        "<p><b>a<div>b</div>",
        "<ul><li><a>a<li>b</ul>",
        "<table><tr><td><b><object><i>a<td>b</table>",
        // Another kind of error.
        "<p><span>a<div>b</div><i class=a class=b></i>",
    ] {
        assert_eq!(body_tree(body).1, Incomplete, "{body}");
    }
}

/// §13.2.6.4.19: text after the body goes on in the body, and in its last text.
#[test]
fn text_after_the_body_continues_its_last_text() {
    for (end, expected) in [
        ("a</body>b</html>c", "'abc'"),
        ("a</body>b&amp;c</html>", "'ab&c'"),
        ("a</body> b", "'a b'"),
        ("<p>a</p></body>b&amp;c</body>d", "<p'a'>'b&cd'"),
        ("a<!--x--></body>b", "'a''b'"),
        // This comment stands behind the body.
        ("a</body><!--x-->b", "'ab'"),
        ("a</body>b<!--x-->c", "'ab''c'"),
    ] {
        let doc = parse(&format!("<!doctype html><html><head></head><body>{end}"));
        let expected = format!("<html<head><body{expected}>>");
        assert_eq!(tree(&doc, 0), expected, "{end}");
    }
}

#[test]
fn an_error_that_can_change_the_tree_is_not_an_ignored_tag() {
    for body in [
        // These two insert an element.
        "<div></p></div>",
        "<div></br></div>",
        // The tag closes another element, or moves one.
        "<h1>a</h2>",
        "<b>a<div>b</b>c</div>",
        "<div><span></div>",
        // The tag closes the group in which it stands.
        "<table><colgroup></span><col></colgroup></table>",
        "<template><colgroup><body><col></colgroup></template>",
        "<svg></span></svg>",
        // Not proven: an end tag inside foreign content.
        "<svg><foreignObject><p></span></p></foreignObject></svg>",
        // This parser has closed what the standard keeps open.
        "<div>a</div></body></span><p>b</p>",
        // Two kinds of errors are not proven together.
        "<div></span></div><i class=a class=b></i>",
    ] {
        let page = format!("<!doctype html><html><head></head><body>{body}</body></html>");
        let recovery = parse_with_recovery(&page).1;
        assert_eq!(recovery, HtmlRecovery::Incomplete, "{body}");
    }
}

/// HTML Standard §13.2.6.4.16: what a template holds has no structure of a document.
#[test]
fn a_template_ignores_the_tags_of_the_document_structure() {
    let inside = "<template><html lang=ko><head><title>I</title></head><body class=in><p>x</p></body></html></template>";
    for page in [
        format!(
            "<!doctype html><html lang=en><head>{inside}</head><body class=a><i>y</i></body></html>"
        ),
        format!(
            "<!doctype html><html lang=en><head></head><body class=a>{inside}<i>y</i></body></html>"
        ),
    ] {
        let doc = parse(&page);
        let inner = doc.nodes.iter().find(|node| node.tag() == Some("template"));
        let inner = inner.expect("a template").children.iter();
        let inner: Vec<_> = inner.map(|&child| doc.nodes[child].tag()).collect();
        assert_eq!(inner, [Some("title"), Some("p")], "{page}");
        let own = structure(&doc);
        assert_eq!(own.len(), 3, "{own:?}");
        assert!(own[0].starts_with("html lang=en: head body"), "{own:?}");
        assert!(
            own[2].starts_with("body class=a: ") && own[2].ends_with('i'),
            "{own:?}"
        );
    }
}

/// The structure of the document is outside a fragment, so its tags say nothing there.
#[test]
fn a_fragment_ignores_the_tags_of_the_document_structure() {
    let markup = "<!doctype html><html lang=en><head><title>T</title></head><body class=a><p>x</p>";
    for context in ["div", "body", "template"] {
        let (doc, at) = parse_fragment(markup, context);
        let children = doc.nodes[at].children.iter();
        let tags: Vec<_> = children.map(|&child| doc.nodes[child].tag()).collect();
        assert_eq!(tags, [Some("title"), Some("p")], "{context}");
    }
}

/// Where each structure element stands, with its attributes, and what the head and body hold.
fn structure(doc: &HtmlDocument) -> Vec<String> {
    let named = |tag: &str| {
        doc.nodes
            .iter()
            .filter(move |node| node.tag() == Some(tag))
            .map(|node| {
                let attrs = node.attrs().iter().map(|attr| {
                    let value = attr.value.as_deref().unwrap_or_default();
                    format!(" {}={value}", attr.name)
                });
                let children = node.children.iter();
                let children = children.filter_map(|&child| doc.nodes[child].tag());
                let children = children.collect::<Vec<_>>().join(" ");
                format!(
                    "{}{}: {children}",
                    node.tag().unwrap_or_default(),
                    attrs.collect::<String>()
                )
            })
            .collect::<Vec<_>>()
    };
    ["html", "head", "body"]
        .into_iter()
        .flat_map(named)
        .collect()
}

/// HTML Standard §13.2.6.4.4, §13.2.6.4.6 and §13.2.6.4.7.
#[test]
fn a_written_structure_tag_joins_the_element_that_was_implied() {
    for (html, expected) in [
        (
            "<!doctype html><meta charset=utf-8><html lang=en><head id=no><title>T</title></head><body class=a><p>x</p></body></html>",
            [
                "html lang=en: head body",
                "head: meta title",
                "body class=a: p",
            ],
        ),
        // The first value of an attribute stays.
        (
            "<html lang=en><head></head><html lang=ko dir=rtl><p>x</p><body class=a><body class=b id=c>",
            [
                "html lang=en dir=rtl: head body",
                "head: ",
                "body class=a id=c: p",
            ],
        ),
        (
            "<p>x</p></body></html><body id=late><html lang=en><i>y</i>",
            ["html lang=en: head body", "head: ", "body id=late: p i"],
        ),
        (
            "<head></head><head><p>x</p>",
            ["html: head body", "head: ", "body: p"],
        ),
    ] {
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::RepeatedStructure, "{html}");
        assert!(doc.parse_errors, "{html}");
        assert_eq!(structure(&doc), expected, "{html}");
    }
    // Nothing is repeated when each tag stands once.
    let written = "<!doctype html><html lang=en><head><meta charset=utf-8></head><body><p>x</p></body></html>";
    let (doc, recovery) = parse_with_recovery(written);
    assert_eq!(recovery, HtmlRecovery::None);
    assert_eq!(
        structure(&doc),
        ["html lang=en: head body", "head: meta", "body: p"]
    );
}

#[test]
fn only_a_repeated_tag_gives_joined_attributes() {
    let joined = |html: &str| {
        let elements = joined_structure_attributes(html).into_iter();
        let text = |(name, attributes): (String, Vec<(String, String)>)| {
            let pairs = attributes
                .iter()
                .map(|(name, value)| format!(" {name}={value}"));
            name + &pairs.collect::<String>()
        };
        elements.map(text).collect::<Vec<_>>()
    };
    let page = "<html lang=en><head></head><body class=a><html lang=ko dir=ltr><body class=b id=c hidden>x";
    assert_eq!(
        joined(page),
        ["html lang=en dir=ltr", "body class=a id=c hidden="]
    );
    // Another error on the page does not change what the tags say.
    let page = "<body title='&lt;'><i><b></i></b><body title=other>";
    assert_eq!(joined(page), ["html", "body title=<"]);
    for page in [
        "<html lang=en><head></head><body class=a>x",
        "<meta charset=utf-8><p>x</p>",
        "<head></head><head><p>x</p>",
        "<body><template><body class=a></template>",
    ] {
        assert!(joined(page).is_empty(), "{page}");
    }
}

#[test]
fn a_repeated_structure_tag_does_not_cover_other_errors() {
    let start = "<!doctype html><meta charset=utf-8><html>";
    for rest in [
        "<body><div>",
        "<body><i id=a id=b></i>",
        "<body><p class='",
        "<body><template><body></template>",
        "<frameset></frameset><body>",
    ] {
        let html = format!("{start}{rest}");
        assert_eq!(
            parse_with_recovery(&html).1,
            HtmlRecovery::Incomplete,
            "{html}"
        );
    }
}
