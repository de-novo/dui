use super::super::{browser, server, verify};
use crate::Result;
use serde_json::{Value, json};
use std::fs;

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Value {
    json!({"left":left,"top":top,"right":right,"bottom":bottom,"width":right-left,"height":bottom-top})
}

fn measured() -> Value {
    json!({
        "ref":"v1.2.3",
        "guide":"https://github.com/de-novo/dui/blob/v1.2.3/README.ko.md",
        "quick":"https://github.com/de-novo/dui/blob/main/README.ko.md#first-run",
        "content":rect(20, 80, 370, 400),
        "header":rect(0, 0, 390, 60),
        "brand":rect(20, 20, 80, 40),
        "actions":rect(300, 10, 370, 50),
        "viewport":390, "scroll":390,
        "main":rect(0, 60, 390, 900), "padding":20,
        "nav":rect(90, 20, 290, 40),
        "links":[rect(90, 20, 150, 40), rect(160, 20, 290, 40)],
        "commands":[{"box":rect(40, 200, 350, 279),"parent":rect(20, 100, 370, 300),"padding":20,"border":1}],
        "buttons":[{"box":rect(20, 420, 120, 460),"text":rect(30, 430, 110, 450)}],
    })
}

#[test]
fn a_page_passes_only_with_aligned_visible_and_current_content() -> Result {
    browser::boxes(&measured(), true, "ko")?;
    for (path, value) in [
        ("/ref", json!("")),
        (
            "/guide",
            json!("https://github.com/de-novo/dui/blob/main/README.ko.md"),
        ),
        (
            "/quick",
            json!("https://github.com/de-novo/dui/blob/v1.2.3/README.ko.md#first-run"),
        ),
        ("/brand/left", json!(22)),
        ("/actions/right", json!(368)),
        ("/brand/top", json!(22)),
        ("/content/top", json!(60)),
        ("/scroll", json!(392)),
        ("/links/0/left", json!(88)),
        ("/links/1/right", json!(292)),
        ("/commands/0/box/bottom", json!(277)),
        ("/buttons/0/text/left", json!(18)),
        ("/buttons/0/text/right", json!(122)),
        ("/buttons/0/text/top", json!(418)),
        ("/buttons/0/text/bottom", json!(462)),
        ("/viewport", Value::Null),
    ] {
        let mut page = measured();
        *page.pointer_mut(path).ok_or("missing field")? = value;
        assert!(browser::boxes(&page, true, "ko").is_err(), "{path}");
    }
    // Only the showcase page names the release.
    let mut page = measured();
    page["ref"] = Value::Null;
    browser::boxes(&page, false, "ko")
}

#[test]
fn local_paths_decode_once_and_stay_below_the_root() -> Result {
    let directory = tempfile::tempdir()?;
    let root = directory.path().canonicalize()?;
    let site = root.join("site");
    fs::create_dir(&site)?;
    for file in ["site/index.html", "site/test file", "private"] {
        fs::write(root.join(file), file)?;
    }
    assert_eq!(server::local(&site, "/")?, site.join("index.html"));
    assert_eq!(
        server::local(&site, "/test%20file")?,
        site.join("test file")
    );
    for path in ["/%2e%2e/private", "/../private", "/bad%", "/missing"] {
        assert!(server::local(&site, path).is_err(), "{path}");
    }
    Ok(())
}

#[test]
fn a_missing_demo_is_refused_before_a_browser_starts() -> Result {
    let site = tempfile::tempdir()?;
    fs::write(site.path().join("index.html"), "")?;
    let path = site.path().to_str().ok_or("Invalid path")?.to_owned();
    for args in [vec!["--pages-only".to_owned(), path.clone()], vec![path]] {
        let error = verify::run(&args).expect_err("The demo is missing");
        assert!(error.to_string().starts_with("Missing demo: "), "{error}");
    }
    Ok(())
}
