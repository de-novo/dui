use super::super::{MODELS, archive, private::Homes, projection};
use crate::{Result, repository};
use serde_json::{Value, json};
use std::fs;

const FORMS: [&str; 26] = [
    "/home/ada",
    "/home/ada/app/src/main.ts",
    "/home/runner/work/app",
    "/Users/ada/app",
    "/Users/josé/app",
    "/var/home/ada/app",
    "/System/Volumes/Data/Users/ada/app",
    "/mnt/c/Users/ada/app",
    "/c/Users/ada/app",
    "/root/app",
    "C:\\Users\\ada\\app",
    "c:/users/ada/app",
    "file:c:/users/ada/app",
    "see (D:\\Users\\ada)",
    "C:\\\\Users\\\\ada\\\\app",
    "C:\\Documents and Settings\\ada\\app",
    "\\\\host\\Users\\ada\\app",
    "\\\\wsl$\\Linux\\home\\ada\\app",
    "/@fs/home/ada/app/main.ts",
    "webpack:///home/ada/app/main.ts",
    "file://localhost/home/ada/app",
    "vscode://file/Users/ada/app",
    "/open?file=%2Fhome%2Fada%2Fapp",
    "C%3A%5CUsers%5Cada%5Capp",
    "at main (/home/ada/app/main.ts:1:2)",
    "/Users/you/app:/Users/ada/app",
];

#[test]
fn a_home_folder_of_any_computer_is_found_and_other_text_is_not() -> Result {
    let homes = Homes::new()?;
    for form in FORMS {
        assert!(homes.found(form), "{form}");
    }
    for text in [
        "src/home/index.ts",
        "./home/index.ts",
        "../home/index.ts",
        "@/home/index.ts",
        "~/home/index.ts",
        "**/home/index.ts",
        "node_modules/@base-ui/react/toolbar/root/Root.mjs",
        "https://example.com/home/news",
        "https://example.com/Users/ada",
        "/users/ada",
        "/users/_",
        "route:/users/_",
        "route:/users/ada",
        "/home",
        "/home/",
        "/home/[id]",
        "/home/<name>/app",
        "/home/$USER/app",
        "/Users/you",
        "Run /Users/you/.local/bin/dui.",
        "C:\\Users\\you\\dui.exe",
        "Users / Roles",
    ] {
        assert!(!homes.found(text), "{text}");
    }
    Ok(())
}

/// Puts a text where each kind of file holds page text or a source file.
fn document(file: &str, text: &str) -> Value {
    match file {
        "graph.json" => json!({"nodes":[{"id":"home","sourceFile":text}]}),
        "capture.json" => json!({"cells":[{"renderTree":[{"tag":"pre","text":text}]}]}),
        _ => json!({
            "screens":[{"id":"home"}],
            "environment":{"scrollbar":{"type":"overlay"}},
            "components":[{"root":{"kind":"element","tag":"p","location":{"file":text}}}]
        }),
    }
}

#[test]
fn the_verifier_refuses_a_home_folder_in_every_file_and_names_only_the_field() -> Result {
    let directory = tempfile::tempdir()?;
    for (file, field) in [
        ("graph.json", "$.nodes[].sourceFile"),
        ("capture.json", "$.cells[].renderTree[].text"),
        ("source-model.json", "$.components[].root.location.file"),
        (MODELS[0], "$.components[].root.location.file"),
        (MODELS[1], "$.components[].root.location.file"),
    ] {
        let path = directory.path().join(file);
        for form in FORMS {
            fs::write(&path, document(file, form).to_string())?;
            let error = archive::public(directory.path(), file, &[])
                .expect_err(form)
                .to_string();
            assert_eq!(
                error,
                format!("{file}: Private path or script in Pages model at {field}")
            );
        }
        let shown = document(file, "/Users/you/.local/bin/dui");
        fs::write(&path, shown.to_string())?;
        assert_eq!(archive::public(directory.path(), file, &[])?, shown);
    }
    Ok(())
}

#[test]
fn the_verifier_also_refuses_it_in_a_file_that_it_does_not_read() -> Result {
    let directory = tempfile::tempdir()?;
    fs::create_dir(directory.path().join("demo"))?;
    for file in ["state-390-a.json", "comparison.json", "diff.json"] {
        let path = directory.path().join("demo").join(file);
        fs::write(&path, document(file, "/home/ada/app/main.ts").to_string())?;
        let check = |read: &[&str]| archive::others(directory.path(), "demo", read, &[]);
        assert!(
            check(&[])
                .expect_err(file)
                .to_string()
                .starts_with(&format!("demo/{file}: Private path"))
        );
        check(&[file])?;
        fs::write(&path, document(file, "src/main.ts").to_string())?;
        check(&[])?;
    }
    Ok(())
}

#[test]
fn the_builder_writes_no_model_with_a_home_folder() -> Result {
    let directory = tempfile::tempdir()?;
    let input = directory.path().join("input.json");
    for (file, expanded) in [
        ("source-model.json", false),
        (MODELS[0], true),
        (MODELS[1], true),
    ] {
        let output = directory.path().join(file);
        fs::write(&input, document(file, "/Users/ada/app/main.ts").to_string())?;
        let error = projection::publish(&input, &output, "/nobody", [expanded, false], |_| Ok(()))
            .expect_err(file)
            .to_string();
        assert!(error.starts_with(file) && !error.contains("ada"), "{error}");
        assert!(!output.exists());
        fs::write(&input, document(file, "src/main.ts").to_string())?;
        projection::publish(&input, &output, "/nobody", [expanded, false], |_| Ok(()))?;
        assert!(output.exists());
    }
    Ok(())
}

#[test]
fn a_home_folder_in_a_field_name_is_refused_without_showing_it() -> Result {
    let error = projection::check(&json!({"files":{"/home/ada/app/main.ts":{}}}), &[])
        .expect_err("a private field name")
        .to_string();
    assert_eq!(
        error,
        "Private path in a field name in Pages model at $.files"
    );
    projection::check(&json!({"files":{"src/home/main.ts":{}}}), &[])
}

/// The page that shows the example path keeps it, so the exception must match its real text.
#[test]
fn the_example_path_of_the_site_passes() -> Result {
    let page = fs::read_to_string(repository().join("site/public/cli.html"))?;
    assert!(page.contains("\"/Users/you/"));
    let lines: Vec<_> = page
        .lines()
        .filter(|line| line.contains("/Users/"))
        .collect();
    projection::check(
        &json!({"cells":[{"renderTree":[{"tag":"pre","text":lines.join("\n")}]}]}),
        &[],
    )
}
