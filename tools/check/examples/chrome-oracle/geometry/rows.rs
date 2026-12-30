use super::{
    HashMap, Mode, Value, background, js, json,
    measure::{self, bounds, rect, relative},
    summary,
};
use crate::{
    alignment::{self, Node},
    audit::unverified,
    determinism::{self, Reference},
};

pub const UNPAIRED: &str = "position-uncertain root has no paired Chrome box";

fn visible(element: &Value) -> bool {
    let [_, _, w, h] = rect(&element["rect"]);
    element["rendered"] == true && w > 0. && h > 0.
}

fn parent_path(element: &Value) -> Option<&str> {
    let (parent, _) = element["xpath"].as_str()?.rsplit_once('/')?;
    (!parent.is_empty()).then_some(parent)
}

/// Fallback frames for elements whose parent or previous sibling did not align.
#[derive(Default)]
struct Relations<'a> {
    paths: HashMap<&'a str, &'a Value>,
    previous: HashMap<String, &'a Value>,
}

impl<'a> Relations<'a> {
    fn new(chrome: &'a Value) -> Self {
        let mut relations = Self::default();
        let mut last = HashMap::new();
        for element in js::items(&chrome["elements"]) {
            if let Some(path) = element["xpath"].as_str() {
                relations.paths.insert(path, element);
            }
            let parent = parent_path(element);
            if !element["index"].is_null()
                && let Some(&sibling) = last.get(&parent)
            {
                relations
                    .previous
                    .insert(js::text(&element["index"]), sibling);
            }
            if visible(element) {
                last.insert(parent, element);
            }
        }
        relations
    }
}

fn origin(value: &Value) -> bool {
    value["x"].is_number() && value["y"].is_number()
}

#[derive(Default)]
struct Positioning {
    sources: serde_json::Map<String, Value>,
    exclusions: Vec<Value>,
    relative: Vec<Value>,
    skipped: Vec<Value>,
}

impl Positioning {
    fn source(&mut self, id: &str, box_value: Option<&Value>, parent: Option<&str>) -> bool {
        let Some(p) = box_value
            .map(|b| &b["positioning"])
            .filter(|p| p["status"] == "unverified")
        else {
            return false;
        };
        self.sources.insert(
            id.to_owned(),
            json!({
                "reason": super::fallback(&p["reason"],"unresolved position"),
                "approximation": super::fallback(&p["approximation"],"normal-flow"),
                "properties": js::items(&p["properties"]).iter().map(js::text).collect::<Vec<_>>(),
                "parentSourceNodeId": parent
            }),
        );
        true
    }

    fn exclude(
        &mut self,
        row: &mut Value,
        root: &str,
        actual: Option<&Value>,
        frames: Option<Frames>,
    ) {
        let mut evidence = self.sources[root].clone();
        if let Some(map) = evidence.as_object_mut() {
            map.remove("parentSourceNodeId");
        }
        evidence["sourceNodeId"] = root.into();
        evidence["inherited"] = frames.is_some().into();
        if let Some(frames) = frames {
            match frames.relative(row, root, &evidence, actual) {
                Ok(relative) => self.relative.push(relative),
                Err(reason) => {
                    evidence["relativeExclusion"] = reason.into();
                    self.skipped.push(json!({"nodeId": row["nodeId"], "tag": row["tag"], "rootNodeId": root, "rootReason": evidence["reason"], "excluded": reason}));
                }
            }
        }
        let mut exclusion = evidence.clone();
        exclusion["nodeId"] = row["nodeId"].clone();
        exclusion["tag"] = row["tag"].clone();
        self.exclusions.push(exclusion);
        evidence["status"] = "approximated".into();
        row["positionUncertainty"] = evidence;
        row["unverified"] = "unresolved position geometry".into();
        if let Some(actual) = actual {
            row["approximateRenderer"] = bounds(rect(actual));
        }
    }
}

struct Frames<'a> {
    root_box: &'a Value,
    root_oracle: Option<&'a Value>,
    model_index: usize,
    oracle: &'a Value,
    parent: &'a Value,
}

