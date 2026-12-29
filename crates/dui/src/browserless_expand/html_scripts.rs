//! Owns reading the script tags of a built HTML document.

use std::{fs, path::Path};

pub(super) fn html_attributes(tag: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let bytes = tag.as_bytes();
    let mut cursor = 0usize;
    while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    while cursor < bytes.len() {
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] == b'>' || bytes[cursor] == b'/' {
            break;
        }
        let start = cursor;
        while cursor < bytes.len()
            && !bytes[cursor].is_ascii_whitespace()
            && !matches!(bytes[cursor], b'=' | b'>' | b'/')
        {
            cursor += 1;
        }
        let name = tag[start..cursor].to_ascii_lowercase();
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] != b'=' {
            attributes.push((name, String::new()));
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            break;
        }
        let value = if matches!(bytes[cursor], b'"' | b'\'') {
            let quote = bytes[cursor];
            cursor += 1;
            let start = cursor;
            while cursor < bytes.len() && bytes[cursor] != quote {
                cursor += 1;
            }
            let value = tag[start..cursor].to_owned();
            cursor = (cursor + 1).min(bytes.len());
            value
        } else {
            let start = cursor;
            while cursor < bytes.len()
                && !bytes[cursor].is_ascii_whitespace()
                && !matches!(bytes[cursor], b'>')
            {
                cursor += 1;
            }
            tag[start..cursor].to_owned()
        };
        attributes.push((name, value));
    }
    attributes
}

pub(super) fn module_script_evidence_from_html(html: &Path) -> Option<(Vec<String>, usize)> {
    let source = fs::read_to_string(html).ok()?;
    let lowercase = source.to_ascii_lowercase();
    let mut modules = Vec::new();
    let mut inline_modules = 0usize;
    let mut offset = 0usize;
    while let Some(relative) = lowercase[offset..].find("<script") {
        let start = offset + relative;
        let end = lowercase[start..].find('>').map(|width| start + width)?;
        let tag = &source[start..=end];
        let attributes = html_attributes(tag);
        let type_is_module = attributes
            .iter()
            .any(|(name, value)| name == "type" && value.eq_ignore_ascii_case("module"));
        if type_is_module {
            if let Some((_, src)) = attributes.iter().find(|(name, _)| name == "src") {
                modules.push(src.split(['?', '#']).next().unwrap_or(src).to_owned());
            } else {
                inline_modules += 1;
            }
        }
        offset = end + 1;
    }
    modules.sort();
    modules.dedup();
    Some((modules, inline_modules))
}

pub(super) fn html_has_module_scripts(html: &Path) -> bool {
    module_script_evidence_from_html(html)
        .is_some_and(|(modules, inline)| inline > 0 || !modules.is_empty())
}

#[derive(Debug, Default)]
pub(super) struct DocumentScripts {
    pub(super) tags: Vec<String>,
    // The first href only affects subsequent parser-inserted classic scripts.
    pub(super) base: Option<(usize, String)>,
}

fn collect_script_start_tags(
    doc: &dui_core::html_parser::HtmlDocument,
    index: usize,
    source: &str,
    scripts: &mut DocumentScripts,
) {
    let node = &doc.nodes[index];
    if let dui_core::html_parser::HtmlNodeKind::Element {
        tag,
        start_tag_start,
        start_tag_end,
        ..
    } = &node.kind
    {
        if matches!(tag.as_str(), "template" | "noscript") {
            return;
        }
        if tag == "base"
            && scripts.base.is_none()
            && let Some(href) = node.attr("href")
        {
            scripts.base = Some((
                scripts.tags.len(),
                crate::remote_resources::decode_attribute(href.unwrap_or_default()),
            ));
        }
        if tag == "script" {
            scripts
                .tags
                .push(source[*start_tag_start..*start_tag_end].to_owned());
            return;
        }
    }
    for &child in &node.children {
        collect_script_start_tags(doc, child, source, scripts);
    }
}

pub(super) fn html_script_start_tags(source: &str) -> Result<DocumentScripts, String> {
    let (doc, recovery) = dui_core::html_parser::parse_with_recovery(source);
    if recovery == dui_core::html_parser::HtmlRecovery::Incomplete {
        return Err("cannot parse HTML document completely".to_owned());
    }
    let mut scripts = DocumentScripts::default();
    collect_script_start_tags(&doc, 0, source, &mut scripts);
    Ok(scripts)
}

