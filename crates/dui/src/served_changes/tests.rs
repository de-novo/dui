use super::*;
use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    sync::Mutex,
    thread,
};

/// Answers with the text of a path, whatever its query says. `/random` has another one each
/// time, `{{id}}` stands for one, `{{saves}}` for a number
/// that grows after the first answer, and what has no text is refused.
struct Server {
    origin: Url,
    files: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Server {
    fn new(files: &[(&str, &str)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
        let origin = format!("http://{}/", listener.local_addr().expect("address"));
        let server = Self {
            origin: Url::parse(&origin).expect("origin"),
            files: Arc::default(),
        };
        server.save(files);
        let served = Arc::clone(&server.files);
        thread::spawn(move || {
            for (number, stream) in listener.incoming().enumerate() {
                let mut stream = stream.expect("connection");
                let mut head = [0; 2048];
                let length = stream.read(&mut head).expect("request");
                let head = String::from_utf8_lossy(&head[..length]).into_owned();
                let target = head.split(' ').nth(1).expect("target");
                let path = target.split('?').next().expect("path");
                let body = match path {
                    "/random" => Some(number.to_string()),
                    _ => {
                        let text = served.lock().expect("files").get(path).cloned();
                        text.map(|text| {
                            let saves = if number == 0 { "1" } else { "2" };
                            let text = text.replace("{{saves}}", saves);
                            text.replace("{{id}}", &number.to_string())
                        })
                    }
                };
                let (status, body) = body.map_or((500, String::new()), |body| (200, body));
                let length = body.len();
                let kind = if body.starts_with('<') {
                    "text/html;charset=utf-8"
                } else {
                    "text/plain"
                };
                let answer = format!(
                    "HTTP/1.1 {status} x\r\ncontent-type: {kind}\r\ncontent-length: {length}\r\n\r\n{body}"
                );
                stream.write_all(answer.as_bytes()).expect("answer");
            }
        });
        server
    }

    fn save(&self, files: &[(&str, &str)]) {
        let mut served = self.files.lock().expect("files");
        served.extend(
            files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), (*text).to_owned())),
        );
    }

    fn script(&self, path: &str) -> ServedInput {
        ServedInput {
            url: self.origin.join(path).expect("url").to_string(),
            destination: "script".to_owned(),
        }
    }

    /// What a screen records that loads all files now.
    fn recorded(&self) -> Recorded {
        let served = self.files.lock().expect("files");
        let answers = served.iter();
        answers
            .map(|(path, text)| {
                let digest = Some(digest(text.as_bytes()));
                (self.script(path), BTreeSet::from([digest]))
            })
            .collect()
    }
}

fn sheets(css: &str) -> Vec<Arc<str>> {
    vec![Arc::from(css)]
}

#[test]
fn an_answer_that_differs_each_time_is_no_change() {
    let server = Server::new(&[("/steady", "steady")]);
    let before = || BTreeSet::from([Some("before".to_owned())]);
    let paths = ["/steady", "/random", "/gone"];
    let recorded = paths.map(|path| (server.script(path), before())).into();
    let answers = ServedChanges::default()
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("the server answers");
    let steady = Some(digest(b"steady"));
    let expected = [
        (server.script("/steady"), steady),
        (server.script("/gone"), None),
    ];
    assert_eq!(answers.now, ServedInputs::from(expected));
    assert!(
        answers
            .harmless(&server.script("/steady"), "before")
            .is_none()
    );
}

#[test]
fn a_page_in_place_of_a_missing_image_or_font_is_a_refusal() {
    let server = Server::new(&[("/face.png", "<p>first</p>")]);
    let loaded = |destination: &str| ServedInput {
        destination: destination.to_owned(),
        ..server.script("/face.png")
    };
    let recorded: Recorded = ["image", "font", "empty"]
        .map(|destination| (loaded(destination), BTreeSet::from([None])))
        .into();
    let answers = ServedChanges::default()
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("answers");
    assert_eq!(answers.now[&loaded("image")], None);
    assert_eq!(answers.now[&loaded("font")], None);
    let page = Some(digest(b"<p>first</p>"));
    assert_eq!(answers.now[&loaded("empty")], page);

    server.save(&[("/face.png", "the bytes of a face")]);
    let answers = ServedChanges::default()
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("answers");
    let face = Some(digest(b"the bytes of a face"));
    assert_eq!(answers.now[&loaded("image")], face);
}

