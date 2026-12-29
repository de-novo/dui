use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PROPERTIES: &[&str] = &[
    "display",
    "position",
    "visibility",
    "opacity",
    "color",
    "backgroundColor",
    "backgroundImage",
    "backgroundSize",
    "backgroundPosition",
    "backgroundRepeat",
    "backgroundOrigin",
    "backgroundClip",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "fontStyle",
    "lineHeight",
    "letterSpacing",
    "textAlign",
    "textDecorationLine",
    "textTransform",
    "whiteSpace",
    "borderTopWidth",
    "borderRightWidth",
    "borderBottomWidth",
    "borderLeftWidth",
    "borderTopStyle",
    "borderRightStyle",
    "borderBottomStyle",
    "borderLeftStyle",
    "borderTopColor",
    "borderRightColor",
    "borderBottomColor",
    "borderLeftColor",
    "borderTopLeftRadius",
    "borderTopRightRadius",
    "borderBottomRightRadius",
    "borderBottomLeftRadius",
    "borderRadius",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "marginTop",
    "marginRight",
    "marginBottom",
    "marginLeft",
    "flexDirection",
    "justifyContent",
    "alignItems",
    "rowGap",
    "columnGap",
    "overflowX",
    "overflowY",
    "boxSizing",
    "width",
    "height",
];
// Read one consistent set of live DOM/CSSOM facts. The browser supplies native
// values only. Paths, control records, visibility and normalization are Rust.
pub fn expression() -> String {
    format!(
        r#"(() => {{
        const nodes = Array.from(document.querySelectorAll("*"));
        const ids = new Map(nodes.map((el, i) => [el, i]));
        const keys = {};
        return {{href: location.href, rows: nodes.map(el => {{
            const style = getComputedStyle(el);
            return {{
                tag: el.tagName, parent: ids.get(el.parentElement),
                id: el.id, classes: Array.from(el.classList),
                attributes: Object.fromEntries(Array.from(el.attributes,a=>[a.name,a.value])),
                own: Array.from(el.childNodes,n=>n.nodeType===Node.TEXT_NODE?n.textContent:"").join(""),
                inner: el.textContent, rect: el.getBoundingClientRect().toJSON(),
                values: keys.map(key=>style[key]),
                input: el instanceof HTMLInputElement, area: el instanceof HTMLTextAreaElement,
                select: el instanceof HTMLSelectElement, option: el instanceof HTMLOptionElement,
                value: el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement ? el.value : undefined,
                checked: el instanceof HTMLInputElement ? el.checked : undefined,
                selected: el instanceof HTMLOptionElement ? el.selected : undefined
            }};
        }})}};
    }})()"#,
        json!(PROPERTIES)
    )
}

fn normalize(value: &Value) -> String {
    // ECMAScript whitespace includes BOM but excludes NEXT LINE.
    value
        .as_str()
        .unwrap_or_default()
        .split(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn convert(raw: Value) -> Result<Value> {
    let mut elements: Vec<Value> = Vec::new();
    let mut ordinals = BTreeMap::new();
    for (index, row) in raw["rows"]
        .as_array()
        .ok_or("missing DOM rows")?
        .iter()
        .enumerate()
    {
        let tag = row["tag"]
            .as_str()
            .ok_or("missing element tag")?
            .to_lowercase();
        let parent = row["parent"].as_u64();
        let prefix = if let Some(i) = parent {
            elements
                .get(usize::try_from(i)?)
                .and_then(|el| el["xpath"].as_str())
                .ok_or("invalid DOM parent")?
        } else {
            ""
        };
        let ordinal = ordinals.entry((parent, tag.clone())).or_insert(0usize);
        *ordinal += 1;
        let xpath = format!("{prefix}/{tag}[{ordinal}]");
        let mut computed = json!({});
        for (prop, value) in PROPERTIES
            .iter()
            .zip(row["values"].as_array().ok_or("missing computed style")?)
        {
            if value.is_string() {
                computed[*prop] = value.clone();
            }
        }
        let rect = &row["rect"];
        let rendered = computed["display"] != "none"
            && computed["visibility"] != "hidden"
            && rect["width"].as_f64().is_some_and(|v| v > 0.0)
            && rect["height"].as_f64().is_some_and(|v| v > 0.0);
        let mut el = json!({"tag":tag,"index":index,"xpath":xpath,"classes":row["classes"],"attributes":row["attributes"],
            "rendered":rendered,"computed":computed,"text":{"own":normalize(&row["own"]),"inner":normalize(&row["inner"])},
            "rect":{"x":rect["x"],"y":rect["y"],"width":rect["width"],"height":rect["height"]}});
        if row["id"].as_str().is_some_and(|id| !id.is_empty()) {
            el["id"] = row["id"].clone();
        }
        if row["input"] == true {
            el["control"] = json!({"value":row["value"],"checked":row["checked"].to_string()});
        } else if row["area"] == true || row["select"] == true {
            el["control"] = json!({"value":row["value"]});
        } else if row["option"] == true {
            el["control"] = json!({"selected":row["selected"].to_string()});
        }
        elements.push(el);
    }
    Ok(json!({"href":raw["href"],"elements":elements}))
}

#[derive(Default)]
pub struct Stability {
    previous: Option<Vec<Value>>,
    matches: u8,
}

impl Stability {
    pub fn observe(&mut self, snapshot: &Value) -> Result<bool> {
        let signature = snapshot["elements"]
            .as_array()
            .ok_or("missing elements")?
            .iter()
            .map(|el| json!([el["xpath"], el["rendered"], el["text"]["own"], el["rect"]]))
            .collect();
        self.matches = if self.previous.as_ref() == Some(&signature) {
            self.matches + 1
        } else {
            0
        };
        self.previous = Some(signature);
        Ok(self.matches >= 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_text_controls_and_visibility() -> Result {
        let raw = json!({"href":"http://local/","rows":[
            {"tag":"HTML","values":[]},
            {"tag":"INPUT","parent":0,"own":"\u{feff}a\n b ","values":["block","static","visible"],"rect":{"width":2,"height":3},"input":true,"checked":false,"value":"x"},
            {"tag":"span","parent":0,"values":[]},
            {"tag":"input","parent":0,"values":["block","static","hidden"],"rect":{"width":2,"height":3}},
            {"tag":"OPTION","parent":2,"option":true,"selected":true,"values":[]}
        ]});
        let rows = &convert(raw)?["elements"];
        assert_eq!(rows[1]["text"]["own"], "a b");
        assert_eq!(rows[1]["control"], json!({"checked":"false","value":"x"}));
        assert_eq!(rows[1]["rendered"], true);
        assert_eq!(rows[3]["xpath"], "/html[1]/input[2]");
        assert_eq!(rows[3]["rendered"], false);
        assert_eq!(rows[4]["control"]["selected"], "true");
        assert!(rows[2].get("control").is_none());
        Ok(())
    }

    #[test]
    fn settling_requires_three_matching_readings() -> Result {
        let mut state = Stability::default();
        let mut page = json!({"elements":[{"text":{"own":"a"}}]});
        assert!(!state.observe(&page)?);
        assert!(!state.observe(&page)?);
        page["elements"][0]["text"]["own"] = json!("b");
        assert!(!state.observe(&page)?);
        page["elements"][0]["computed"] = json!({"color":"red"});
        assert!(!state.observe(&page)?);
        assert!(state.observe(&page)?);
        Ok(())
    }
}