pub(super) fn attribute_value<'a>(
    attributes: &'a [(String, String)],
    name: &str,
) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(attribute, _)| attribute == name)
        .map(|(_, value)| value.as_str())
}

pub(super) fn classic_script_type(type_value: &str) -> bool {
    let essence = type_value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence.is_empty()
        || matches!(
            essence.as_str(),
            "application/ecmascript"
                | "application/javascript"
                | "application/x-ecmascript"
                | "application/x-javascript"
                | "text/ecmascript"
                | "text/javascript"
                | "text/javascript1.0"
                | "text/javascript1.1"
                | "text/javascript1.2"
                | "text/javascript1.3"
                | "text/javascript1.4"
                | "text/javascript1.5"
                | "text/jscript"
                | "text/livescript"
                | "text/x-ecmascript"
                | "text/x-javascript"
        )
}

#[cfg(test)]
mod tests {
    use super::html_script_start_tags;

    #[test]
    fn html_script_start_tags_parses_bare_gt_ampersand_and_svg_sprites() {
        let html = concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<title>App & Docs</title>",
            "<script type=\"module\" crossorigin src=\"/assets/index.js\"></script>",
            "<link rel=\"stylesheet\" crossorigin href=\"/assets/index.css\">",
            "</head><body>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
            "<defs><symbol id=\"a\"><path d=\"M0 0\" fill=\"#fff\"/></symbol></defs></svg>",
            "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
            "<template><script src=\"/inert.js\"></script></template>",
            "</body></html>"
        );
        let tags = html_script_start_tags(html)
            .expect("valid HTML must parse completely")
            .tags;
        assert_eq!(
            tags,
            vec!["<script type=\"module\" crossorigin src=\"/assets/index.js\">"]
        );
    }

    #[test]
    fn html_script_start_tags_keep_order_and_origin_after_redundant_markers() {
        let src = concat!(
            "<!doctype html><main data-a data-a>",
            "<script src='/local.js'></script>",
            "<template><script src='hidden.js'></script></template>",
            "<script async src='https://example.invalid/app.js'></script></main>"
        );
        assert_eq!(
            html_script_start_tags(src).expect("ordered tags").tags,
            [
                "<script src='/local.js'>",
                "<script async src='https://example.invalid/app.js'>"
            ]
        );
        for suffix in [
            "<i data-a=1 data-a=2></i>",
            "<script src=a src=a></script>",
            "<div>",
        ] {
            assert!(html_script_start_tags(&format!("{src}{suffix}")).is_err());
        }
    }

    #[test]
    fn recovered_flow_and_class_errors_do_not_hide_or_reorder_scripts() {
        for markup in [
            "<section><span></unknown> </section>",
            "<svg class=first class=second></svg>",
        ] {
            let src = format!(
                "<script src=a></script>{markup}<base href='/app/'><script async src=b></script>"
            );
            let scripts = html_script_start_tags(&src).expect("ordered scripts");
            assert_eq!(scripts.tags, ["<script src=a>", "<script async src=b>"]);
            assert_eq!(scripts.base, Some((1, "/app/".to_owned())));
            for tail in ["<script src=a src=b></script>", "<section>", "<i class='"] {
                assert!(html_script_start_tags(&format!("{src}{tail}")).is_err());
            }
        }
    }

    #[test]
    fn a_charset_before_the_written_html_tag_leaves_the_scripts_proven() {
        let head = "<!doctype html>\n<meta charset=utf-8>\n<html>\n<head>\n<base href='/app/'>";
        let source = format!(
            "{head}<script src=a></script>\n</head>\n<body>\n<p>x</p><script src=b></script></body></html>\n"
        );
        let scripts = html_script_start_tags(&source).expect("ordered scripts");
        assert_eq!(scripts.tags, ["<script src=a>", "<script src=b>"]);
        assert_eq!(scripts.base, Some((0, "/app/".to_owned())));
        for tail in ["<section>", "<script src=a src=b></script>", "<i class='"] {
            assert!(html_script_start_tags(&format!("{source}{tail}")).is_err());
        }
    }

    #[test]
    fn html_script_start_tags_rejects_unparseable_tail() {
        let html = "<!doctype html><html><head><script type=\"module\" src=\"/a.js\"></script></head><body><div class=\"unclosed";
        let err = html_script_start_tags(html).expect_err("truncated HTML must fail");
        assert_eq!(err, "cannot parse HTML document completely");
    }
}
