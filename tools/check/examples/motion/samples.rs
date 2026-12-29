//! Opt-in sampling uses the SDK projects verbatim. Only named platforms are refreshed.
use super::*;
use serde_json::{Value, value::to_raw_value};

fn command(name: &str, message: &str) -> Result<PathBuf> {
    env::var_os(name)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| message.to_owned().into())
}
fn copy_dir(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let to = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
fn version<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.split_once(prefix)
        .and_then(|(_, v)| v.split_once('"'))
        .map_or("undefined", |(s, _)| s)
}
fn compose(root: &Path, out: &Path) -> Result<String> {
    let gradle = command(
        "DUI_GRADLE",
        "DUI_GRADLE must name the gradle command of an installed Gradle",
    )?;
    let java = command("JAVA_HOME", "JAVA_HOME must name a JDK 21")?;
    let host = root.join("scripts/platforms/compose-host");
    let project = root.join("target/compose-host/project");
    if project.join("src").exists() {
        fs::remove_dir_all(project.join("src"))?;
    }
    copy_dir(&host, &project)?;
    run(Command::new(gradle).current_dir(&project).args([
        "--no-daemon",
        "--quiet",
        "-Dorg.gradle.workers.max=4",
        "-Pkotlin.compiler.execution.strategy=in-process",
        "classpath",
    ]))?;
    let classpath = fs::read_to_string(project.join("build/classpath.txt"))?;
    run(Command::new(java.join("bin/java"))
        .arg("-cp")
        .arg(classpath)
        .arg("MotionKt")
        .arg(out)
        .stdout(Stdio::null()))?;
    let build = fs::read_to_string(host.join("build.gradle.kts"))?;
    let release = fs::read_to_string(java.join("release"))?;
    let kotlin = version(&build, "kotlin(\"jvm\") version \"");
    let compose = version(&build, "id(\"org.jetbrains.compose\") version \"");
    let jdk = version(&release, "JAVA_RUNTIME_VERSION=\"");
    Ok(format!(
        "Measured by scripts/platforms/compose-host with ImageComposeScene, Compose Multiplatform {compose}, Kotlin {kotlin}, JDK {jdk}"
    ))
}
fn flutter(root: &Path, out: &Path) -> Result<String> {
    let flutter = command(
        "DUI_FLUTTER",
        "DUI_FLUTTER must name the flutter command of an installed SDK",
    )?;
    let package = root.join("target/flutter-host/package");
    copy_dir(&root.join("scripts/platforms/flutter-host"), &package)?;
    let mut get = Command::new(&flutter);
    get.current_dir(&package)
        .args(["pub", "get"])
        .stdout(Stdio::null());
    if env::var_os("DUI_FLUTTER_OFFLINE").is_some_and(|v| !v.is_empty()) {
        get.arg("--offline");
    }
    run(&mut get)?;
    run(Command::new(&flutter)
        .current_dir(package)
        .args([
            "test",
            "--no-pub",
            "test/motion_test.dart",
            "test/sparkle_test.dart",
        ])
        .env("DUI_MOTION_OUT", out)
        .env(
            "DUI_SPARKLE_OUT",
            root.join("fixtures/native-motion/flutter-sparkle.json"),
        )
        .stdout(Stdio::null()))?;
    let version = Command::new(flutter)
        .args(["--version", "--machine"])
        .stderr(Stdio::inherit())
        .output()?;
    if !version.status.success() {
        return Err(format!("flutter --version exited with {}", version.status).into());
    }
    let info: Value = serde_json::from_slice(&version.stdout)?;
    let sdk = |k: &str| info[k].as_str().unwrap_or("undefined");
    Ok(format!(
        "Measured by scripts/platforms/flutter-host with flutter test, Flutter {}, Dart {}",
        sdk("frameworkVersion"),
        sdk("dartSdkVersion")
    ))
}

