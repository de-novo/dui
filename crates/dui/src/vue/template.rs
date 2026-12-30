//! Project Vue compiler template nodes into ordered source-model nodes.
use super::{
    bindings::{Bindings, page_size},
    compiler::Host,
    expressions::{Context, literal},
    model::{component_id, location, pascal},
    table,
};
use regex::Regex;
use serde_json::{Value, json};
use std::{path::Path, sync::LazyLock};
type Nodes = Result<Vec<Value>, String>;
pub(super) struct Template<'a, 'h> {
    pub lists: &'a Value,
    pub app: &'a Path,
    pub file: &'a str,
    pub text: &'a str,
    pub offset: usize,
    pub host: &'a mut Host<'h>,
    pub ctx: &'a mut Context,
    pub bindings: &'a Bindings,
    pub count: usize,
}
fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn directive<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    list(&node["props"])
        .iter()
        .find(|p| p["type"] == 7 && p["name"] == key)
}
fn content(node: &Value) -> &str {
    node["content"].as_str().unwrap_or_default()
}
static EACH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)^\s*(?:\(([^,)]+)(?:,[^)]+)?\)|([A-Za-z_$][a-zA-Z0-9_$]*))\s+(?:in|of)\s+(.+)$",
    )
    .expect("loop binding")
});

