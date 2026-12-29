//! Compile the preview components with Swift 6 and Kotlin 2 and operate the states that `dui map`
//! stores for them. Or capture the Kotlin one, built with Jetpack Compose, on an emulator.
use super::{
    Case, Command, Path, Result, Value, array, compose, env, fs, json, output, path, png_size,
    read, string,
};
use sha2::{Digest, Sha256};

const SOURCES: &str = "fixtures/source-preview";

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// A stored preview and the state that its switches have reached.
struct Preview<'a> {
    frames: &'a [Value],
    at: usize,
}
impl<'a> Preview<'a> {
    fn new(node: &'a Value, entry: &str, source: &Path) -> Result<Self> {
        let preview = &node["sourcePreview"];
        assert_eq!(preview["status"], "ready", "{preview}");
        let scene = &preview["scene"];
        assert_eq!(scene["version"], 1);
        assert_eq!(scene["entry"], entry);
        let source = digest(&fs::read(source)?);
        assert_eq!(scene["sourceSha256"], source);
        assert_eq!(preview["sourceSha256"], source);
        let frames = array(&scene["frames"]);
        Ok(Self { frames, at: 0 })
    }
    /// The label and the value of every switch. An unnamed switch takes the text before it.
    fn switches(&self) -> (Vec<&'a str>, Vec<bool>) {
        let mut text = "";
        let mut switches = Vec::new();
        for token in array(&self.frames[self.at]["tokens"]) {
            match string(&token[0]) {
                "text" => text = string(&token[1]),
                "switch" => {
                    let own = string(&token[2]);
                    let on = token[1].as_bool().expect("switch value");
                    switches.push((if own.is_empty() { text } else { own }, on));
                }
                _ => {}
            }
        }
        switches.into_iter().unzip()
    }
    fn shows(&self, text: &str) -> bool {
        array(&self.frames[self.at]["tokens"])
            .iter()
            .any(|token| *token == json!(["text", text]))
    }
    fn press(&mut self, switch: usize) -> Result {
        let next = self.frames[self.at]["next"][switch].as_u64();
        self.at = usize::try_from(next.ok_or("no such switch")?)?;
        ensure!(self.at < self.frames.len(), "no state {}", self.at);
        Ok(())
    }
}

