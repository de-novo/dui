use super::{
    Path, Server, Value, json,
    live::{Page, result},
};
const REPAIRED: &str = "/src/part.ts?t=2";
const REJECT: &str = "Promise.reject(new Error('nobody handles this'))";
const TIMER: &str = "setTimeout(() => { throw new Error('nobody handles this'); }, 50)";
const LOG: &str = "console.error(new Error('no answer'))";

fn mapped(server: &Server, path: &str, script: &str) {
    // The second generated line maps to src/part.ts at 5:3.
    server.set(path,"text/javascript",&format!("{script}\n//# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJzb3VyY2VzIjpbInBhcnQudHMiXSwibmFtZXMiOltdLCJtYXBwaW5ncyI6IjtBQUlFIn0="));
}
fn show(text: &str) -> String {
    format!("document.querySelector('p').textContent = '{text}';")
}
fn draw(text: &str, fault: &str) -> String {
    format!("{}\n{fault};", show(text))
}
fn start(first: &str, versions: &[(&str, &str)], record: Option<&Path>) -> (Page, Value) {
    let server = Server::new(
        r#"<!doctype html><p>first</p><script type="module" src="/main.js"></script>"#,
        &[
            (
                "/main.js",
                "text/javascript",
                "new EventSource('/events').onmessage = ({ data }) => import(data); import('/src/part.ts');",
            ),
            (
                "/other.js",
                "text/javascript",
                "document.querySelector('p').title = 'other';",
            ),
        ],
    );
    mapped(&server, "/src/part.ts", first);
    mapped(&server, REPAIRED, &show("repaired"));
    for &(path, script) in versions {
        mapped(&server, path, script);
    }
    let page = Page::start(server, json!({}), record);
    let drawn = page.opened();
    (page, drawn)
}
fn reload(page: &Page, path: &str) -> Value {
    page.server.send(path);
    let report = result(&page.next());
    assert_eq!(page.expect("reload")["because"], "errors");
    report
}
fn count(report: &Value) -> usize {
    ["errors", "loggedErrors"]
        .iter()
        .map(|k| report[*k].as_array().expect("errors").len())
        .sum()
}
fn check(report: &Value, key: &str, message: &str) {
    let errors = report[key].as_array().expect("errors");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0]["message"], message);
    assert_eq!(
        errors[0]["place"],
        json!({"file":"src/part.ts","line":5,"column":3})
    );
}
fn text(report: &Value, expected: &str) {
    let html = report["html"].as_str().expect("page");
    let p = html
        .split_once("<p>")
        .map(|v| v.1)
        .or_else(|| html.split_once("<p ")?.1.split_once('>').map(|v| v.1))
        .expect("paragraph");
    assert_eq!(p.split_once("</p>").expect("end").0, expected);
}

#[test]
fn error_after_drawing_preserves_the_page_until_repaired() {
    for fault in [
        REJECT,
        TIMER,
        "addEventListener('part', () => { throw new Error('nobody handles this'); }), dispatchEvent(new Event('part'))",
    ] {
        let (page, drawn) = start(&draw("drawn", fault), &[], None);
        text(&drawn, "drawn");
        assert_eq!(drawn["completedWithoutFatalError"], true);
        check(&drawn, "errors", "nobody handles this");
        let repaired = reload(&page, REPAIRED);
        text(&repaired, "repaired");
        assert_eq!(repaired["errors"], json!([]));
    }
}
#[test]
fn unrelated_edits_preserve_the_error() {
    for fault in [REJECT, LOG] {
        let (page, drawn) = start(
            &draw("drawn", fault),
            &[
                ("/other.js?t=2", &show("second")),
                ("/other.js?t=3", &show("third")),
            ],
            None,
        );
        assert_eq!(count(&drawn), 1);
        for save in ["/other.js", "/other.js?t=2", "/other.js?t=3"] {
            assert_eq!(count(&page.change(save)), 1);
        }
        assert_eq!(count(&reload(&page, REPAIRED)), 0);
    }
}
#[test]
fn repeated_error_only_reopens_once_unless_a_save_shows_nothing() {
    for fault in [REJECT, LOG] {
        let folder = tempfile::tempdir().expect("record");
        let open = || {
            start(
                &draw("drawn", fault),
                &[
                    (REPAIRED, &draw("saved", &format!("\n\n{fault}"))),
                    ("/src/part.ts?t=3", "'the same picture';"),
                ],
                Some(&folder.path().join("errors")),
            )
            .0
        };
        reload(&open(), REPAIRED);
        let page = open();
        for save in [REPAIRED, "/other.js"] {
            page.change(save);
        }
        reload(&page, "/src/part.ts?t=3");
    }
}
#[test]
fn empty_page_reopens_after_any_save() {
    let (page, drawn) = start(
        &format!("document.body.replaceChildren(document.createElement('main'));\n{REJECT};"),
        &[(
            "/other.js?t=2",
            "document.querySelector('main').title = 'other';",
        )],
        None,
    );
    for report in [drawn, reload(&page, "/other.js?t=2")] {
        assert_eq!(report["errors"].as_array().expect("errors").len(), 1);
    }
}
#[test]
fn logged_error_is_deduplicated_and_words_are_ignored() {
    let (page, drawn) = start(
        "\nconst fault = new Error('no part');\ntry { throw fault } catch (error) { console.error('%o', error); console.error('words'); console.error(error); }",
        &[],
        None,
    );
    assert_eq!(drawn["errors"], json!([]));
    check(&drawn, "loggedErrors", "no part");
    assert_eq!(reload(&page, REPAIRED)["loggedErrors"], json!([]));
    let (page, drawn) = start(
        "\nconsole.error('a warning'); console.error('%s', 'another');",
        &[],
        None,
    );
    assert_eq!(count(&drawn), 0);
    page.change(REPAIRED);
    page.change("/other.js");
}
#[test]
fn successive_failures_and_repairs_keep_the_same_document() {
    let cases = [
        (draw("sorry", REJECT), "sorry", 1),
        (draw("sorry", TIMER), "sorry", 1),
        (show("whole"), "whole", 0),
        (format!("\n{REJECT};"), "whole", 1),
        (String::new(), "whole", 0),
        (draw("sorry", REJECT), "sorry", 1),
        (String::new(), "sorry", 0),
        (show("whole"), "whole", 0),
    ];
    let (page, _) = start(&show("whole"), &[], None);
    for (i, (script, expected, errors)) in cases.iter().enumerate() {
        let path = format!("/src/part.ts?t={}", i + 2);
        mapped(&page.server, &path, script);
        let report = page.change(&path);
        text(&report, expected);
        assert_eq!(report["errors"].as_array().expect("errors").len(), *errors);
    }
}
#[test]
fn only_a_new_version_clears_a_refused_import() {
    let (page, _) = start(
        &show("drawn"),
        &[(
            "/cached.js",
            "import '/src/part.ts'; document.querySelector('p').title = 'cached';",
        )],
        None,
    );
    for path in ["/src/part.ts?t=1", "/other.js", "/cached.js"] {
        let report = page.change(path);
        assert_eq!(report["completedWithoutFatalError"], false);
        assert!(
            report["errors"][0]["message"]
                .as_str()
                .expect("message")
                .contains("part.ts?t=1")
        );
    }
    let report = page.change(REPAIRED);
    text(&report, "repaired");
    assert_eq!(report["errors"], json!([]));
    assert_eq!(report["completedWithoutFatalError"], true);
}
