//! Offline stand-ins for the external commands used by scripts/install.
use std::{env, fs, io::Write, path::Path};
fn main() -> std::io::Result<()> {
    let args: Vec<_> = env::args().collect();
    let root = Path::new(&env::var_os("HOME").expect("fixture home")).to_owned();
    let key = |s| env::var(s).unwrap_or_default();
    if args.get(1).is_some_and(|s| s == "--version") && !args[0].ends_with("/dui") {
        return Ok(());
    }
    match Path::new(&args[0])
        .file_name()
        .and_then(|s| s.to_str())
        .expect("fixture command")
    {
        "node" if args.get(1).is_some_and(|s| s == "-p") => println!("26"),
        "node" => {
            use std::os::unix::process::CommandExt;
            return Err(std::process::Command::new(key("TEST_NODE"))
                .args(&args[1..])
                .exec());
        }
        "curl" => panic!("installer attempted to download a dependency"),
        "git" => {
            let dest = Path::new(args.last().expect("clone destination"));
            fs::create_dir_all(dest.join("crates/dui"))?;
            fs::create_dir_all(dest.join("adapters/render-gpui"))?;
            fs::write(dest.join("adapters/render-gpui/Trunk.toml"), "")?;
            fs::write(
                dest.join("crates/dui/build.rs"),
                env::var("TEST_BUILD_RS").unwrap_or_else(|_| "DUI_SKIP_CANVAS".into()),
            )?;
            if !key("TEST_LEGACY_CANVAS").is_empty() {
                fs::create_dir_all(dest.join("apps/canvas"))?;
                fs::write(dest.join("apps/canvas/package.json"), "{}")?;
            } else {
                fs::create_dir_all(dest.join("tools/check/src/gpui_web_build"))?;
                fs::write(dest.join("tools/check/src/gpui_web_build/prepare.rs"), "")?;
                fs::write(dest.join("tools/check/src/gpui_web_build.rs"), "")?;
            }
        }
        "npm" => writeln!(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(root.join("npm-calls"))?,
            "{}",
            args[1..].join(" ")
        )?,
        "rustc" if args[1] == "-vV" => println!("host: test"),
        "rustc" => std::process::exit(1),
        "cargo" if args[1] == "run" => {
            assert_eq!(args[5..7], ["--", "gpui-web-build"]);
            match args[7].as_str() {
                "--prepare-viewer" => {
                    if !key("TEST_PREPARE_FAILURE").is_empty() {
                        std::process::exit(1);
                    }
                    fs::write(root.join("prepared"), &args[8])?;
                }
                "--viewer" => {
                    let tools = fs::read_to_string(root.join("prepared"))?;
                    assert!(key("PATH").starts_with(&format!("{tools}/bin:")));
                }
                other => panic!("unexpected command {other}"),
            }
        }
        "cargo" => {
            let dest = Path::new(
                &args[args
                    .iter()
                    .position(|a| a == "--target-dir")
                    .expect("target dir")
                    + 1],
            )
            .join("test/release");
            fs::create_dir_all(&dest)?;
            fs::write(root.join("args"), args[1..].join(" "))?;
            fs::write(root.join("embed-gpui"), key("DUI_EMBED_GPUI_WASM"))?;
            fs::copy(root.join("candidate"), dest.join("dui"))?;
        }
        _ => panic!("unexpected fixture command"),
    }
    Ok(())
}
