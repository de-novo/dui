use super::open;
use serde_json::{Value, json};
use std::fs;
fn find<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node["attributes"]["id"] == id {
        return Some(&node["provenance"]);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|n| find(n, id))
}
#[test]
fn authored_locations_survive_replacement() {
    let project = tempfile::tempdir().expect("project");
    let root = project.path().canonicalize().expect("path");
    fs::create_dir(root.join("src")).expect("src");
    let file = root.join("src/App.tsx");
    fs::write(&file, "").expect("source");
    // The inline map points the second generated line to App.tsx at 5:3.
    let script = r#"const jsx = () => Error("react-stack-top-frame");
function App() { return jsx(); }
const at = (id, fields) => Object.assign(document.getElementById(id), fields);
document.body.append(...[...document.querySelectorAll('p')].map((p) => {
  const made = document.createElement('p'); made.id = p.id; p.remove(); return made;
}));
const own = { _debugStack: App(), _debugOwner: null };
at("own", { __reactFiber$1: own });
at("sibling", { __reactFiber$1: { ...own } });
at("library", { __reactFiber$1: { _debugStack: "Error\n at lib.js:1:1", _debugOwner: own } });
at("svelte", { __svelte_meta: { loc: { file: "src/App.svelte", line: 3, column: 4 } } });
//# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJzb3VyY2VzIjpbIkFwcC50c3giXSwibmFtZXMiOltdLCJtYXBwaW5ncyI6IjtBQUlFIn0="#;
    let (report, _) = open(
        r#"<!doctype html><p id="own"></p><p id="sibling"></p><p id="library"></p><p id="svelte"></p><script type="module" src="/src/App.tsx"></script>"#,
        &[("/src/App.tsx", "text/javascript", script)],
        Some(&root),
    );
    for id in ["own", "sibling", "library"] {
        assert_eq!(
            find(&report["tree"], id).expect("node")["original"],
            json!({"file":file,"line":5,"column":3})
        );
    }
    assert_eq!(
        find(&report["tree"], "svelte").expect("node")["original"],
        json!({"file":root.join("src/App.svelte"),"line":3,"column":5})
    );
}
#[test]
fn script_places_never_name_the_temporary_directory() {
    for _ in 0..2 {
        let (report, _) = open(
            r#"<!doctype html><script type="module" src="/lib/toast.js"></script>"#,
            &[(
                "/lib/toast.js",
                "text/javascript",
                "const made = document.createElement('p');\nmade.id = 'toast';\ndocument.body.append(made);",
            )],
            None,
        );
        assert_eq!(
            find(&report["tree"], "toast").expect("node")["generated"],
            json!({"file":"/lib/toast.js","line":1,"column":23})
        );
    }
}
#[test]
fn a_form_with_a_group_of_radio_buttons_is_listed() {
    // The search for the place of an element lists the keys of each.
    let (report, _) = open(
        "<!doctype html><form id=form><input type=radio name=size value=s><input type=radio name=size value=m checked></form>
<script>form.dataset.keys = Object.keys(form); const size = form.elements.size; form.dataset.size = size.value; form.dataset.first = size[0].value; form.dataset.each = [...size].map(one => one.value);</script>",
        &[],
        None,
    );
    let html = report["html"].as_str().expect("HTML");
    assert!(
        html.contains(r#"data-keys="0,1" data-size="m" data-first="s" data-each="s,m""#),
        "{html}"
    );
}
