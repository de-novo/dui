//! A followed page ends with the process that reads what it says, which also has to know what a
//! page loaded that never comes to rest.
use super::{
    BrowserlessExecutionJob, BrowserlessRenderer, Renderer as _, Server, json,
    live::{Page, result},
};
use dui_ports::{FollowEnd, FollowStep};

const LISTENS: &str = "<!doctype html><script>new EventSource('/events')</script>";

fn follow(page: &str, files: &[super::File<'_>]) -> Page {
    Page::follow(Server::new(page, files), &[])
}

#[test]
fn page_ends_when_its_caller_is_gone() {
    let mut page = follow(LISTENS, &[]);
    page.next();
    page.hang_up();
    page.ended();
}

/// Such a page would wait for ever for the thread that asks the server.
#[test]
fn page_opens_in_a_folder_that_is_gone_and_ends() {
    // Runs in the worker before anything else.
    let remove = "data:text/javascript,import{rmdirSync}from'node:fs';rmdirSync(process.cwd());";
    let server = Server::new(LISTENS, &[]);
    let mut page = Page::launch(server, json!({}), &["--import", remove], |_| Vec::new());
    page.expect("opened");
    assert!(!page.works_in().exists(), "the folder is still there");
    page.hang_up();
    page.ended();
}

#[test]
fn endless_page_ends_when_its_caller_is_gone() {
    let mut page = follow(
        "<!doctype html><script type='module' src='/endless.js'></script>",
        &[("/endless.js", "text/javascript", "for (;;);")],
    );
    page.loads("/endless.js");
    page.hang_up();
    page.ended();
}

#[test]
fn page_says_that_it_heard_the_server_before_it_takes_the_change_in() {
    let page = follow(
        r#"<!doctype html><p>1</p><script>
        new EventSource("/events").onmessage = ({ data }) => {
          const shown = document.querySelector("p");
          if (shown.textContent !== data) shown.textContent = data;
        };
      </script>"#,
        &[],
    );
    assert_eq!(page.word()["follow"], "opened");
    while page.word()["follow"] != "unchanged" {}
    let words = [("2", "changed"), ("2", "unchanged"), ("3", "changed")].map(|(word, result)| {
        page.server.send(word);
        let queued = page.word();
        assert_eq!(queued["follow"], "queued");
        assert_eq!(page.word(), json!({"follow": "heard"}));
        assert_eq!(page.word()["follow"], result);
        queued["word"]
            .as_str()
            .expect("what the server said")
            .to_owned()
    });
    assert_eq!(words[0], words[1], "the server repeats itself");
    assert_ne!(words[0], words[2]);
}

#[test]
fn page_says_when_it_listens_between_what_it_loaded_and_what_it_hears() {
    let page = follow(LISTENS, &[]);
    for word in ["opened", "heard", "listens", "unchanged"] {
        assert_eq!(page.word()["follow"], word);
    }
    page.server.send("2");
    // It listens already.
    for word in ["queued", "heard", "unchanged"] {
        assert_eq!(page.word()["follow"], word);
    }
}

#[test]
fn what_an_endless_page_loaded_is_known_while_it_computes() {
    let page = follow(
        "<!doctype html><script type='module' src='/main.js'></script>",
        &[
            ("/main.js", "text/javascript", "import '/endless.js';"),
            ("/endless.js", "text/javascript", "for (;;);"),
        ],
    );
    page.loads("/endless.js");
    assert!(page.loaded().iter().any(|path| path == "/main.js"));
}

/// Without that nobody would find out that a page waits in vain for a word of the server.
#[test]
fn a_silence_of_the_page_is_told_once_each_time() {
    let server = Server::new(LISTENS, &[]);
    let root = tempfile::tempdir().expect("served scratch");
    let html = root.path().join("index.html");
    std::fs::write(&html, "").expect("input");
    let job = BrowserlessExecutionJob {
        state: json!({}),
        served: true,
        served_address: Some(server.address.ip()),
        base_url: format!("http://{}/", server.address),
        artifact_root: root.path().into(),
        html,
        ..BrowserlessExecutionJob::default()
    };
    let (mut listens, mut sent, mut was_quiet) = (false, false, false);
    let end = BrowserlessRenderer::new().follow_browserless(&job, None, &mut |step| {
        let is_quiet = matches!(step, FollowStep::Quiet);
        assert!(!(is_quiet && was_quiet), "the same silence is told twice");
        was_quiet = is_quiet;
        listens |= matches!(step, FollowStep::Listens(_));
        if is_quiet && listens {
            if sent {
                return false;
            }
            server.send("save");
            sent = true;
        }
        true
    });
    assert_eq!(end.expect("the page"), FollowEnd::Stopped);
}

/// The part `field` of the report after a write that mutates no node.
fn written(change: &str, field: &str) -> String {
    let page = follow(
        &format!(
            "<!doctype html><style>p {{ display:block }}</style><p>text</p><input><script>
        new EventSource('/events').onmessage = () => {{ {change}; }};
      </script>"
        ),
        &[],
    );
    page.opened();
    page.server.send("save");
    result(&page.expect("changed"))[field].to_string()
}

#[test]
fn cssom_write_without_a_dom_mutation_publishes_a_picture() {
    let sheets = written(
        "document.styleSheets[0].insertRule('p { color: red; }')",
        "stylesheets",
    );
    assert!(sheets.contains("color: red"), "{sheets}");
}

#[test]
fn control_write_without_a_dom_mutation_publishes_a_picture() {
    let tree = written("document.querySelector('input').value = 'new'", "tree");
    assert!(tree.contains(r#""new""#), "{tree}");
}