impl Frames<'_> {
    fn relative(
        &self,
        row: &Value,
        root: &str,
        evidence: &Value,
        actual: Option<&Value>,
    ) -> Result<Value, &'static str> {
        if !origin(self.root_box) {
            return Err("position-uncertain root has no renderer box origin");
        }
        let root_rect = &self.root_oracle.ok_or(UNPAIRED)?["rect"];
        if !origin(root_rect) {
            return Err("position-uncertain root has no Chrome box origin");
        }
        let actual = actual.ok_or("descendant has no renderer box")?;
        if actual["fontEvidence"] == "unknown" {
            return Err("descendant text geometry depends on unknown font evidence");
        }
        let page = rect(actual);
        let expected = rect(&row["oracle"]);
        let renderer = relative(page, rect(self.root_box));
        let oracle = relative(expected, rect(root_rect));
        let mut result = json!({
            "measurement": "relative-to-position-uncertain-root", "nodeId": row["nodeId"], "tag": row["tag"],
            "modelIndex": self.model_index, "parentNodeId": self.parent["id"], "rootNodeId": root,
            "rootReason": evidence["reason"], "rootApproximation": evidence["approximation"], "rootProperties": evidence["properties"],
            "renderer": bounds(renderer), "oracle": bounds(oracle), "pageRenderer": bounds(page), "pageOracle": bounds(expected),
            "rootRenderer": bounds(rect(self.root_box)), "rootOracle": bounds(rect(root_rect)), "alignmentConfidence": row["alignmentConfidence"]
        });
        if let Some(index) = self.oracle.get("index") {
            result["chromeIndex"] = index.clone();
        }
        measure::measure(&mut result, renderer, oracle);
        Ok(result)
    }
}

fn previous(nodes: &[Node]) -> Vec<Option<usize>> {
    let mut previous = vec![None; nodes.len()];
    for node in nodes {
        for pair in node.children.windows(2) {
            previous[pair[1]] = Some(pair[0]);
        }
    }
    previous
}

/// Matched frames take precedence over Chrome document-order fallbacks.
struct AlignedFrames<'a> {
    nodes: &'a [Node<'a>],
    elements: &'a [alignment::Element],
    previous: Vec<Option<usize>>,
    inside_svg: Vec<bool>,
    ids: &'a [String],
    by_id: &'a HashMap<String, &'a Value>,
    oracle: &'a HashMap<usize, &'a Value>,
    relations: Relations<'a>,
}

impl AlignedFrames<'_> {
    fn score(&self, row: &mut Value, i: usize, actual: &Value, dom: &Value) {
        let a = rect(actual);
        let b = rect(&dom["rect"]);
        measure::measure(row, a, b);
        row["renderer"] = summary::select(actual, &measure::AXES);
        row["modelIndex"] = i.into();
        if let Some(index) = dom.get("index") {
            row["chromeIndex"] = index.clone();
        }
        let text = &self.elements[i];
        let snippet = js::collapse(if text.own_text.is_empty() {
            &text.inner_text
        } else {
            &text.own_text
        });
        row["textSnippet"] =
            String::from_utf16_lossy(&snippet.encode_utf16().take(120).collect::<Vec<_>>()).into();
        if self.inside_svg[i] {
            row["independentParentFrame"] = true.into();
        }
        for (relation, key, field, fallback, sibling) in [
            (
                self.nodes[i].parent,
                "parentNodeId",
                "relativeToParent",
                parent_path(dom).and_then(|p| self.relations.paths.get(p)),
                false,
            ),
            (
                self.previous[i],
                "previousSiblingNodeId",
                "previousSiblingOffset",
                self.relations.previous.get(&js::text(&dom["index"])),
                true,
            ),
        ] {
            let Some(j) = relation else { continue };
            row[key] = self.ids[j].clone().into();
            let expected = self
                .oracle
                .get(&j)
                .map(|e| &e["rect"])
                .filter(|r| !r.is_null())
                .or_else(|| fallback.map(|e| &e["rect"]).filter(|r| !r.is_null()));
            if let Some(frame) = self.by_id.get(&self.ids[j]).copied().zip(expected) {
                row[field] = measure::comparison(a, b, frame, sibling);
            }
        }
        if let Some(bg) = background::compare(actual, dom) {
            row["background"] = bg;
        }
        if js::truthy(&actual["styleAnimation"]) {
            row["styleAnimation"] = actual["styleAnimation"].clone();
        }
    }
}

