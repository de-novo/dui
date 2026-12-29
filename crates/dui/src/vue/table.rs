//! Convert the source table into the same ordered header, row template and
//! pagination facts as the other Vue template nodes.
use super::expressions::{Context, literal};
use serde_json::{Value, json};

pub(super) fn element(
    id: String,
    tag: &str,
    props: Value,
    children: Vec<Value>,
    location: &Value,
) -> Value {
    json!({"id":id,"kind":"element","tag":tag,"props":props,"style":[],"unresolvedStyle":[],"children":children,"location":location})
}

pub(super) fn model(
    mut id: impl FnMut() -> String,
    ctx: &Context,
    location: &Value,
    props: &Value,
    columns: &[Value],
    size: Option<usize>,
) -> Value {
    let mut source = props["data"].clone();
    let mut page = None;
    if props.get("serverPagination").is_none()
        && source["kind"] == "slot"
        && let Some(size) = size.filter(|n| *n > 0)
        && let Some(slot) = source["slot"].as_str().and_then(|k| ctx.slots.get(k))
        && slot["initial"]["kind"] == "literal"
        && let Some(rows) = slot["initial"]["value"].as_array()
    {
        source = literal(json!(&rows[..size.min(rows.len())]));
        page = Some((size, rows.len().div_ceil(size).max(1)));
    }
    let list = id();
    let mut cells = |header: bool| {
        columns
            .iter()
            .map(|column| {
                let cell = id();
                let child = if !header && column["actionName"].is_string() {
                    Some(element(
                        id(),
                        "button",
                        json!({"aria-label":literal(column["actionName"].clone())}),
                        vec![],
                        location,
                    ))
                } else if let Some(key) = column["accessorKey"].as_str().filter(|s| !s.is_empty()) {
                    let item = json!({"kind":"item","list":list,"path":[key]});
                    let expr = if header {
                        literal(column["header"].clone())
                    } else if let Some(labels) = column.get("labels") {
                        json!({"kind":"index","object":literal(labels.clone()),"key":item})
                    } else {
                        item
                    };
                    Some(json!({"id":id(),"kind":"text","parts":[expr],"location":location}))
                } else if column["id"] == "select" {
                    Some(element(
                        id(),
                        "input",
                        json!({"type":literal("checkbox")}),
                        vec![],
                        location,
                    ))
                } else {
                    None
                };
                element(
                    cell,
                    if header { "th" } else { "td" },
                    json!({}),
                    child.into_iter().collect(),
                    location,
                )
            })
            .collect::<Vec<_>>()
    };
    let headers = cells(true);
    let fields = cells(false);
    let row = element(id(), "tr", json!({}), fields, location);
    let table = id();
    let head = id();
    let titles = element(id(), "tr", json!({}), headers, location);
    let header = element(head, "thead", json!({}), vec![titles], location);
    let list = json!({"id":list,"kind":"list","source":source,"item":"row","itemType":{"kind":"unknown","text":"table row"},"children":[row],"location":location});
    let body = element(id(), "tbody", json!({}), vec![list], location);
    let mut children = vec![element(
        table,
        "table",
        json!({}),
        vec![header, body],
        location,
    )];
    if let Some((size, pages)) = page {
        let nav = id();
        let label = literal(format!("Rows per page {size} · Page 1 of {pages}"));
        let text = json!({"id":id(),"kind":"text","parts":[label],"location":location});
        children.push(element(nav, "nav", json!({}), vec![text], location));
    }
    json!({"id":id(),"kind":"fragment","children":children,"location":location})
}
