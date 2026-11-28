use scraper::{Html, Selector};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, io};
// This adapter parses light-DOM documents. A bare shadow host branch matches no element.
fn document_selector(css: &str, stock: bool) -> Option<Selector> {
    if stock || !css.contains(":host") {
        return Selector::parse(css).ok();
    }
    let mut parser = cssparser::Parser::new(css);
    let branches = parser
        .parse_comma_separated(|branch| {
            let start = branch.position();
            while branch.next_including_whitespace_and_comments().is_ok() {}
            Ok::<_, cssparser::ParseError<()>>(branch.slice_from(start).trim())
        })
        .ok()?;
    let branches: Vec<_> = branches
        .into_iter()
        .map(|s| if s == ":host" { ":not(*)" } else { s })
        .collect();
    Selector::parse(&branches.join(",")).ok()
}

#[test]
fn document_host_lists() {
    let doc = Html::parse_document("<div title='x,y'></div>");
    for (s, expected) in [
        (":host", 0),
        (":host, :root", 1),
        (":root,:host", 1),
        ("[title='x,y'],:host", 1),
        (":is(div,p),:host", 1),
    ] {
        assert_eq!(
            document_selector(s, false).map(|q| doc.select(&q).count()),
            Some(expected)
        );
    }
    assert!(document_selector(":root,:host,:unknown", false).is_none());
}

fn main() -> Result<(), Box<dyn Error>> {
    let input: Value = serde_json::from_reader(io::stdin())?;
    let doc = Html::parse_document(input["html"].as_str().ok_or("html")?);
    let mut matches = BTreeMap::new();
    let mut unsupported = Vec::new();
    let stock = std::env::args().any(|arg| arg == "--stock");
    for s in input["selectors"].as_array().ok_or("selectors")? {
        let s = s.as_str().ok_or("selector")?;
        match document_selector(s, stock) {
            Some(sel) => {
                matches.insert(
                    s,
                    doc.select(&sel)
                        .filter_map(|e| e.value().attr("data-duip"))
                        .collect::<Vec<_>>(),
                );
            }
            None => unsupported.push(s),
        }
    }
    println!("{}", json!({"matches":matches,"unsupported":unsupported}));
    Ok(())
}