pub fn compare(
    report: &mut Value,
    model: &Value,
    component: &Value,
    chrome: &Value,
    boxes: &Value,
    mode: Mode,
) {
    let nodes = alignment::collect_model(&component["root"]);
    let elements = alignment::model_elements(&nodes.iter().collect::<Vec<_>>());
    let drawn: Vec<_> = alignment::body_elements(chrome, mode == Mode::Identity)
        .into_iter()
        .filter(|e| e["rendered"] == true || e["namespace"] == "http://www.w3.org/2000/svg")
        .collect();
    let alignment = alignment::align(&elements, &alignment::chrome_elements(&drawn), mode);
    let paired = alignment.pairs.len();
    report["alignment"] = json!({
        "mode": mode,
        "modelElements": nodes.len(),
        "chromeElements": drawn.len(),
        "paired": paired,
        "unpairedModel": nodes.len()-paired,
        "unpairedChrome": drawn.len()-paired,
        "tagMismatches": alignment.tag_mismatches().count(),
        "lowConfidence": alignment.low_confidence().count(),
        "meanConfidence": js::number(alignment.mean_confidence())
    });
    let pairs = alignment.pairs.iter().filter(|p| p.tag_match);
    let oracle: HashMap<_, _> = pairs
        .clone()
        .map(|p| (p.model_index, drawn[p.chrome_index]))
        .collect();
    let relations = Relations::new(chrome);
    let ids: Vec<_> = nodes.iter().map(|n| js::text(&n.value["id"])).collect();
    let by_id: HashMap<_, _> = js::items(boxes)
        .iter()
        .map(|b| (js::text(&b["id"]), b))
        .collect();
    let renderer = |i: usize| by_id.get(&ids[i]).copied();
    let chain = |i| std::iter::successors(Some(i), |&i: &usize| nodes[i].parent);
    let marked = |i| determinism::marked(chain(i).map(|j| nodes[j].value));
    let reference = Reference::inspect(chrome);
    let execution = if reference.is_legacy() && !(0..nodes.len()).any(|i| marked(i).is_some()) {
        determinism::executed(model)
    } else {
        None
    };
    let unverified = unverified::of_screen(model, &nodes);
    if let Some(reason) = unverified {
        report["verification"] = json!({"status": "unverified", "reason": reason.code});
    }
    let mut inside_svg = Vec::new();
    for node in &nodes {
        inside_svg.push(
            node.parent
                .is_some_and(|p| elements[p].tag == "svg" || inside_svg[p]),
        );
    }
    let frames = AlignedFrames {
        nodes: &nodes,
        elements: &elements,
        previous: previous(&nodes),
        inside_svg,
        ids: &ids,
        by_id: &by_id,
        oracle: &oracle,
        relations,
    };
    let mut positioning = Positioning::default();
    let mut nearest: Vec<Option<usize>> = Vec::new();
    // Parent-first traversal links even unpaired roots into the evidence chain.
    for (i, node) in nodes.iter().enumerate() {
        let parent = node.parent.and_then(|p| nearest[p]);
        let source = positioning.source(&ids[i], renderer(i), parent.map(|p| ids[p].as_str()));
        nearest.push(if source { Some(i) } else { parent });
    }
    let mut rows = Vec::new();
    let mut legacy = 0;
    for pair in pairs {
        let i = pair.model_index;
        let dom = oracle[&i];
        if !visible(dom) {
            continue;
        }
        let node = &nodes[i];
        let actual = renderer(i);
        let mut row = json!({
            "nodeId": node.value["id"],
            "tag": node.value["tag"],
            "oracle": dom["rect"],
            "alignmentConfidence": js::number(pair.confidence)
        });
        if let Some(fonts) = actual.map(|own| &own["machineFonts"])
            && !fonts.is_null()
        {
            row["machineFonts"] = fonts.clone();
        }
        if let Some(reason) = unverified {
            row["unverified"] = reason.reason.into();
        } else if reference.is_legacy()
            && let Some(dependency) = marked(i).or(execution)
        {
            legacy += 1;
            row["unverified"] = determinism::LEGACY.into();
            row["unverifiedDetail"] = dependency.exclusion().into();
            row["exclusion"] = "legacy-unseeded-reference".into();
        } else if let Some(root) = nearest[i] {
            let frames = node.parent.filter(|_| root != i).map(|p| Frames {
                root_box: renderer(root).unwrap_or(&Value::Null),
                root_oracle: oracle.get(&root).copied().or_else(|| {
                    let path = elements[root].xpath.as_deref()?;
                    js::items(&chrome["elements"])
                        .iter()
                        .find(|e| e["xpath"] == path && js::lower(&e["tag"]) == elements[root].tag)
                }),
                model_index: i,
                oracle: dom,
                parent: nodes[p].value,
            });
            positioning.exclude(&mut row, &ids[root], actual, frames);
        } else if let Some(actual) = actual {
            if actual["fontEvidence"] == "unknown" {
                row["fontEvidence"] = "unknown".into();
                row["unverified"] =
                    "text geometry depends on a font face whose screen applicability is unknown"
                        .into();
            } else if !origin(actual) {
                row["unverified"] =
                    "box geometry depends on a transform that is not resolved".into();
            } else {
                frames.score(&mut row, i, actual, dom);
            }
        } else {
            row["missingRendererBox"] = true.into();
        }
        rows.push(row);
    }
    measure::classify(&mut rows);
    report["referenceDeterminism"] = reference.report(legacy);
    report["rows"] = rows.into();
    report["positioningSources"] = positioning.sources.into();
    report["positioningExclusions"] = positioning.exclusions.into();
    report["relativeRows"] = positioning.relative.into();
    report["relativeExclusions"] = positioning.skipped.into();
    summary::finish(report);
}