#[test]
fn a_server_that_is_not_there_says_nothing() {
    let free = TcpListener::bind("127.0.0.1:0").expect("listen");
    let origin = format!("http://{}/", free.local_addr().expect("address"));
    drop(free);
    let origin = Url::parse(&origin).expect("origin");
    let script = ServedInput {
        url: origin.join("a.js").expect("url").to_string(),
        destination: "script".to_owned(),
    };
    let recorded = Recorded::from([(script, BTreeSet::from([None]))]);
    assert!(
        ServedChanges::default()
            .look(&origin, &recorded, &[], |_| ())
            .is_none()
    );
}

/// How each file that changed since `recorded` is proven harmless.
fn harmless(server: &Server, recorded: &Recorded, answers: &ServedAnswers) -> Vec<String> {
    let mut found = Vec::new();
    for path in server.files.lock().expect("files").keys() {
        let input = server.script(path);
        for before in recorded[&input].iter().flatten() {
            match answers.harmless(&input, before) {
                Some(Harmless::Same) => found.push(format!("{path} same")),
                Some(Harmless::Restyled(_)) => found.push(format!("{path} restyled")),
                None => {}
            }
        }
    }
    found
}

#[test]
fn a_changed_file_changes_none_of_the_programs_that_import_it() {
    let server = Server::new(&[
        (
            "/main.js",
            "import \"/app.js\"; import \"./a.css\"; start()",
        ),
        ("/app.js", "import \"/b.js\"; app()"),
        ("/b.js", "b(1)"),
        ("/a.css", "const css = \".a{color:red}\""),
    ]);
    let recorded = server.recorded();
    let mut changes = ServedChanges::default();
    let look = |changes: &mut ServedChanges, css: &str| {
        let answers = changes.look(&server.origin, &recorded, &sheets(css), |_| ());
        answers.expect("the server answers")
    };
    look(&mut changes, ".a{color:red}");
    server.save(&[
        (
            "/main.js",
            "import \"/app.js?t=1\"; import \"./a.css\"; start()",
        ),
        ("/app.js", "import \"/b.js?t=1\"; app()"),
        ("/b.js", "b(2)"),
    ]);
    let answers = look(&mut changes, ".a{color:red}");
    assert_eq!(
        harmless(&server, &recorded, &answers),
        ["/app.js same", "/main.js same"]
    );
    // The next save, seen by a screen that was not loaded in between.
    server.save(&[
        (
            "/main.js",
            "import \"/app.js?t=1\"; import \"./a.css?t=2\"; start()",
        ),
        ("/b.js", "b(1)"),
        ("/a.css", "const css = \".a{color:blue}\""),
    ]);
    let answers = look(&mut changes, ".a{color:blue}");
    assert_eq!(
        harmless(&server, &recorded, &answers),
        ["/a.css restyled", "/app.js same", "/main.js same"]
    );
}

/// The files that count as other programs for a page that loaded these texts, which dui did not see.
fn new_programs(server: &Server, loaded: &[(&str, &str)]) -> Vec<String> {
    let digest = |text: &str| Some(digest(text.as_bytes()));
    let loaded: ServedInputs = loaded
        .iter()
        .map(|(path, text)| (server.script(path), digest(text)))
        .collect();
    let mut changes = ServedChanges::default();
    let mut now = changes.now(&server.origin, &loaded).expect("answers");
    now.retain(|input, answer| loaded[input] != *answer);
    let new = changes.new_programs(&server.origin, &loaded, now);
    let new = new.expect("answers");
    new.keys()
        .map(|input| input.url[server.origin.as_str().len() - 1..].to_owned())
        .collect()
}

