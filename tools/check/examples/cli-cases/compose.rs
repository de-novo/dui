//! Tap one of two switches in the installed fixture on a selected disposable emulator.
use super::{
    Case, Command, Result, Value, array, env, fs, json, output_within, path, read, string,
};
use std::{collections::BTreeMap, ffi::OsString, time::Duration};

const ADB_LIMIT: Duration = Duration::from_secs(30);

pub(super) struct Emulator {
    adb: OsString,
    pub(super) serial: String,
}
impl Emulator {
    /// The emulator that `ANDROID_SERIAL` names. A real device is refused.
    pub(super) fn selected(app: &str) -> Result<Self> {
        let emulator = Self {
            adb: env::var_os("DUI_ADB").unwrap_or_else(|| "adb".into()),
            serial: env::var("ANDROID_SERIAL").map_err(|_| {
                format!("Set ANDROID_SERIAL to a disposable emulator with {app} installed.")
            })?,
        };
        ensure!(
            emulator.call(&["shell", "getprop", "ro.kernel.qemu"])? == "1",
            "Select an emulator."
        );
        Ok(emulator)
    }
    /// Give the display a size until the result is dropped.
    pub(super) fn resize(&self, width: u64, height: u64) -> Result<Size<'_>> {
        let restore = self.keep_size()?;
        self.call(&["shell", "wm", "size", &format!("{width}x{height}")])?;
        Ok(restore)
    }
    fn keep_size(&self) -> Result<Size<'_>> {
        let size = self.call(&["shell", "wm", "size"])?;
        Ok(Size {
            emulator: self,
            previous: override_size(&size).unwrap_or("reset").to_owned(),
        })
    }
    pub(super) fn call(&self, args: &[&str]) -> Result<String> {
        let mut command = Command::new(&self.adb);
        command.args(["-s", &self.serial]).args(args);
        Ok(output_within(&mut command, Some(ADB_LIMIT))?
            .trim()
            .to_owned())
    }
}

/// Restores the emulator's display size however the check ends.
pub(super) struct Size<'a> {
    emulator: &'a Emulator,
    previous: String,
}
impl Drop for Size<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.emulator.call(&["shell", "wm", "size", &self.previous]) {
            eprintln!("cannot restore the display size: {error}");
        }
    }
}

type Controls = BTreeMap<String, Value>;

pub(super) fn check(c: &Case) -> Result<Value> {
    let fixture = env::current_dir()?.join("fixtures/android-compose");
    let spec = read(fixture.join("dui.json"))?;
    let package = string(&spec["package"]);
    let emulator = Emulator::selected("the Compose fixture")?;
    ensure!(
        emulator
            .call(&["shell", "pm", "path", package])?
            .contains("package:"),
        "Install the fixture APK first."
    );
    // The captures stay on disk as evidence of the emulator run.
    let captures = tempfile::Builder::new()
        .prefix("dui-compose-")
        .tempdir()?
        .keep();
    println!("Compose captures: {}", captures.display());
    let manifest = captures.join("dui.json");
    let _restore = emulator.keep_size()?;
    let height = spec["height"].as_u64().ok_or("missing fixture height")?;
    let capture = |width: u64, phase: &str| -> Result<Controls> {
        let directory = captures.join(format!("{width}-{phase}"));
        c.expect(
            &[],
            &[
                "run",
                "--force",
                path(&fixture),
                path(&manifest),
                path(&directory),
            ],
            0,
        )?;
        let report = read(directory.join("report.json"))?;
        let [cell] = array(&report["cells"]) else {
            return Err(format!("expected one cell: {report}").into());
        };
        let seen = &cell["observation"];
        assert_eq!(seen["android"]["serial"], emulator.serial);
        assert_eq!(cell["width"], width);
        let image = fs::read(directory.join(string(&cell["image"])))?;
        let (w, h) = super::png_size(&image)?;
        assert_eq!((u64::from(w), u64::from(h)), (width, height));
        switches(&seen["renderTree"], package, width, height)
    };
    let mut results = Vec::new();
    for width in array(&spec["widths"]) {
        let width = width.as_u64().ok_or("invalid fixture width")?;
        emulator.call(&["shell", "wm", "size", &format!("{width}x{height}")])?;
        emulator.call(&["shell", "am", "force-stop", package])?;
        emulator.call(&[
            "shell",
            "am",
            "start",
            "-W",
            "-n",
            string(&spec["activity"]),
        ])?;
        // Without an activity, dui observes the running one, so its state survives each capture.
        let mut observed = spec.clone();
        let fields = observed.as_object_mut().ok_or("invalid fixture manifest")?;
        fields.remove("activity");
        fields.insert("serial".into(), json!(emulator.serial));
        fields.insert("widths".into(), json!([width]));
        fs::write(&manifest, observed.to_string())?;

        let before = capture(width, "before")?;
        let mut names = before.keys();
        let (Some(target), Some(sibling)) = (names.next(), names.next()) else {
            return Err("expected two switches".into());
        };
        let tap = |control: &Value| -> Result {
            let [x, y] = center(&control["rect"])?.map(|at| at.to_string());
            emulator.call(&["shell", "input", "tap", &x, &y])?;
            Ok(())
        };
        let checked = |controls: &Controls, name: &str| -> Result<bool> {
            let control = controls
                .get(name)
                .ok_or_else(|| format!("missing {name}"))?;
            Ok(control["attributes"]["checked"] == "true")
        };
        let initial = [checked(&before, target)?, checked(&before, sibling)?];
        tap(&before[target])?;
        let changed = capture(width, "after")?;
        assert_eq!(checked(&changed, target)?, !initial[0]);
        assert_eq!(checked(&changed, sibling)?, initial[1]);
        tap(&changed[target])?;
        let reset = capture(width, "reset")?;
        assert_eq!(
            [checked(&reset, target)?, checked(&reset, sibling)?],
            initial
        );
        let result = json!({
            "width": width,
            "target": target,
            "sibling": sibling,
            "bounds": before[target]["rect"],
            "checked": [initial[0], !initial[0], initial[0]],
            "siblingChecked": initial[1],
        });
        println!("{result}");
        results.push(result);
    }
    Ok(json!({"status":"ok","widths":results.len()}))
}