// Math.round breaks ties towards positive infinity. Avoid adding 0.5 to
// the entire input, which would move values just below a tie onto it.
fn rounded(n: f64) -> String {
    let scaled = n * 1e4;
    let floor = scaled.floor();
    let value = if scaled - floor < 0.5 {
        floor
    } else {
        floor + 1.
    };
    number(value / 1e4)
}
fn number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    // serde_json resolves shortest decimal ties like JSON.stringify. Keep
    // fixed notation through the same exponent interval as the recorder.
    let decimal = Value::from(value).to_string();
    if decimal.contains('e') && (1e-6..1e21).contains(&value.abs()) {
        return value.to_string();
    }
    decimal.strip_suffix(".0").unwrap_or(&decimal).to_owned()
}
fn block(open: char, close: char, items: Vec<String>, indent: &str) -> String {
    let inner = format!("{indent}  ");
    let lines = items
        .into_iter()
        .map(|v| format!("{inner}{v}"))
        .collect::<Vec<_>>();
    format!("{open}\n{}\n{indent}{close}", lines.join(",\n"))
}
fn object(fields: Fields, indent: &str) -> Result<String> {
    let mut items = Vec::new();
    for (name, value) in fields.0 {
        let key = serde_json::to_string(&name)?;
        let value = format_value(&value, &format!("{indent}  "))?;
        items.push(format!("{key}: {value}"));
    }
    Ok(block('{', '}', items, indent))
}
fn format_value(raw: &RawValue, indent: &str) -> Result<String> {
    let text = raw.get();
    if text.starts_with('{') {
        return object(serde_json::from_str(text)?, indent);
    }
    if !text.starts_with('[') {
        if let Ok(n) = text.parse::<f64>() {
            return Ok(if n.is_finite() {
                number(n)
            } else {
                "null".into()
            });
        }
        return Ok(serde_json::to_string(&serde_json::from_str::<Value>(
            text,
        )?)?);
    }
    let array: Vec<&RawValue> = serde_json::from_str(text)?;
    if let Some(row) = array
        .iter()
        .map(|v| v.get().parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<Vec<_>>>()
    {
        return Ok(format!(
            "[{}]",
            row.into_iter().map(rounded).collect::<Vec<_>>().join(", ")
        ));
    }
    let inner = format!("{indent}  ");
    let items = array
        .into_iter()
        .map(|v| format_value(v, &inner))
        .collect::<Result<Vec<_>>>()?;
    Ok(block('[', ']', items, indent))
}

fn update(samples: &mut Fields, name: String, source: String, data: &[u8]) -> Result<()> {
    let mut group = Fields(vec![("source".into(), to_raw_value(&source)?)]);
    let measured: Fields = serde_json::from_slice(data)?;
    for (key, value) in measured.0 {
        group.set(key, value);
    }
    samples.set(name, to_raw_value(&group)?);
    Ok(())
}
pub(super) fn record(root: &Path, names: impl Iterator<Item = String>) -> Result<()> {
    let file = root.join("fixtures/native-motion/samples.json");
    let mut samples = fs::read(&file)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    for name in names {
        let out = root.join(format!("target/{name}-host/motion.json"));
        let source = match name.as_str() {
            "compose" => compose(root, &out)?,
            "flutter" => flutter(root, &out)?,
            _ => return Err(format!("unknown motion host: {name}").into()),
        };
        update(&mut samples, name, source, &fs::read(out)?)?;
    }
    fs::write(file, format!("{}\n", object(samples, "")?))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_recording_is_byte_identical() {
        let original = include_str!("../../../../fixtures/native-motion/samples.json");
        let fields: Fields = serde_json::from_str(original).expect("recording");
        assert_eq!(
            format!("{}\n", object(fields, "").expect("format")),
            original
        );
    }

    #[test]
    fn partial_update_keeps_host_position_and_preserves_named_groups() {
        let mut fields: Fields =
            serde_json::from_str(r#"{"flutter":{"keep":true},"compose":{"old":1}}"#)
                .expect("prior");
        update(
            &mut fields,
            "compose".into(),
            "SDK".into(),
            br#"{"z":[-0.00005,0.00005,-1.12505,1.12505],"a":[]}"#,
        )
        .expect("measurements");
        assert_eq!(
            object(fields, "").expect("format"),
            r#"{
  "flutter": {
    "keep": true
  },
  "compose": {
    "source": "SDK",
    "z": [0, 0.0001, -1.1251, 1.1251],
    "a": []
  }
}"#
        );
    }
    #[test]
    fn malformed_output_and_unknown_platform_do_not_replace_recordings() {
        let dir = tempfile::tempdir().expect("target");
        let folder = dir.path().join("fixtures/native-motion");
        fs::create_dir_all(&folder).expect("create");
        let file = folder.join("samples.json");
        fs::write(&file, "{}").expect("original");
        assert!(record(dir.path(), ["missing".into()].into_iter()).is_err());
        assert_eq!(fs::read_to_string(file).expect("kept"), "{}");
        let mut fields = Fields::default();
        assert!(update(&mut fields, "flutter".into(), "SDK".into(), b"[").is_err());
        assert!(fields.0.is_empty());
    }
}