#[test]
fn a_file_that_only_names_another_version_is_known_by_what_the_page_loaded() {
    let server = Server::new(&[
        ("/main.js", "import \"/app.js?t=3\"; start()"),
        (
            "/app.js",
            "import(\"./b.js?t=3&part=1\"); import \"./c.js\"",
        ),
        ("/b.js", "b(3)"),
        ("/c.js", "c()"),
    ]);
    let main = ("/main.js", "import \"/app.js?t=2\"; start()");
    let app = "import(\"./b.js?t=2&part=1\"); import \"./c.js\"";
    let loaded = [
        main,
        ("/app.js?t=2", app),
        ("/b.js?t=2&part=1", "b(2)"),
        ("/c.js", "c()"),
    ];
    assert_eq!(new_programs(&server, &loaded), ["/b.js?t=2&part=1"]);
    // Something else changed in it as well.
    let other = ("/main.js", "import \"/app.js?t=2\"; begin()");
    let mut loaded = loaded.to_vec();
    loaded[0] = other;
    let new = ["/b.js?t=2&part=1", "/main.js"];
    assert_eq!(new_programs(&server, &loaded), new);
    // It names a version that the page did not load.
    loaded[0] = ("/main.js", "import \"/app.js?t=1\"; start()");
    assert_eq!(new_programs(&server, &loaded), new);
}

#[test]
fn a_document_that_only_names_another_version_is_known_by_what_the_page_loaded() {
    let document = |version: &str, text: &str| {
        format!("<!doctype html><script type=module src=\"/main.js{version}\"></script>{text}")
    };
    let server = Server::new(&[("/", &document("?t=3", "")), ("/main.js", "start()")]);
    let is_new = |text: &str| {
        let page = ServedInput {
            url: server.origin.to_string(),
            destination: "document".to_owned(),
        };
        let digest = |text: &str| Some(digest(text.as_bytes()));
        let loaded = ServedInputs::from([
            (page.clone(), digest(text)),
            (server.script("/main.js"), digest("start()")),
        ]);
        let mut changes = ServedChanges::default();
        let mut now = changes.now(&server.origin, &loaded).expect("answers");
        now.retain(|input, _| *input == page);
        let new = changes.new_programs(&server.origin, &loaded, now);
        !new.expect("answers").is_empty()
    };
    assert!(!is_new(&document("", "")));
    assert!(is_new(&document("", "<p>more</p>")));
    assert!(is_new(&document("?t=1", "")), "the page did not load that");
}

/// One save changed both files, and a server gives a new version a new address.
#[test]
fn a_page_with_files_of_two_saves_is_known_also_by_new_addresses() {
    let server = Server::new(&[
        ("/main.js", "import \"/a.js?t=2\"; import \"/b.js?t=2\""),
        ("/a.js", "a(2)"),
        ("/b.js", "b(2)"),
    ]);
    let of = |files: &[(&str, &str)]| -> ServedInputs {
        let files = files.iter();
        files
            .map(|(path, text)| (server.script(path), Some(digest(text.as_bytes()))))
            .collect()
    };
    let start = of(&[
        ("/main.js", "import \"/a.js\"; import \"/b.js\""),
        ("/a.js", "a(1)"),
        ("/b.js", "b(1)"),
    ]);
    let is_of_one_save = |loaded: ServedInputs| {
        let mut changes = ServedChanges::default();
        let now = changes.now(&server.origin, &loaded).expect("answers");
        changes
            .is_of_one_save(&server.origin, &start, &loaded, &now)
            .expect("answers")
    };
    assert!(is_of_one_save(start.clone()));
    let new = [("/a.js?t=2", "a(2)"), ("/b.js?t=2", "b(2)")];
    assert!(is_of_one_save(of(&new)));
    assert!(!is_of_one_save(of(&[("/a.js", "a(1)"), new[1]])));
    assert!(!is_of_one_save(of(&[new[0], ("/b.js", "b(1)")])));
    // The page came to a save of this file that is not the last one.
    assert!(is_of_one_save(of(&[("/a.js?t=1", "a(1.5)")])));
}

