//! Standalone test executable installed under both tool names.
#[path = "sample.rs"]
mod sample;
use sample::{GLUE, MODULE};
use std::{env, fs, path::Path, process};

fn main() -> std::io::Result<()> {
    let args: Vec<_> = env::args().collect();
    let name = Path::new(&args[0])
        .file_stem()
        .expect("tool name")
        .to_string_lossy();
    let mode = env::var("FAKE_MODE").expect("test mode");
    if args[1..] == ["--version"] {
        let version = match name.as_ref() {
            "trunk" => "0.22.2",
            "wasm-bindgen" => "0.2.130",
            _ => panic!("unexpected tool"),
        };
        fs::write(format!("{name}.probe"), "ok")?;
        println!("{name} {}", if mode == name { "0.0.0" } else { version });
        return Ok(());
    }
    assert_eq!(name, "trunk");
    fs::write("argv", args[1..].join("\n"))?;
    fs::write("offline", env::var("CARGO_NET_OFFLINE").unwrap_or_default())?;
    let dist = Path::new(args.last().expect("dist"));
    assert!(dist.starts_with(env::current_dir()?.join("target")));
    fs::create_dir(dist)?;
    let prefix = if mode == "pages-absolute" { "/" } else { "./" };
    fs::write(
        dist.join("index.html"),
        format!(
            r#"{}<script type="module">
import init, * as bindings from '{prefix}dui-render-gpui-web-a1.js';
const wasm = await init({{ module_or_path: '{prefix}dui-render-gpui-web-b2_bg.wasm' }});
</script>"#,
            sample::LINKS
        ),
    )?;
    if mode == "viewer-failed-build" || !(mode.starts_with("pages") || mode.starts_with("viewer")) {
        process::exit(23);
    }
    fs::create_dir_all(dist.join("snippets/fixture"))?;
    if mode != "viewer-missing-bridge" {
        fs::write(dist.join("snippets/fixture/bridge.js"), sample::BRIDGE)?;
    }
    if mode != "pages-js" {
        fs::write(
            dist.join("dui-render-gpui-web-a1.js"),
            if mode == "viewer-comment" {
                "// __wbg_init as default"
            } else {
                GLUE
            },
        )?;
    }
    if mode != "pages-wasm" {
        let mut bytes = MODULE.to_vec();
        match mode.as_str() {
            "viewer-header" => bytes = b"\0asm\x01\0\0\0\xff".to_vec(),
            "viewer-corrupt" => bytes[8] = 0xff,
            _ => {}
        }
        fs::write(dist.join("dui-render-gpui-web-b2_bg.wasm"), bytes)?;
    }
    Ok(())
}
