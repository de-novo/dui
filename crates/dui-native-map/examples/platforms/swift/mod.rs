//! Read typed Swift trees by compiler symbol, preserving source locations for unresolved values.
use serde_json::{Value as V, json};
use std::collections::{HashMap, HashSet};
mod bindings;
mod compiler;
mod images;
mod shaders;
mod values;
pub(super) use compiler::trees;

const SHADER: &str = "$s7SwiftUI6ShaderVD";
const MAIN: &str = "c:objc(cs)NSBundle(cpy)mainBundle";
type Read = Result<V, V>;
fn gap(reason: impl Into<String>) -> V {
    json!({"reason":reason.into()})
}
fn at(reason: impl Into<String>, place: &str) -> V {
    json!({"reason":reason.into(),"at":place})
}
fn list(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or("undefined")
}
fn kind(v: &V) -> &str {
    text(&v["_kind"])
}
fn usr(v: &V) -> &str {
    text(&v["decl"]["decl_usr"])
}
fn name(v: &V) -> &str {
    text(&v["name"]["base_name"]["name"])
}
fn bare(mut v: &V) -> &V {
    while let Some(inner) = v.get("sub_expr")
        && kind(v) != "optional_try_expr"
    {
        v = inner
    }
    v
}
fn defaulted(v: &V) -> bool {
    v.is_null() || kind(v) == "default_argument_expr"
}
struct Call<'a> {
    symbol: &'a str,
    on: &'a V,
    args: &'a [V],
}
impl<'a> Call<'a> {
    fn new(node: &'a V) -> Self {
        if kind(node) != "call_expr" {
            return Self {
                symbol: usr(node),
                on: &node["base"],
                args: &[],
            };
        }
        let target = bare(&node["fn"]);
        let bound = target.get("args").is_some() && target.get("fn").is_some();
        Self {
            symbol: usr(if bound { bare(&target["fn"]) } else { target }),
            on: if bound {
                &target["args"]["args"][0]["expr"]
            } else {
                &V::Null
            },
            args: list(&node["args"]["args"]),
        }
    }
    fn arg(&self, i: usize) -> &'a V {
        self.args.get(i).map_or(&V::Null, |a| &a["expr"])
    }
    fn labelled(&self, label: &str) -> &'a V {
        self.args
            .iter()
            .find(|a| a["label"] == label)
            .map_or(&V::Null, |a| &a["expr"])
    }
}
fn children(v: &V) -> impl Iterator<Item = &V> {
    v.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| *k != "range")
        .map(|(_, v)| v)
        .chain(list(v))
}
fn substitute(v: &mut V, id: &V, value: &V) {
    if kind(v) == "opaque_value_expr" && v["identity"] == *id {
        *v = value.clone();
        return;
    }
    match v {
        V::Object(m) => m.values_mut().for_each(|n| substitute(n, id, value)),
        V::Array(a) => a.iter_mut().for_each(|n| substitute(n, id, value)),
        _ => {}
    }
}
fn open(v: &mut V) {
    if kind(v) == "open_existential_expr"
        && let Some(m) = v.as_object_mut()
        && let (Some(slot), Some(value)) = (m.remove("opaque_value"), m.remove("existential_value"))
        && let Some(inner) = m.get_mut("sub_expr")
    {
        substitute(inner, &slot["identity"], &value)
    }
    match v {
        V::Object(m) => m.values_mut().for_each(open),
        V::Array(a) => a.iter_mut().for_each(open),
        _ => {}
    }
}

struct Program<'a> {
    given: &'a V,
    rules: &'a V,
    symbols: HashMap<&'a str, &'a V>,
    parents: HashMap<*const V, &'a V>,
    files: HashMap<*const V, &'a str>,
    declared: HashMap<&'a str, &'a V>,
    nodes: Vec<&'a V>,
    image: bool,
}
impl<'a> Program<'a> {
    fn index(&mut self, node: &'a V, parent: Option<&'a V>, file: &'a str) {
        if node.is_array() {
            for child in list(node) {
                self.index(child, parent, file)
            }
            return;
        }
        if !node.is_object() {
            return;
        }
        if let Some(p) = parent {
            self.parents.insert(node, p);
        } else {
            self.files.insert(node, file);
        }
        if kind(node) == "var_decl"
            && let Some(key) = node["usr"].as_str()
        {
            self.declared.insert(key, node);
        }
        self.nodes.push(node);
        for child in children(node) {
            self.index(child, Some(node), file)
        }
    }
    fn parent(&self, v: &V) -> Option<&'a V> {
        self.parents.get(&std::ptr::from_ref(v)).copied()
    }
    fn place(&self, node: &V) -> String {
        let mut v = node;
        let range = &v["range"];
        while let Some(up) = self.parent(v) {
            v = up
        }
        let file = self
            .files
            .get(&std::ptr::from_ref(v))
            .copied()
            .unwrap_or("undefined");
        let pos = |key: &str| {
            range
                .get(key)
                .map_or_else(|| "undefined".to_owned(), V::to_string)
        };
        format!("{file}@{}-{}", pos("start"), pos("end"))
    }
    fn role(&self, key: &str) -> &str {
        text(&self.rule(key)["role"])
    }
    fn rule(&self, key: &str) -> &V {
        self.symbols.get(key).copied().unwrap_or(&V::Null)
    }
}

