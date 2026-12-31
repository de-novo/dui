//! The order of attributes in what the worker writes. A parsed value would sort them.
use std::{fs, process::Command};

const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const PAGE: &str = r#"<!doctype html><body><p b="1" a="" 2="two" 1="one" c="&#233;&#128512;"></p>
<svg viewBox="0 0 1 1" xlink:href="x" xml:lang="en"></svg><script>
const p = document.querySelector("p"), svg = document.querySelector("svg");
p.setAttributeNS("http://one.example/", "x:b", "3");
p.setAttribute("d", "4");
p.setAttributeNS("http://two.example/", "x:b", "5");
p.setAttributeNS("http://two.example/", "y:b", "6");
p.setAttributeNS(null, "Upper", "7");
p.removeAttribute("a");
p.setAttribute("a", "8");
p.setAttribute("b", "9");
p.style.color = "red";
p.classList.add("late");
svg.setAttributeNS("http://www.w3.org/1999/xlink", "xlink:href", "y");
</script>"#;

#[test]
fn the_tree_has_attributes_in_their_order_and_the_last_of_two_with_one_name() {
    let folder = tempfile::tempdir().expect("scratch");
    let root = folder.path().canonicalize().expect("root");
    fs::create_dir(root.join("runtime")).expect("runtime");
    for (name, content) in [
        ("runtime/worker.js", WORKER),
        ("runtime/xhr-sync-worker.js", ""),
        ("index.html", PAGE),
        ("state.json", "{}"),
    ] {
        fs::write(root.join(name), content).expect("file");
    }
    let run = Command::new("node")
        .arg("--experimental-vm-modules")
        .arg(root.join("runtime/worker.js"))
        .arg("--html")
        .arg(root.join("index.html"))
        .arg("--root")
        .arg(&root)
        .arg("--document-scripts")
        .arg("--state-json")
        .arg(root.join("state.json"))
        .arg("--out")
        .arg(root.join("out.json"))
        .output()
        .expect("worker");
    let written = fs::read_to_string(root.join("out.json"))
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&run.stderr)));
    // The parser of a test may sort names, so this looks at the text. JavaScript puts names that
    // are numbers first. Two attributes have the name `x:b`: it stands where the first one is and
    // has the value of the second. `y:b` is the second one again, which keeps its name (DOM §4.9).
    let text: String = written.lines().map(str::trim_start).collect();
    let text = text.replace("\": ", "\":");
    for expected in [
        "{\"1\":\"one\",\"2\":\"two\",\"b\":\"9\",\"c\":\"\u{e9}\u{1f600}\",\"x:b\":\"6\",\"d\":\"4\",\
         \"Upper\":\"7\",\"a\":\"8\",\"style\":\"color: red;\",\"class\":\"late\"}",
        "{\"viewBox\":\"0 0 1 1\",\"xlink:href\":\"y\",\"xml:lang\":\"en\"}",
    ] {
        let expected = format!("\"attributes\":{expected}");
        assert!(text.contains(&expected), "no {expected} in {text}");
    }
}
