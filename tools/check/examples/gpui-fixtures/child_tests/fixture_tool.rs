use std::{env, fs, path::Path, process::ExitCode, thread, time::Duration};

fn main() -> std::io::Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [model] = args.as_slice() {
        let message = fs::read_to_string(model)?;
        if message != "ok" {
            eprintln!("{message}");
            return Ok(ExitCode::FAILURE);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let [input, file, width, w, height, h, output, destination] = args.as_slice() else {
        panic!("unexpected arguments: {args:?}");
    };
    assert_eq!(
        [input, width, height, output].map(String::as_str),
        ["--input", "--width", "--height", "--bounds-out"]
    );
    assert_eq!((w.as_str(), h.as_str()), ("390", "844"));
    let path = Path::new(file);
    let mode = fs::read_to_string(path)?;
    let bounds = match path.file_name().and_then(|name| name.to_str()) {
        Some("layout-wrap-390.json") => r#"[{"id":"node:wrap-target","width":390,"height":44}]"#,
        Some("layout-max-width.json") => r#"[{"id":"node:max-target","width":240,"height":40}]"#,
        Some("fallback-inheritance.json") => {
            r#"[{"id":"node:inherited-link","width":80,"height":22},{"id":"node:ua-link","width":80,"height":22}]"#
        }
        _ => panic!("unexpected fixture: {file}"),
    };
    fs::write(path.with_extension("seen"), bounds)?;
    if mode != "missing" {
        fs::write(
            destination,
            bounds.replace("390", if mode == "wrong" { "300" } else { "390" }),
        )?;
    }
    match mode.as_str() {
        "exit" => return Ok(ExitCode::SUCCESS),
        "hang" => thread::sleep(Duration::from_secs(5)),
        _ => {}
    }
    println!(r#"{{"ready":true,"renderer":"gpui","width":390,"height":844}}"#);
    thread::sleep(Duration::from_secs(1));
    Ok(ExitCode::SUCCESS)
}
