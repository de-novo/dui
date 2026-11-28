use scraper::{Html, Selector};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, io};
fn main() -> Result<(), Box<dyn Error>> {
    let input: Value = serde_json::from_reader(io::stdin())?;
    let doc = Html::parse_document(input["html"].as_str().ok_or("html")?);
    let mut matches = BTreeMap::new();
    let mut unsupported = Vec::new();
    for s in input["selectors"].as_array().ok_or("selectors")? {
        let s = s.as_str().ok_or("selector")?;
        match Selector::parse(s) {
            Ok(sel) => {
                matches.insert(
                    s,
                    doc.select(&sel)
                        .filter_map(|e| e.value().attr("data-duip"))
                        .collect::<Vec<_>>(),
                );
            }
            Err(_) => unsupported.push(s),
        }
    }
    println!("{}", json!({"matches":matches,"unsupported":unsupported}));
    Ok(())
}
