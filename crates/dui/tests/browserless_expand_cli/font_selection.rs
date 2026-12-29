//! Requests, live font identities and coverage through the shipped CLI.

use crate::expanded::{expanded_root, expanded_text, find_element_by_tag, report_json};
use crate::fixture::{run_expand_with_size, write_fixture};
use crate::remote_fixture::generated_sfnt;
use crate::runtime_fixture::runtime_style_script;
use serde_json::Value;

fn project(script: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("project");
    write_fixture(root.path(), &runtime_style_script(script));
    root
}

fn observe(root: &tempfile::TempDir, width: u32, height: u32) -> (String, Value) {
    let run = tempfile::tempdir().expect("output");
    let out = run.path().join("expanded.json");
    let report = run.path().join("report.json");
    let (response, stderr) = run_expand_with_size(
        root.path(),
        &out,
        width,
        height,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");

    let observation = find_element_by_tag(&tree, "p").expect("observed font result");
    (expanded_text(observation), report_json(&report))
}

#[test]
fn font_checks_select_descriptors_before_testing_unicode_coverage() {
    let script = r#"
const add = (name, unicodeRange, descriptors = {}) => {
  const face = new FontFace('Probe', 'url(/' + name + '.woff2)', { unicodeRange, ...descriptors });
  document.fonts.add(face);
  return face;
};
add('latin', 'U+0041');
add('emoji', 'U+1F600');
add('italic', 'U+0049', { style: 'italic' });
const bold = add('bold', 'U+0042', { weight: '700' });
const check = (font, text) => document.fonts.check(font, text);
const sample = (font) => ['A', '😀', '😁', 'I', 'B'].map(text => check(font, text)).join(',');
const results = [
  'missing=' + check('16px Absent', 'A'),
  'regular=' + sample('16px Probe'),
  'italic=' + sample('italic 16px Probe'),
  'bold=' + sample('700 16px Probe'),
  'fallback=' + sample('600 16px Absent, Probe'),
];
bold.weight = 'normal';
results.push('changed=' + check('16px Probe', 'B'));
const summary = document.createElement('p');
summary.textContent = results.join(' ');
window.__duiTarget = summary;
"#;
    let (text, evidence) = observe(&project(script), 390, 844);
    assert_eq!(
        text,
        concat!(
            "missing=true regular=false,false,true,true,true ",
            "italic=true,true,true,false,true bold=true,true,true,true,false ",
            "fallback=true,true,true,true,false changed=false"
        )
    );

    let faces = evidence["fontFaces"].as_array().expect("font evidence");
    assert_eq!(faces.len(), 4, "{faces:?}");
    assert!(
        faces
            .iter()
            .all(|face| face["inFontSet"] == true && face["status"] == "unloaded"),
        "{faces:?}"
    );
    for outcome in ["answered", "failed", "pending"] {
        let requests = evidence["network"][outcome]
            .as_array()
            .expect("network evidence");
        assert!(
            requests.iter().all(|request| request["type"] != "font"),
            "{outcome} contained a speculative font request: {requests:?}"
        );
    }
}

#[test]
fn font_ranges_expose_canonical_values_but_retain_descriptor_spelling_in_evidence() {
    let script = r#"
const source = "url('/font.woff2')";
const face = new FontFace('Letters',source,{unicodeRange:'u+4?, U+0041'});
const broken = new FontFace('Invalid',source,{unicodeRange:'U+?1'});
const badWeight = new FontFace('InvalidWeight',source,{weight:'broken'});
badWeight.loaded.catch(()=>{});
broken.loaded.catch(()=>{});
document.fonts.add(face);
document.fonts.add(broken);
document.fonts.add(badWeight);
let error;
try { face.unicodeRange = 'U+110000'; } catch(e) { error = e.name; }
const summary=document.createElement('p');
summary.textContent=[face.unicodeRange,error,broken.status,broken.unicodeRange,badWeight.status,badWeight.weight,
   document.fonts.check('16px Invalid','A'),document.fonts.check('16px Invalid, Letters','A')].join('|');
window.__duiTarget=summary;
"#;
    let (text, report) = observe(&project(script), 1440, 920);
    assert_eq!(
        text,
        "U+40-4F, U+41|SyntaxError|error|U+0-10FFFF|error|normal|true|false"
    );
    let faces = report["fontFaces"].as_array().expect("font faces");
    let valid = faces
        .iter()
        .find(|face| face["family"] == "Letters")
        .expect("letters");
    assert_eq!(valid["unicodeRange"], "u+4?, U+0041");
}

#[test]
fn load_returns_live_objects_from_each_family_and_sees_descriptor_mutations() {
    let bytes = serde_json::to_string(&generated_sfnt(400)).expect("font data");
    let script = r#"
const data = new Uint8Array(__BYTES__);
const add = (family,unicodeRange,weight) => {
  const f=new FontFace(family,data,{unicodeRange,weight});
  document.fonts.add(f);
  return f;
};
const faces=[add("First","U+41","normal"),add("First","U+42","400"),add("Second","U+43","normal")];
const output=document.createElement("p");
window.__duiTarget=output;
const observe=async (sample) => {
  const matched=await document.fonts.load("16px First, Second",sample);
  return matched.map(f=>faces.indexOf(f)).join(",");
};
(async () => {
  const values=[await observe("ABC"),await observe("C"),await observe("")];
  faces[0].unicodeRange="U+44";
  values.push(await observe("ABC"));
  document.fonts.delete(faces[1]);
  values.push(await observe("ABC"));
  output.textContent=values.join("|");
})().catch(e=>{output.textContent=e.name;});
"#
    .replace("__BYTES__", &bytes);
    let root = project(&script);
    for (w, h) in [(390, 844), (1440, 920)] {
        let (text, report) = observe(&root, w, h);
        assert_eq!(text, "0,1,2|2||1,2|2");
        assert_eq!(report["completedWithoutFatalError"], true);
        // Component expansions do not perform the static document replay.
        let (again, repeated) = observe(&root, w, h);
        assert_eq!(again, text);
        assert_eq!(repeated["fontFaces"], report["fontFaces"]);
    }
}

#[test]
fn font_queries_use_full_folding_and_directional_angle_search() {
    let root = project(
        r#"
const add = (family,style,unicodeRange) => {
  const f = new FontFace(family,'url(/not-requested.woff2)', {style,unicodeRange});
  document.fonts.add(f);
};
add('Straße','oblique 4deg','U+41');
add('Straße','oblique 9deg','U+42');
add('Straße','oblique 30deg','U+43');
add('Straße','oblique .05turn','U+44');
const select = (style) => Array.from('ABCD').filter(c =>
    !document.fonts.check(style + ' 16px STRASSE', c)).join('');
const result=document.createElement('p');
result.textContent=['oblique 7deg','oblique','oblique 30deg'].map(select).join('|');
window.__duiTarget=result;
"#,
    );
    for (w, h) in [(390, 844), (1440, 920)] {
        let (observed, report) = observe(&root, w, h);
        assert_eq!(observed, "A|D|C");
        assert!(
            report["fontFaces"]
                .as_array()
                .expect("faces")
                .iter()
                .all(|f| f["loadCalled"] == false)
        );
    }
}

#[test]
fn a_binary_decode_error_keeps_the_face_in_matching_until_removed() {
    let root = project(
        r#"
const face = new FontFace('Broken', new Uint8Array([0]), {unicodeRange: 'U+42'});
const invalid = new FontFace('Invalid', new Uint8Array([0]), {weight:'wrong'});
const set = document.fonts;
set.add(invalid);
set.add(face);
const output = document.createElement('p');
window.__duiTarget = output;
const observed = promise => promise.then(list => list.length, error => error.name);
(async () => {
  const failed = await Promise.all([observed(invalid.loaded), observed(face.loaded)]);
  const font = '16px Invalid, Broken';
  const results = [set.check(font, 'A'), set.check(font, 'B'),
                   await observed(set.load(font, 'A')), await observed(set.load(font, 'B'))];
  set.delete(face);
  output.textContent = [...failed, ...results, set.check(font, 'B'), await observed(set.load(font, 'B'))].join('|');
})().catch(error => {output.textContent = error.name;});
"#,
    );
    for (w, h) in [(390, 844), (1440, 920)] {
        let (text, report) = observe(&root, w, h);
        assert_eq!(
            text,
            "SyntaxError|SyntaxError|true|false|0|SyntaxError|true|0"
        );
        assert_eq!(report["completedWithoutFatalError"], true);
    }
}

#[test]
fn font_events_keep_their_order_and_faces_through_success_and_failure() {
    let script = r#"
const output=document.createElement('p');
window.__duiTarget=output;
const set=new FontFaceSet();
const good=new FontFace('Good',new Uint8Array(__DATA__));
const bad=new FontFace('Bad',new Uint8Array([1,2]));
const log=[];
function record(event) {
  log.push(event.type+':'+event.fontfaces.map(face=>face.family).join(','));
  output.textContent=log.join('|');
}
set.onloading=record;
set.onloadingdone=record;
set.onloadingerror=record;
set.add(good).add(bad).add(good);
good.loaded.then(()=>log.push(good.status));
bad.loaded.catch(e=>log.push(e.name));
"#
    .replace(
        "__DATA__",
        &serde_json::to_string(&generated_sfnt(400)).expect("bytes"),
    );
    let root = project(&script);
    for (w, h) in [(390, 844), (1440, 920)] {
        let (text, report) = observe(&root, w, h);
        assert_eq!(
            text,
            "loading:|loaded|SyntaxError|loadingdone:Good|loadingerror:Bad"
        );
        assert_eq!(report["fontFaces"][0]["status"], "loaded");
        assert_eq!(report["fontFaces"][1]["status"], "error");
    }
}
