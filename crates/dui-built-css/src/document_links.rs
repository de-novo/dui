//! Reads the stylesheet and script addresses of a built document.

use dui_core::source_model as m;

pub(crate) struct StylesheetLink {
    pub(crate) href: String,
    pub(crate) unconditional: bool,
}

pub(crate) fn scan_html(src: &str) -> (Vec<StylesheetLink>, Vec<String>) {
    let (doc, recovery) = dui_core::html_parser::parse_with_recovery(src);
    if recovery == dui_core::html_parser::HtmlRecovery::Incomplete {
        return (vec![], vec![]);
    }
    let mut stylesheets = Vec::new();
    let mut scripts = Vec::new();
    fn visit(
        doc: &dui_core::html_parser::HtmlDocument,
        index: usize,
        stylesheets: &mut Vec<StylesheetLink>,
        scripts: &mut Vec<String>,
    ) {
        let node = &doc.nodes[index];
        match node.tag() {
            Some("template") => return,
            Some("link") => {
                let rel = node.attr("rel").flatten().unwrap_or_default();
                if rel
                    .split_ascii_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("stylesheet"))
                    && let Some(Some(href)) = node.attr("href")
                {
                    let evidence = m::static_font_sheet_screen_evidence(
                        node.attr("media").flatten(),
                        node.attrs()
                            .iter()
                            .any(|attr| attr.qualified_name().starts_with("on")),
                    );
                    stylesheets.push(StylesheetLink {
                        href: href.to_owned(),
                        unconditional: evidence.status == m::FontFaceScreenApplicability::Applies
                            && node.attr("disabled").is_none()
                            && !rel
                                .split_ascii_whitespace()
                                .any(|part| part.eq_ignore_ascii_case("alternate")),
                    });
                }
            }
            Some("script") => {
                if let Some(Some(script_src)) = node.attr("src") {
                    scripts.push(script_src.to_owned());
                }
            }
            _ => {}
        }
        for &child in &node.children {
            visit(doc, child, stylesheets, scripts);
        }
    }
    visit(&doc, 0, &mut stylesheets, &mut scripts);
    (stylesheets, scripts)
}