#[test]
fn an_import_of_something_else_is_a_change() {
    let server = Server::new(&[
        ("/main.js", "import \"/a.js\""),
        ("/a.js", "1"),
        ("/b.js", "2"),
    ]);
    let recorded = server.recorded();
    let mut changes = ServedChanges::default();
    changes
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("answers");
    server.save(&[("/main.js", "import \"/b.js\"")]);
    let answers = changes
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("answers");
    assert!(harmless(&server, &recorded, &answers).is_empty());
}

#[test]
fn a_file_that_names_a_refused_one_by_another_address_is_no_other_program() {
    let server = Server::new(&[
        ("/main.js", "import \"/app.js\"; start()"),
        ("/app.js", "import \"/b.js\"; app()"),
        ("/b.js", "b(1)"),
    ]);
    let recorded = server.recorded();
    let mut changes = ServedChanges::default();
    let mut others = || {
        let look = changes.look(&server.origin, &recorded, &[], |_| ());
        let answers = look.expect("the server answers");
        ["/main.js", "/app.js", "/b.js"].map(|path| {
            let input = server.script(path);
            let mut before = recorded[&input].iter();
            before.any(|before| answers.is_other_program(&input, before))
        })
    };
    assert_eq!(others(), [false; 3]);
    server.files.lock().expect("files").remove("/b.js");
    server.save(&[
        ("/main.js", "import \"/app.js?t=1\"; start()"),
        ("/app.js", "import \"/b.js?t=1\"; app()"),
    ]);
    assert_eq!(others(), [false; 3]);
    // It needs the refused one no more.
    server.save(&[("/app.js", "app()")]);
    assert_eq!(others(), [false, true, false]);
}

/// Whether the document `before` needs no loading when the server answers `after` and `files`.
fn same_document(before: &str, after: &str, files: &[(&str, &str)]) -> bool {
    let server = Server::new(&[
        ("/main.js", "main()"),
        ("/a.css", ".a{}"),
        ("/page", before),
    ]);
    let document = ServedInput {
        destination: "document".to_owned(),
        ..server.script("/page")
    };
    let recorded = Recorded::from([(
        document.clone(),
        BTreeSet::from([Some(digest(before.as_bytes()))]),
    )]);
    let mut changes = ServedChanges::default();
    let mut look = || changes.look(&server.origin, &recorded, &[], |_| ());
    look().expect("the server answers");
    server.save(&[("/page", after)]);
    server.save(files);
    let answers = look().expect("the server answers");
    let proof = answers.harmless(&document, &digest(before.as_bytes()));
    matches!(proof, Some(Harmless::Same))
}

#[test]
fn a_document_whose_script_has_only_another_address_is_the_same() {
    let page = "<!doctype html><title>a</title><link rel=\"stylesheet\" href=\"a.css\"><div id=\"root\"></div><script type=\"module\" src=\"/main.js\"></script>";
    let saved = page.replace("/main.js", "/main.js?t=1&amp;v=2");
    assert!(same_document(page, &saved, &[]));
    assert!(same_document(&saved, page, &[]));
    assert!(same_document(
        page,
        &page.replace("a.css", "a.css?t=1"),
        &[]
    ));
    let other = [("/other.js", "other()")];
    for after in [
        page.replace("/main.js", "/other.js"),
        page.replace("root", "app"),
        page.replace("<title>a", "<title>b"),
        page.replace("type=\"module\" src=\"/main.js\"", "src=\"/main.js?t=1\""),
        page.replace("rel=\"stylesheet\"", "rel=\"icon\""),
        format!("{saved}<script src=\"/main.js\"></script>"),
        saved.replace("<title>", "<base href=\"/x/\"><title>"),
    ] {
        assert!(!same_document(page, &after, &other), "{after}");
    }
}

/// A document with a word of the request, and a count of saves beside it in a script.
fn counted(saves: u8, title: &str) -> String {
    format!("<h1>{title}</h1><script>id=\"{{{{id}}}}\";saves=\"{saves}\"</script>")
}

