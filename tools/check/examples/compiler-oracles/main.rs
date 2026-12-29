//! Verify the shipped toolchain probe and compiler discovery through dui scan.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod inputs;
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path, process::Command};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const ALIAS: &str = "ts7-compiler-alias";

fn run(cmd: &mut Command) -> Result<Value> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!("{cmd:?}: {out:?}").into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn scan(root: &Path, tmp: &Path, alias: bool) -> Result<Value> {
    let project = tmp.join(if alias {
        "ts-alias-project"
    } else {
        "ts-multi-surface"
    });
    let modules = project.join("node_modules");
    fs::create_dir_all(project.join("src"))?;
    let package = |name: &str, version: &str, types: &str| -> Result {
        let dir = modules.join(name);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("package.json"),
            json!({"name":name,"version":version,"types":"index.d.ts"}).to_string(),
        )?;
        fs::write(dir.join("index.d.ts"), types)?;
        Ok(())
    };
    package("react", "19.2.0", inputs::REACT)?;
    let compiler = root.join("node_modules/typescript");
    let link = modules.join(if alias { ALIAS } else { "typescript" });
    #[cfg(unix)]
    std::os::unix::fs::symlink(compiler, link)?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(compiler, link)?;
    let manifest = if alias {
        fs::create_dir(modules.join("typescript"))?;
        fs::write(
            modules.join("typescript/package.json"),
            r#"{"name":"typescript","version":"6.0.3"}"#,
        )?;
        fs::write(project.join("src/Panel.tsx"), inputs::PANEL)?;
        json!({"name":"alias-discovery-fixture","private":true,
            "devDependencies":{"typescript":"^6.0.0",(ALIAS):"npm:typescript@^7.0.0"}})
    } else {
        package("ink", "5.2.0", inputs::INK)?;
        package("react-native", "0.88.0", inputs::NATIVE)?;
        package("expo-router", "5.1.0", inputs::ROUTER)?;
        fs::write(project.join("src/Screens.tsx"), inputs::SCREENS)?;
        json!({"name":"multi-surface-fixture","private":true})
    };
    fs::write(project.join("package.json"), manifest.to_string())?;
    fs::write(
        project.join("tsconfig.json"),
        json!({
            "compilerOptions":{"target":"ES2022","module":"ESNext","moduleResolution":"bundler",
            "jsx":"react-jsx","strict":true,"noEmit":true},"include":["src"]
        })
        .to_string(),
    )?;
    let config = project.join("dui.json");
    fs::write(
        &config,
        r#"{"tsconfig":"tsconfig.json","path":"/","widths":[390],"readySelector":"body"}"#,
    )?;
    run(Command::new(root.join("target/debug/dui"))
        .env("HOME", tmp.join(".dui-home"))
        .arg("scan")
        .arg(project)
        .arg(config))
}

fn verify_surface(scan: &Value) -> Result<usize> {
    let versions = &scan["versions"];
    if versions["ink"] != "5.2.0" || versions["expo-router"] != "5.1.0" {
        return Err(format!("unexpected package versions: {versions}").into());
    }
    let facts = scan["facts"].as_array().ok_or("missing facts")?;
    for (label, field) in [("Modal", "visible"), ("Switch", "value")] {
        let control = facts.iter().find(|f| {
            f["kind"] == "control" && f["package"] == "react-native" && f["label"] == label
        });
        if !control
            .and_then(|c| c["fields"].as_array())
            .is_some_and(|fields| fields.iter().any(|f| f["name"] == field))
        {
            return Err(format!("missing {label} {field} prop").into());
        }
    }
    if !facts
        .iter()
        .any(|f| f["kind"] == "searchParam" && f["label"] == "plan")
    {
        return Err("missing expo-router useLocalSearchParams plan".into());
    }
    Ok(facts.len())
}

fn verify_alias(scan: &Value) -> Result<usize> {
    let p = &scan["compilerProvenance"];
    if p["resolution"] != "npm-alias"
        || p["dependencyName"] != ALIAS
        || !p["packageDirectory"]
            .as_str()
            .is_some_and(|dir| Path::new(dir).ends_with(Path::new("node_modules").join(ALIAS)))
        || !p["packageVersion"]
            .as_str()
            .is_some_and(|v| v.starts_with("7."))
    {
        return Err(format!("unexpected alias provenance: {p}").into());
    }
    Ok(scan["facts"]
        .as_array()
        .filter(|f| !f.is_empty())
        .ok_or("no aliased compiler facts")?
        .len())
}

fn main() -> Result {
    let root = std::env::current_dir()?;
    let binary = root.join("target/debug/dui");
    if !binary.exists() {
        return Err(format!("missing built dui binary at {}", binary.display()).into());
    }
    let report = run(Command::new(binary).arg("toolchains"))?;
    let tools = report["toolchains"]
        .as_array()
        .ok_or("missing toolchains")?;
    assert_eq!(tools.len(), 6);
    let rust = tools
        .iter()
        .find(|t| t["toolchain"] == "rustc")
        .ok_or("missing rustc")?;
    assert_eq!(rust["available"], true);
    assert_eq!(rust["status"], "supported");
    let tmp = tempfile::Builder::new()
        .prefix("dui-compiler-oracles-")
        .tempdir()?;
    let surface = scan(&root, tmp.path(), false)?;
    let facts = verify_surface(&surface)?;
    let alias = scan(&root, tmp.path(), true)?;
    let alias_facts = verify_alias(&alias)?;
    println!(
        "{}",
        json!({"status":"ok","toolchainsProbed":tools.len(),"inkVersion":surface["versions"]["ink"],
        "expoRouterVersion":surface["versions"]["expo-router"],"extractedFacts":facts,
        "aliasResolution":alias["compilerProvenance"]["resolution"],"aliasFacts":alias_facts})
    );
    Ok(())
}

#[test]
fn requires_the_declared_alias_and_compiler_facts() -> Result {
    let mut scan = json!({"facts":[{}],"compilerProvenance":{"resolution":"npm-alias","dependencyName":ALIAS,
        "packageDirectory":format!("/project/node_modules/{ALIAS}"),"packageVersion":"7.0.2"}});
    assert_eq!(verify_alias(&scan)?, 1);
    for key in [
        "resolution",
        "dependencyName",
        "packageDirectory",
        "packageVersion",
    ] {
        let mut bad = scan.clone();
        bad["compilerProvenance"][key] = json!("wrong");
        assert!(verify_alias(&bad).is_err());
    }
    scan["facts"] = json!([]);
    assert!(verify_alias(&scan).is_err());
    Ok(())
}

#[test]
fn fields_must_belong_to_the_named_control() -> Result {
    let mut scan = json!({"versions":{"ink":"5.2.0","expo-router":"5.1.0"},"facts":[
        {"kind":"control","label":"Modal","package":"react-native","fields":[{"name":"visible"}]},
        {"kind":"control","label":"Switch","package":"react-native","fields":[{"name":"value"}]},
        {"kind":"searchParam","label":"plan"}]});
    assert_eq!(verify_surface(&scan)?, 3);
    scan["facts"][0]["fields"][0]["name"] = json!("value");
    assert!(verify_surface(&scan).is_err());
    Ok(())
}