/// Swap the two switches and let both change one Boolean.
fn shared(source: &str) -> Result<String> {
    let mut lines: Vec<_> = source.lines().map(str::to_owned).collect();
    let line = |text: &str| lines.iter().position(|line| line.contains(text));
    let (Some(first), Some(second)) = (line("\"Notifications\""), line("\"Reminders\"")) else {
        return Err("the fixture has no two switches".into());
    };
    ensure!(first < second, "the fixture has another order");
    lines.swap(first, second);
    lines[first] = lines[first]
        .replace("reminders", "notifications")
        .replace("Reminders", "<Changed & shared>");
    Ok(lines.join("\n"))
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let entry = |source: &str, entry: &str| json!({"source":source,"entry":entry});
    let components = [
        ("Settings.swift", "Settings"),
        ("Settings.kt", "example.Settings"),
    ];
    let map = |entries: &[Value]| -> Result<Value> {
        c.manifest(json!({"sourcePreviews":entries}))?;
        let mapped = c.run(&["map", path(&c.site)])?;
        Ok(read(Path::new(string(&mapped["output"])).join("graph.json"))?["nodes"].take())
    };
    let ready = components.map(|(file, name)| entry(file, name));
    let mut entries = ready.to_vec();
    let mut refused = Vec::new();
    let mut refuse = |file: String, name: &str, source: String, reason| -> Result {
        fs::write(c.site.join(&file), source)?;
        entries.push(entry(&file, name));
        refused.push((file, reason));
        Ok(())
    };
    let edit = |source: &str, from: &str, to: &str| {
        assert!(source.contains(from), "the fixture has no {from}");
        source.replace(from, to)
    };
    for (file, name) in components {
        let source = fs::read_to_string(Path::new(SOURCES).join(file))?;
        fs::write(c.site.join(file), &source)?;
        let unsupported = "unsupportedNativeCall";
        let call = format!("{unsupported}()");
        let call = edit(&source, "\"Notifications off\"", &call);
        refuse(format!("Unsupported{file}"), name, call, unsupported)?;
        if file.ends_with(".kt") {
            // Material 3 binds a trailing lambda to interactionSource, so real Compose rejects this.
            let trailing = edit(
                &source,
                "Switch(checked = notifications, onCheckedChange = { notifications = it })",
                "Switch(notifications) { notifications = it }",
            );
            refuse(format!("Trailing{file}"), name, trailing, "onCheckedChange")?;
        }
    }
    let nodes = map(&entries)?;
    assert_eq!(array(&nodes).len(), entries.len());
    for ((file, name), node) in components.iter().zip(array(&nodes)) {
        let mut preview = Preview::new(node, name, &c.site.join(file))?;
        assert_eq!(preview.frames.len(), 4, "{file}");
        let labels = ["Notifications", "Reminders"];
        assert_eq!(preview.switches(), (labels.to_vec(), vec![false, true]));
        assert!(preview.shows("Notifications off"));
        for (switch, values) in [(0, [true, true]), (1, [true, false]), (0, [false, false])] {
            preview.press(switch)?;
            assert_eq!(preview.switches(), (labels.to_vec(), values.to_vec()));
            assert_eq!(preview.shows("Notifications on"), values[0], "{file}");
        }
    }
    for ((file, reason), node) in refused.iter().zip(&array(&nodes)[components.len()..]) {
        let preview = &node["sourcePreview"];
        assert_eq!(preview["status"], "unsupported", "{file}: {preview}");
        let told = string(&preview["reason"]);
        assert!(told.contains(reason), "{file}: {told}");
        assert!(!told.contains("dui-source-preview-"), "{file}: {told}");
    }

    // Edit the same files. The next map holds the new content.
    for (file, _) in components {
        let file = c.site.join(file);
        fs::write(&file, shared(&fs::read_to_string(&file)?)?)?;
    }
    let nodes = map(&ready)?;
    assert_eq!(array(&nodes).len(), components.len());
    for ((file, name), node) in components.iter().zip(array(&nodes)) {
        let mut preview = Preview::new(node, name, &c.site.join(file))?;
        assert_eq!(preview.frames.len(), 2, "{file}");
        let labels = ["<Changed & shared>", "Notifications"];
        assert_eq!(preview.switches(), (labels.to_vec(), vec![false; 2]));
        for (switch, on) in [(0, true), (1, false), (0, true)] {
            preview.press(switch)?;
            assert_eq!(preview.switches(), (labels.to_vec(), vec![on; 2]));
            assert_eq!(preview.shows("Notifications on"), on, "{file}");
        }
    }
    Ok(json!({"ok":true,"components":components.len(),"unsupported":refused.len()}))
}

/// Write `android.png` and its origin, `android.json`, to a new directory.
pub(super) fn capture(c: &Case, to: &Path) -> Result<Value> {
    let root = env::current_dir()?;
    let source = format!("{SOURCES}/Settings.kt");
    let app = "fixtures/source-preview-native/android";
    let host = format!("{app}/src/main/java/sh/dui/sourcepreview/HostActivity.kt");
    let app = root.join(app);
    let mut spec = read(app.join("dui.json"))?;
    let package = string(&spec["package"]).to_owned();
    let emulator = compose::Emulator::selected("the host APK")?;
    fs::create_dir(to)?;
    let to = to.canonicalize()?;

    let width = spec["widths"][0].as_u64().ok_or("missing fixture width")?;
    let height = spec["height"].as_u64().ok_or("missing fixture height")?;
    let cell = {
        let _restore = emulator.resize(width, height)?;
        emulator.call(&["shell", "am", "force-stop", &package])?;
        let activity = string(&spec["activity"]);
        emulator.call(&["shell", "am", "start", "-W", "-n", activity])?;
        let fields = spec.as_object_mut().ok_or("invalid fixture manifest")?;
        fields.remove("activity");
        fields.insert("serial".into(), json!(emulator.serial));
        let manifest = c.manifest(spec)?;
        let run = c.dir.path().join("run");
        c.run(&["run", "--force", path(&app), path(&manifest), path(&run)])?;
        let mut report = read(run.join("report.json"))?;
        assert_eq!(array(&report["cells"]).len(), 1, "{report}");
        let cell = report["cells"][0].take();
        assert_eq!(cell["observation"]["android"]["serial"], emulator.serial);
        fs::copy(run.join(string(&cell["image"])), to.join("android.png"))?;
        cell
    };
    initial(&cell["observation"]["renderTree"], &package)?;

    let png = fs::read(to.join("android.png"))?;
    let (image_width, image_height) = png_size(&png)?;
    let density = density(&emulator.call(&["shell", "wm", "density"])?)?;
    let property = |name: &str| emulator.call(&["shell", "getprop", name]);
    let variable = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let commit = match variable("DUI_CAPTURE_COMMIT") {
        Some(commit) => commit,
        None => output(Command::new("git").args(["rev-parse", "HEAD"]))?
            .trim()
            .to_owned(),
    };
    let workflow = ["GITHUB_SERVER_URL", "GITHUB_REPOSITORY", "GITHUB_RUN_ID"].map(variable);
    let workflow = match workflow {
        [Some(server), Some(repository), Some(run)] => {
            Some(format!("{server}/{repository}/actions/runs/{run}"))
        }
        _ => None,
    };
    let record = json!({
        "runtime": "android",
        "source": "android/Settings.kt",
        "entry": "example.Settings",
        "fixture": source,
        "sourceSha256": digest(&fs::read(&source)?),
        "host": host,
        "hostSha256": digest(&fs::read(&host)?),
        "image": "android.png",
        "imageWidth": image_width,
        "imageHeight": image_height,
        "imageSha256": digest(&png),
        "width": (f64::from(image_width) * 160.0 / density).round() as u64,
        "scale": density / 160.0,
        "device": format!("{} emulator", property("ro.product.model")?),
        "os": format!(
            "Android {} (API {})",
            property("ro.build.version.release")?,
            property("ro.build.version.sdk")?
        ),
        "toolchain": "Kotlin 2.4.21, Compose BOM 2026.11.01, Material 3",
        "witness": "Notifications off",
        "commit": commit,
        "workflowRun": workflow,
    });
    let text = serde_json::to_string_pretty(&record)?;
    fs::write(to.join("android.json"), text + "\n")?;
    let summary = format!(
        "Native Compose capture on {} ({}): {image_width} × {image_height} px, {} dp wide, image SHA-256 `{}`.",
        string(&record["device"]),
        string(&record["os"]),
        record["width"],
        string(&record["imageSha256"]),
    );
    if let Some(file) = variable("GITHUB_STEP_SUMMARY") {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?;
        writeln!(file, "{summary}")?;
    }
    println!("{summary}");
    Ok(record)
}

