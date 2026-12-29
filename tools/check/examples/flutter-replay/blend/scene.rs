use super::*;
const PAINT: &str = "dart:ui.Paint.blendMode";
struct Rows {
    raw: Vec<V>,
    locations: Vec<V>,
    converted: Vec<V>,
    seen: BTreeSet<String>,
    expected: BTreeMap<String, String>,
}
impl Rows {
    fn parse(text: &str) -> Result<Self> {
        let mut start = 0;
        let mut raw = vec![];
        let mut locations = vec![];
        let mut inputs = vec![];
        for (i, line) in text.trim_end().split('\n').enumerate() {
            let end = start + line.len();
            let location =
                json!({"file":"facts.jsonl","line":i+1,"column":1,"start":start,"end":end});
            start = end + 1;
            let facts: V = serde_json::from_str(line)?;
            let mut given = vec![];
            for fact in arr(&facts)? {
                require!(
                    fact["platform"] == "Flutter"
                        && fact
                            .as_object()
                            .ok_or("bad fact")?
                            .keys()
                            .all(|k| matches!(k.as_str(), "path" | "value" | "platform" | "unit")),
                    "invalid Flutter fact"
                );
                let mut f = fact.clone();
                f["from"] = json!({"location":location,"text":line,"syntax":"inline"});
                given.push(f)
            }
            raw.push(facts);
            locations.push(location);
            inputs.push(V::Array(given))
        }
        let converted = bridge("--fact-elements", "Flutter", &inputs)?;
        require!(
            converted.iter().all(|r| r["unresolvedStyle"] == json!([])),
            "unresolved layer style"
        );
        let expected = TARGETS
            .into_iter()
            .chain([("srcOver", "normal")])
            .map(|(id, mode)| (format!("{id}.layer"), mode.to_string()))
            .collect();
        Ok(Self {
            raw,
            locations,
            converted,
            seen: BTreeSet::new(),
            expected,
        })
    }
    fn node(&mut self, node: &V, control: &V, boxes: &V) -> Result<V> {
        let id = string(&node["id"])?;
        require!(
            self.seen.insert(id.into()) && boxes.get(id).is_some() && control["id"] == id,
            "duplicate or mismatched box"
        );
        let index = |n: &V| -> Result<usize> {
            let i = n["row"].as_u64().ok_or("invalid row")? as usize;
            require!(i < self.raw.len(), "missing layer row");
            Ok(i)
        };
        let i = index(node)?;
        let facts = arr(&self.raw[i])?;
        let (paint, other): (Vec<_>, Vec<_>) = facts.iter().partition(|f| f["path"] == PAINT);
        require!(
            self.raw[index(control)?] == json!(other),
            "changed control facts"
        );
        let styles = writes(&self.converted[i], "blendMode")?;
        let expected = self.expected.remove(id);
        require!(
            paint.len() == usize::from(expected.is_some()) && styles.len() == paint.len(),
            "unexpected paint declarations"
        );
        if let Some(mode) = expected {
            require!(
                paint[0]["value"] == id.trim_end_matches(".layer")
                    && form(&styles[0]["value"]) == mode,
                "wrong blend mode"
            )
        }
        let children = arr(&node["children"])?;
        let controls = arr(&control["children"])?;
        require!(children.len() == controls.len(), "changed descendants");
        let children = children
            .iter()
            .zip(controls)
            .map(|(a, b)| self.node(a, b, boxes))
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"kind":"element","tag":"div","id":id,"location":self.locations[i],"style":self.converted[i]["style"],"children":children}),
        )
    }
}
pub fn build(text: &str, cases: &V, w: usize, h: usize) -> Result<V> {
    let modes = &cases["modes"];
    let omitted = &cases["omitted"];
    let boxes = &modes["boxes"];
    require!(
        same_numbers(&boxes["root"], &json!([0, 0, w, h]))
            && ["boxes", "brightness", "fontSize"]
                .iter()
                .all(|k| modes[k] == omitted[k]),
        "different host settings"
    );
    let mut rows = Rows::parse(text)?;
    let root = rows.node(&modes["root"], &omitted["root"], boxes)?;
    require!(
        rows.expected.is_empty() && rows.seen.len() == boxes.as_object().ok_or("no boxes")?.len(),
        "missing named Paint layer"
    );
    Ok(
        json!({"schemaVersion":1,"extractor":{"name":"flutter-layer","version":"1"},
"documentStyle":{"rootFontSize":{"value":modes["fontSize"],"unit":"px"},"colorScheme":modes["brightness"]},
"files":[{"path":"facts.jsonl","language":"json","sha256":format!("{:x}",Sha256::digest(text))}],
"components":[{"id":"facts.jsonl#scene","name":"scene","location":root["location"],"root":root}]}),
    )
}
