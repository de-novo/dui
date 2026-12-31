//! `scrollHeight` of a list whose rows are paragraphs of text.

use crate::expanded::{expanded_root, find_element_by_tag, report_json};
use crate::fixture::write_fixture;
use crate::remote_fixture::{REMOTE_SHEET, run_expand_offline_with_home, seed_remote_cache};
use crate::runtime_fixture::insert_head_fixture_markup;

const FONT: &[u8] = include_bytes!(
    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf"
);
const FONT_URL: &str = "https://styles.example.test/files/probe.ttf";

const CSS: &str = "@font-face{font-family:Probe;src:url(files/probe.ttf) format('truetype')}\
body{margin:0}\
.list{width:200px;height:60px;overflow:auto;font:14px/20px Probe}\
.list p{margin:0;padding:8px}\
.low p{padding:0;line-height:8px}\
.fixed p{height:20px}\
.other{font-family:NotOnThisPage}";

const SCRIPT: &str = r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(main);
for (const name of ['plain', 'low', 'fixed', 'long', 'other']) {
  const list = main.appendChild(document.createElement('div'));
  list.className = 'list ' + name;
  for (let i = 0; i < 4; i++) {
    const row = list.appendChild(document.createElement('p'));
    row.textContent = name === 'long' ? 'w'.repeat(60) : 'some words that do not fit on one line of it';
  }
  const rows = [...list.children].reduce((sum, row) => sum + row.getBoundingClientRect().height, 0);
  main.dataset[name] = list.scrollHeight + ' of ' + rows;
}
"#;

#[test]
fn a_list_of_paragraphs_is_as_high_as_its_rows() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, SCRIPT);
    insert_head_fixture_markup(
        root,
        &format!(r#"<link rel="stylesheet" href="{REMOTE_SHEET}">"#),
    );
    let cache = root.join("remote-cache");
    seed_remote_cache(&cache, REMOTE_SHEET, "text/css", CSS.as_bytes());
    seed_remote_cache(&cache, FONT_URL, "font/ttf", FONT);
    let (out, path) = (root.join("out.json"), root.join("report.json"));
    let report = ["--execution-report", path.to_str().expect("report")];
    let (response, stderr) =
        run_expand_offline_with_home(root, &out, &cache, &root.join("home"), &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let page = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&page, "main").expect("main");
    let size = |name: &str| {
        let value = &main["props"][format!("data-{name}")]["value"];
        value.as_str().expect("a size").to_owned()
    };
    let reads = &report_json(&path)["layoutBridge"]["rounds"][0]["fontAdvances"];
    assert_eq!(size("plain"), "224 of 224", "{reads}");
    // Letters higher than the line, lines lower than the row, a word wider than the row, and
    // a font that the page does not have: how far the text reaches is not known.
    for name in ["low", "fixed", "long", "other"] {
        assert!(size(name).starts_with("NaN"), "{name}: {}", size(name));
    }
}