fn override_size(text: &str) -> Option<&str> {
    let size = text.split("Override size: ").nth(1)?;
    let end = size
        .find(|c: char| !c.is_ascii_digit() && c != 'x')
        .unwrap_or(size.len());
    let (width, height) = size[..end].split_once('x')?;
    (!width.is_empty() && !height.is_empty() && !height.contains('x')).then_some(&size[..end])
}

fn center(rect: &Value) -> Result<[i64; 2]> {
    let field = |key: &str| rect[key].as_f64().ok_or_else(|| format!("invalid {rect}"));
    Ok([
        (field("x")? + field("width")? / 2.0).floor() as i64,
        (field("y")? + field("height")? / 2.0).floor() as i64,
    ])
}

/// Compose may expose a switch's name as a separate virtual accessibility child.
fn names(nodes: &Value, control: &Value) -> Vec<String> {
    let own = control["attributes"]["contentDesc"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or_else(|| control["text"].as_str())
        .unwrap_or_default()
        .trim();
    if !own.is_empty() {
        return vec![own.to_owned()];
    }
    array(nodes)
        .iter()
        .filter(|child| {
            child["parentId"] == control["id"] && child["attributes"]["clickable"] != "true"
        })
        .flat_map(|child| names(nodes, child))
        .collect()
}

fn switches(nodes: &Value, package: &str, width: u64, height: u64) -> Result<Controls> {
    let mut found = Controls::new();
    for control in array(nodes) {
        let attributes = &control["attributes"];
        if attributes["package"] != package
            || attributes["checkable"] != "true"
            || attributes["clickable"] != "true"
        {
            continue;
        }
        let mut names = names(nodes, control);
        names.sort();
        names.dedup();
        let [name] = names.as_slice() else {
            return Err(format!("expected one name in the switch subtree: {nodes}").into());
        };
        let rect = ["x", "y", "width", "height"].map(|key| control["rect"][key].as_f64());
        let [Some(x), Some(y), Some(w), Some(h)] = rect else {
            return Err(format!("invalid switch bounds: {control}").into());
        };
        ensure!(
            w > 0.0
                && h > 0.0
                && x >= 0.0
                && y >= 0.0
                && x + w <= width as f64
                && y + h <= height as f64,
            "switch outside the display: {control}"
        );
        ensure!(
            attributes["checked"] == "true" || attributes["checked"] == "false",
            "switch without a state: {control}"
        );
        ensure!(
            found.insert(name.clone(), control.clone()).is_none(),
            "expected distinct switch names: {nodes}"
        );
    }
    ensure!(found.len() == 2, "expected two switches: {nodes}");
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{super::find, *};

    fn tree() -> Value {
        let switch = |id: &str, y: u32| {
            json!({"id":id,"text":"","rect":{"x":0,"y":y,"width":100,"height":40},
                "attributes":{"package":"app","checkable":"true","clickable":"true","checked":"false"}})
        };
        let label = |parent: &str, text: &str| {
            json!({"id":format!("{parent}-label"),"parentId":parent,"text":text,
                "attributes":{"clickable":"false"}})
        };
        json!([
            switch("a", 0),
            label("a", " Wi-Fi "),
            switch("b", 40),
            label("b", "Sound")
        ])
    }

    #[test]
    fn switches_take_the_names_of_their_children() {
        let nodes = tree();
        let found = switches(&nodes, "app", 100, 80).expect("switches");
        assert_eq!(found.keys().collect::<Vec<_>>(), ["Sound", "Wi-Fi"]);
        assert_eq!(found["Wi-Fi"], *find(&nodes, "id", "a"));
        assert_eq!(center(&found["Sound"]["rect"]).expect("center"), [50, 60]);
    }

    #[test]
    fn unusable_switches_are_errors() {
        for (pointer, value) in [
            ("/0/rect/width", json!(101)),
            ("/0/attributes/checked", json!("mixed")),
            ("/1/text", json!("Sound")),
            ("/1/text", json!("")),
            ("/0/attributes/package", json!("other")),
        ] {
            let mut nodes = tree();
            *nodes.pointer_mut(pointer).expect("field") = value;
            assert!(switches(&nodes, "app", 100, 80).is_err(), "{pointer}");
        }
    }

    #[test]
    fn only_a_complete_override_is_restored() {
        let physical = "Physical size: 1080x1920";
        assert_eq!(override_size(physical), None);
        assert_eq!(
            override_size(&format!("{physical}\nOverride size: 720x1280\n")),
            Some("720x1280")
        );
        assert_eq!(override_size("Override size: reset"), None);
    }
}