impl Template<'_, '_> {
    fn id(&mut self) -> String {
        self.count += 1;
        format!("{}@{}", self.ctx.id, self.count)
    }
    fn loc(&self, node: &Value) -> Value {
        let start =
            self.offset + node["loc"]["start"]["offset"].as_u64().unwrap_or_default() as usize;
        let end = self.offset
            + node["loc"]["end"]["offset"]
                .as_u64()
                .map_or(start, |v| v as usize);
        location(self.file, self.text, start, end)
    }
    pub fn children(&mut self, parent: &Value) -> Nodes {
        let nodes = super::compiler::children(self.lists, parent);
        let mut out = vec![];
        let mut i = 0;
        while let Some(n) = nodes.get(i) {
            if n["type"] == 1 && directive(n, "if").is_some() {
                let (branch, next) = self.branch(nodes, i)?;
                out.push(branch);
                i = next;
                continue;
            }
            i += 1;
            match n["type"].as_u64() {
                Some(2 | 5) => {
                    let part = if n["type"] == 2 {
                        let text = content(n).split_whitespace().collect::<Vec<_>>().join(" ");
                        if text.is_empty() {
                            continue;
                        }
                        literal(text)
                    } else {
                        self.ctx
                            .expression(self.host, content(&n["content"]), false)?
                    };
                    out.push(
                        json!({"id":self.id(),"kind":"text","parts":[part],"location":self.loc(n)}),
                    );
                }
                Some(1) if n["tag"] == "template" => {
                    if directive(n, "slot").is_none() {
                        out.extend(self.children(n)?);
                    }
                }
                Some(1) if directive(n, "else").is_none() && directive(n, "else-if").is_none() => {
                    out.extend(self.element(n)?)
                }
                _ => {}
            }
        }
        Ok(out)
    }
    fn branch(&mut self, nodes: &[Value], at: usize) -> Result<(Value, usize), String> {
        let current = &nodes[at];
        let condition = directive(current, "if")
            .or_else(|| directive(current, "else-if"))
            .ok_or("missing Vue branch")?;
        let on = self
            .ctx
            .expression(self.host, content(&condition["exp"]), false)?;
        let mut arms = vec![json!({"when":{"truthy":true},"children":self.element(current)?})];
        let mut next = at + 1;
        if let Some(following) = nodes.get(next).filter(|n| n["type"] == 1) {
            if directive(following, "else-if").is_some() {
                let (nested, end) = self.branch(nodes, next)?;
                next = end;
                arms.push(json!({"when":"otherwise","children":[nested]}));
            } else if directive(following, "else").is_some() {
                arms.push(json!({"when":"otherwise","children":self.element(following)?}));
                next += 1;
            }
        }
        Ok((
            json!({"id":self.id(),"kind":"branch","on":on,"arms":arms,"location":self.loc(current)}),
            next,
        ))
    }
    fn attributes(&mut self, node: &Value) -> Result<(Value, String), String> {
        let mut props = json!({});
        let mut classes = vec![];
        let mut columns = String::new();
        for p in list(&node["props"]) {
            let key = p["name"].as_str().unwrap_or_default();
            if p["type"] == 6 {
                let value = content(&p["value"]);
                if key == "class" {
                    if !value.trim().is_empty() {
                        classes.push(literal(value));
                    }
                } else if key != "role" && !key.starts_with("aria-") && !key.starts_with("data-") {
                    props[key] = literal(value);
                }
            } else if p["type"] == 7 {
                let text = content(&p["exp"]);
                if key == "model" {
                    props["modelValue"] = self.ctx.expression(self.host, text, false)?;
                } else if key == "bind" {
                    let name = content(&p["arg"]);
                    if matches!(name, "" | "key" | "style") {
                        continue;
                    }
                    if name == "class" {
                        if !text.trim().is_empty() {
                            classes.push(self.ctx.expression(self.host, text, true)?);
                        }
                        continue;
                    }
                    props[name] = self.ctx.expression(self.host, text, false)?;
                    if name == "columns" {
                        columns = text
                            .trim()
                            .split(['.', '(', '['])
                            .next()
                            .unwrap_or_default()
                            .into();
                    }
                }
            }
        }
        if classes.len() == 1 {
            props["class"] = classes.remove(0);
        } else if !classes.is_empty() {
            props["class"] = json!({"kind":"array","items":classes});
        }
        Ok((props, columns))
    }
    fn element(&mut self, node: &Value) -> Nodes {
        let location = self.loc(node);
        let mut wrapper = None;
        if let Some(each) = directive(node, "for") {
            let parsed = &each["forParseResult"];
            let parts = EACH.captures(content(&each["exp"]));
            let group = |index| {
                parts
                    .as_ref()
                    .and_then(|m| m.get(index))
                    .map(|m| m.as_str().trim())
            };
            let text = parsed["source"]["content"]
                .as_str()
                .or_else(|| group(3))
                .unwrap_or_default();
            let source = self.ctx.expression(self.host, text, false)?;
            let name = content(&parsed["value"]).replace(['(', ')'], "");
            let item = name
                .split(|c: char| c == ',' || c.is_whitespace())
                .find(|s| !s.is_empty())
                .or_else(|| group(1))
                .or_else(|| group(2))
                .unwrap_or("item");
            let id = self.id();
            self.ctx.loops.push((item.into(), id.clone()));
            wrapper = Some(
                json!({"id":id,"kind":"list","source":source,"item":item,"itemType":{"kind":"unknown","text":"v-for item"},"location":location}),
            );
        }
        let tag = node["tag"].as_str().unwrap_or("div");
        if matches!(tag, "slot" | "RouterView" | "router-view") {
            self.ctx.uses_children = true;
            let slot = self.ctx.slot("children", json!({"kind":"node"}));
            if wrapper.is_some() {
                self.ctx.loops.pop();
            }
            return Ok(vec![
                json!({"id":self.id(),"kind":"outlet","slot":slot,"location":location}),
            ]);
        }
        let (props, key) = self.attributes(node)?;
        let children = self.children(node)?;
        let file = self
            .bindings
            .get(tag)
            .or_else(|| self.bindings.get(&pascal(tag)))
            .and_then(|b| b.file.as_deref());
        let component = tag.starts_with(|c: char| c.is_ascii_uppercase()) || tag.contains('-');
        let result = if (tag == "DataTable" || file.is_some_and(|f| f.ends_with("data-table.vue")))
            && props.get("data").is_some()
        {
            let size = if let Some(file) = file {
                page_size(self.app, self.host, file)?
            } else {
                None
            };
            let columns = self
                .bindings
                .get(&key)
                .map(|b| b.columns.as_slice())
                .unwrap_or_default();
            let count = &mut self.count;
            let ctx = &self.ctx;
            table::model(
                || {
                    *count += 1;
                    format!("{}@{count}", ctx.id)
                },
                ctx,
                &location,
                &props,
                columns,
                size,
            )
        } else if component && let Some(target) = file.filter(|p| p.ends_with(".vue")) {
            json!({"id":self.id(),"kind":"instance","component":component_id(target),"props":props,"children":children,"location":location})
        } else {
            let mut element = table::element(self.id(), tag, props, children, &location);
            if component && file.is_none() {
                element["module"] = json!("vue-component");
            }
            element
        };
        if let Some(mut list) = wrapper {
            self.ctx.loops.pop();
            list["children"] = json!([result]);
            return Ok(vec![list]);
        }
        Ok(vec![result])
    }
}