pub(super) fn uses(trees: &V, given: &V, rules: &V) -> V {
    let mut trees = trees.clone();
    open(&mut trees);
    let mut p = Program {
        given,
        rules,
        symbols: list(&rules["symbols"])
            .iter()
            .map(|r| (text(&r["usr"]), r))
            .collect(),
        parents: HashMap::new(),
        files: HashMap::new(),
        declared: HashMap::new(),
        nodes: vec![],
        image: rules.get("filters").is_some(),
    };
    for tree in list(&trees) {
        p.index(&tree["tree"], None, text(&tree["file"]))
    }
    let mut seen = HashSet::new();
    let mut inner: HashSet<*const V> = HashSet::new();
    let mut out = vec![];
    for node in &p.nodes {
        if kind(node) != "call_expr" {
            continue;
        }
        let call = Call::new(node);
        let place = p.place(node);
        if !seen.insert((place.clone(), call.symbol)) || inner.contains(&std::ptr::from_ref(*node))
        {
            continue;
        }
        if p.image {
            if p.role(call.symbol) == "picture" {
                out.push(match p.value(call.arg(0)).and_then(images::programs) {
                    Ok(programs) => json!({"at":place,"programs":programs,"gaps":[]}),
                    Err(error) => json!({"at":place,"programs":[],"gaps":[error]}),
                });
            }
        } else if let Some(row) = p.shader_use(node, &mut inner) {
            out.push(row)
        }
    }
    V::Array(out)
}

// Compare full uses, including unresolved cases, while the standalone Mac proofs
// still depend on the JavaScript readers.
#[test]
fn recorded_calls_match_with_and_without_app_state() {
    use super::{check, read, script};
    let files = json!({"s:3App5LooksV3url10Foundation3URLVvp":"/a.metallib","s:3App5LooksV4data10Foundation4DataVvp":"/b","s:3App5LooksV5phaseSdvp":0.25});
    for (folder, export, states) in [
        (
            "core-image",
            "core-image-calls.mjs#coreImageUses",
            vec![json!({}), json!({"s:3App8PicturesC4blurSdvp":3})],
        ),
        (
            "shaders",
            "shader-calls.mjs#shaderUses",
            vec![json!({}), files],
        ),
    ] {
        let trees = read(&format!("fixtures/native-{folder}/calls.json"));
        let rules = read(&format!("rules/input/{folder}.v1.json"));
        for tree in list(trees) {
            let input = json!([tree]);
            for values in &states {
                for (platform, environment) in [
                    ("macOS", json!({"colorScheme":"light"})),
                    ("macOS", json!({"colorScheme":"dark"})),
                    ("macOS", json!({})),
                    ("iOS", json!({"colorScheme":"light"})),
                ] {
                    let given =
                        json!({"platform":platform,"environment":environment,"values":values});
                    let expected = script(export, json!([input, given]));
                    let actual = uses(&input, &given, rules);
                    assert!(!list(&expected).is_empty());
                    assert_eq!(list(&actual).len(), list(&expected).len(), "{folder}");
                    for (a, b) in list(&actual).iter().zip(list(&expected)) {
                        check(
                            a,
                            b,
                            &format!("{folder} {platform} {environment} {}", b["at"]),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn refused_sources_and_unknown_filters_do_not_produce_programs() {
    use super::{check, read, script};
    let rules = read("rules/input/core-image.v1.json");
    let call = |symbol: &str, expr: V| {
        json!({
            "_kind":"call_expr","range":{"start":4,"end":18},
            "fn":{"_kind":"declref_expr","decl":{"decl_usr":symbol}},
            "args":{"args":[{"expr":expr}]}
        })
    };
    let mut rejected = vec![
        call(
            "c:objc(cs)CIFilter(cm)filterWithName:",
            json!({"_kind":"string_literal_expr","value":"UnknownFilter"}),
        ),
        json!({"_kind":"integer_literal_expr","value":"2"}),
    ];
    for group in list(&rules["open"]) {
        rejected.push(call(text(&group["usrs"][0]), V::Null));
    }
    for expr in rejected {
        let tree = call("c:objc(cs)NSCIImageRep(im)initWithCIImage:", expr);
        let input = json!([{"file":"refusal.swift","tree":tree}]);
        let given = json!({"platform":"macOS"});
        let expected = script("core-image-calls.mjs#coreImageUses", json!([input, given]));
        let actual = uses(&input, &given, rules);
        check(&actual, &expected, "Core Image refusal");
        assert_eq!(actual[0]["programs"], json!([]));
        assert_eq!(list(&actual[0]["gaps"]).len(), 1);
    }
}
