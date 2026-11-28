use scraper::{Html, Selector};
use std::io::{self, BufRead};
fn main() {
    let doc = Html::parse_document(
        r#"<main class="theme"><section><i data-key="a" class="tag"></i><b data-key="b" class="tag hot" data-state="ON"></b><em data-key="c"></em><b data-key="d" class="tag"></b></section></main>"#,
    );
    for line in io::stdin().lock().lines() {
        let s = line.unwrap();
        match Selector::parse(&s) {
            Ok(selector) => println!(
                "{}",
                doc.select(&selector)
                    .filter_map(|el| el.value().attr("data-key"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Err(_) => println!("unsupported"),
        }
    }
}