/// The component must be on screen in its declared initial state.
fn initial(nodes: &Value, package: &str) -> Result {
    let ours = || {
        let nodes = array(nodes).iter();
        nodes.filter(|node| node["attributes"]["package"] == package)
    };
    let checked: Vec<_> = ours()
        .map(|node| &node["attributes"])
        .filter(|attributes| attributes["checkable"] == "true")
        .map(|attributes| attributes["checked"].as_str())
        .collect();
    ensure!(
        checked == [Some("false"), Some("true")],
        "expected Notifications off and Reminders on: {nodes}"
    );
    for text in ["Notifications", "Reminders", "Notifications off"] {
        let shown = ours().any(|node| node["text"].as_str().map(str::trim) == Some(text));
        ensure!(shown, "missing {text:?} in {nodes}");
    }
    Ok(())
}

/// The first density that `wm density` prints. An override follows the physical one.
fn density(text: &str) -> Result<f64> {
    let digits = text
        .split(" density: ")
        .nth(1)
        .and_then(|value| value.split_whitespace().next());
    match digits.and_then(|digits| digits.parse::<u32>().ok()) {
        Some(density) if density > 0 => Ok(f64::from(density)),
        _ => Err(format!("missing display density: {text}").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_initial_state_of_the_app_is_captured() {
        let node = |package: &str, text: &str, checked: Option<&str>| {
            json!({"text":text,"attributes":{"package":package,"checked":checked,
                "checkable":checked.map_or("false", |_| "true")}})
        };
        let screen = json!([
            node("app", " Notifications ", None),
            node("app", "", Some("false")),
            node("app", "Reminders", None),
            node("app", "", Some("true")),
            node("app", "Notifications off", None),
            node("system", "", Some("true")),
        ]);
        initial(&screen, "app").expect("initial state");
        for (pointer, value) in [
            ("/1/attributes/checked", json!("true")),
            ("/1/attributes/checkable", json!("false")),
            ("/4/text", json!("Notifications on")),
            ("/5/attributes/package", json!("app")),
        ] {
            let mut other = screen.clone();
            *other.pointer_mut(pointer).expect("field") = value;
            assert!(initial(&other, "app").is_err(), "{pointer}");
        }
    }

    #[test]
    fn density_is_a_positive_number() {
        assert_eq!(density("Physical density: 420").expect("density"), 420.0);
        for text in ["", "Physical density: 0", "Physical density: high"] {
            assert!(density(text).is_err(), "{text:?}");
        }
    }
}
