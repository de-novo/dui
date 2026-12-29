//! The size that each control of AppKit takes by itself, against the size that AppKit answered
//! (`geometry.fittingSize`). The comparison of pictures cannot show a wrong one, because it gives
//! a control the frame of its host. It reads the models of a run with `--host appkit --scale 2`,
//! and Core Text measures the words, so it runs on macOS alone:
//!
//!   cargo build --example expand_controls -p dui-core
//!   cargo build --example layout_spike -p dui-layout
//!   gpui-pictures platform --host appkit --scale 2 --out OUT
//!   gpui-pictures sizes OUT/models
//!
//! A control that fills its place, whose toolkit answers no width or height, has none to compare.
use super::{
    Result,
    json::{Json, parse, read},
    order::by_units,
    pixels::round,
};
use crate::jobs;
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    thread,
};

const SCENE: &str = "-light.json";
const FILES_OF_ONE_RUN: usize = 400;
/// The layout rounds up to whole points here, and to half points on the screen of the host.
const NEAR: f64 = 1.0;

struct Control {
    id: String,
    asked: Json,
    component: String,
    bare: PathBuf,
    expanded: PathBuf,
}

/// Takes the frame that the host gave the control out of its model.
fn unframe(node: &mut Json) {
    if node["id"].is("control") {
        if let Some(Json::Arr(style)) = node.get_mut("style") {
            style.retain(|one| !one["property"].is("width") && !one["property"].is("height"));
        }
        return;
    }
    node.items_mut("children").iter_mut().for_each(unframe);
}

/// How far the size of one control is from what its toolkit answered, on the sides it answered.
fn differs(one: &Control, boxes: &Json) -> Result<Vec<String>> {
    let own = boxes.items().iter().find(|one| one["id"].is("control"));
    let own = own.ok_or_else(|| format!("{}: no box of the control", one.id))?;
    let sides = ["width", "height"].into_iter();
    let lines = sides.filter_map(|side| {
        let (asked, own) = (one.asked[side].num()?, own[side].number());
        let is_other = asked > 0.0 && (own - asked).abs() >= NEAR;
        let shown = Json::from(round(own * 100.0) / 100.0).shown();
        is_other.then(|| {
            format!(
                "{}: {side} {shown}, not {}",
                one.id,
                one.asked[side].shown()
            )
        })
    });
    Ok(lines.collect())
}

pub fn run(repo: &Path, models: &Path) -> Result<()> {
    let examples = repo.join("target/debug/examples");
    let measured = read(&repo.join("rules/controls/measured/appkit.v1.json"))?;
    let folder = tempfile::tempdir()?;
    let mut controls = Vec::new();
    for entry in fs::read_dir(models)? {
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| "expected a UTF-8 name")?;
        let Some(id) = name.strip_suffix(SCENE) else {
            continue;
        };
        let asked = &measured["cases"][id]["geometry"]["fittingSize"];
        if !asked.truthy() {
            continue;
        }
        let mut model = read(&models.join(&name))?;
        let components = model.items_mut("components").first_mut();
        let component = components.ok_or_else(|| format!("{name}: no component"))?;
        if let Some(root) = component.get_mut("root") {
            unframe(root);
        }
        let component = component["id"].shown();
        let [bare, expanded] =
            ["bare", "expanded"].map(|kind| folder.path().join(format!("{id}.{kind}.json")));
        fs::write(&bare, model.text())?;
        controls.push(Control {
            id: id.into(),
            asked: asked.clone(),
            component,
            bare,
            expanded,
        });
    }
    for share in controls.chunks(FILES_OF_ONE_RUN) {
        let mut command = Command::new(examples.join("expand_controls"));
        command.arg("--looks").arg(repo.join("rules/controls"));
        for one in share {
            command.arg(&one.bare).arg(&one.expanded);
        }
        jobs::run(repo, &mut command)?;
    }
    let queue = Mutex::new(controls.iter().collect::<VecDeque<_>>());
    let work = || -> Result<Vec<String>> {
        let mut lines = Vec::new();
        loop {
            let next = queue.lock().map_err(|_| "a layout broke off")?.pop_front();
            let Some(one) = next else { return Ok(lines) };
            let output = Command::new(examples.join("layout_spike"))
                .args(["--measurer", "coretext", "--model"])
                .arg(&one.expanded)
                .args([
                    "--component",
                    &one.component,
                    "--width",
                    "1200",
                    "--height",
                    "900",
                ])
                .output()?;
            if !output.status.success() {
                let error = String::from_utf8_lossy(&output.stderr);
                return Err(format!("{}: {error}", one.id).into());
            }
            lines.extend(differs(one, &parse(&String::from_utf8(output.stdout)?)?)?);
        }
    };
    let mut lines = Vec::new();
    thread::scope(|scope| {
        let runs: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        for run in runs {
            lines.extend(run.join().map_err(|_| "a layout broke off")??);
        }
        Result::Ok(())
    })?;
    lines.sort_by(|a, b| by_units(a, b));
    lines.push(format!(
        "{} sizes differ in {} controls",
        lines.len(),
        controls.len()
    ));
    println!("{}", lines.join("\n"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::json::obj;

    #[test]
    fn a_size_a_point_off_differs_and_an_unanswered_side_does_not() -> Result<()> {
        let control = |asked: Json| Control {
            id: "button".into(),
            asked,
            component: String::new(),
            bare: PathBuf::new(),
            expanded: PathBuf::new(),
        };
        let boxes = Json::Arr(vec![
            obj! { "id" => "control", "width" => 41.256, "height" => 20.5 },
        ]);
        let asked = control(obj! { "width" => 40, "height" => 20 });
        assert_eq!(differs(&asked, &boxes)?, ["button: width 41.26, not 40"]);
        assert!(differs(&control(obj! { "width" => 0 }), &boxes)?.is_empty());
        assert!(differs(&asked, &Json::Arr(Vec::new())).is_err());
        Ok(())
    }

    #[test]
    fn only_the_frame_of_the_control_is_taken_out() {
        let style = || {
            let of = |property: &str| obj! { "property" => property };
            Json::Arr(vec![of("width"), of("height"), of("color")])
        };
        let node = |id: &str| obj! { "id" => id, "style" => style() };
        let mut root = node("case").with("children", [node("control")]);
        unframe(&mut root);
        assert_eq!(root["style"], style());
        assert_eq!(root["children"][0]["style"].items().len(), 1);
    }
}