/// Which of the pages that were loaded with the first text differ in more than the request when
/// the server has the second one by now.
fn varied(pages: &[(&str, String, String)]) -> Vec<String> {
    let server = Server::new(&[]);
    let mut changes = ServedChanges::default();
    let mut recorded = Recorded::new();
    for (path, loaded, now) in pages {
        let loaded = loaded.replace("{{id}}", "0");
        let text = PackedText::new(loaded.as_bytes()).expect("packed");
        let digest = digest(loaded.as_bytes());
        changes.texts.keep_loaded((digest.clone(), text));
        let document = ServedInput {
            destination: "document".to_owned(),
            ..server.script(path)
        };
        recorded.insert(document, BTreeSet::from([Some(digest)]));
        server.save(&[(path, now)]);
    }
    let answers = changes.look(&server.origin, &recorded, &[], |_| ());
    let varied = answers.expect("the server answers").varied;
    assert!(varied.values().all(|it| *it == Variation::Source));
    let paths = varied.into_keys();
    paths
        .map(|(input, _)| input.url[server.origin.as_str().len() - 1..].to_owned())
        .collect()
}

#[test]
fn a_count_that_grew_in_all_documents_is_no_change() {
    let (before, now) = (|| counted(1, "Notes"), || counted(2, "Notes"));
    assert!(varied(&[("/a", before(), now()), ("/b", before(), now())]).is_empty());
    // One page alone does not tell whose number it is.
    assert_eq!(varied(&[("/a", before(), now())]), ["/a"]);
    // Nor do two that differ in it.
    let other = counted(3, "Notes");
    let pages = [("/a", before(), now()), ("/b", before(), other)];
    assert_eq!(varied(&pages), ["/a", "/b"]);
}

#[test]
fn a_word_that_changed_beside_the_count_draws_its_page_only() {
    let before = || counted(1, "Notes");
    let pages = [
        ("/a", before(), counted(2, "Notes")),
        ("/b", before(), counted(2, "Papers")),
    ];
    assert_eq!(varied(&pages), ["/b"]);
}

#[test]
fn a_number_that_a_page_shows_or_that_gets_smaller_is_no_count() {
    let shown = [counted(1, "3 notes"), counted(1, "4 notes")];
    let smaller = [counted(2, "Notes"), counted(1, "Notes")];
    for [before, now] in [shown, smaller] {
        let pages = ["/a", "/b"].map(|path| (path, before.clone(), now.clone()));
        assert_eq!(varied(&pages), ["/a", "/b"]);
    }
}

#[test]
fn a_count_that_grows_while_dui_asks_is_no_change() {
    let now = counted(1, "Notes").replace("saves=\"1\"", "saves=\"{{saves}}\"");
    let pages = ["/a", "/b", "/c"].map(|path| (path, counted(1, "Notes"), now.clone()));
    assert!(varied(&pages).is_empty());
}

#[test]
fn a_failed_delayed_comparison_leaves_only_its_own_document_unknown() {
    let paths = ["/refused", "/changed", "/unstable", "/back"];
    let server = Server::new(&paths.map(|path| (path, "<p>New {{id}}</p>")));
    let mut changes = ServedChanges::default();
    let old = "<p>Old 9</p>";
    let before = digest(old.as_bytes());
    let packed = PackedText::new(old.as_bytes()).expect("packed");
    changes.texts.keep_loaded((before.clone(), packed));
    let keys = paths.map(|path| {
        let input = ServedInput {
            destination: "document".to_owned(),
            ..server.script(path)
        };
        (input, before.clone())
    });
    let recorded = keys
        .iter()
        .map(|(input, hash)| (input.clone(), BTreeSet::from([Some(hash.clone())])))
        .collect();
    let answers = changes
        .look(&server.origin, &recorded, &[], |_| ())
        .expect("two answers");
    for key in &keys {
        assert_eq!(answers.varied.get(key), Some(&Variation::Source));
    }
    server.files.lock().expect("files").remove("/refused");
    server.save(&[("/unstable", "<div><i>New</i></div>"), ("/back", old)]);
    let later = changes
        .still_changed(&server.origin, BTreeSet::from(keys.clone()), &answers.first)
        .expect("delayed comparison");
    assert_eq!(
        keys.map(|key| later[&key]),
        [
            Variation::Unknown,
            Variation::Source,
            Variation::Unknown,
            Variation::Request
        ]
    );
}
