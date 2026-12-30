use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
// The recipe assigns a program index on the first visit to each image.
// Keep insertion order separately because serde_json sorts object keys.
const ORDER: &str = "\0input-order";
pub(super) fn put(inputs: &mut V, key: &str, value: V) {
    if inputs.get(key).is_none() {
        if inputs.get(ORDER).is_none() {
            inputs[ORDER] = json!([]);
        }
        if let Some(keys) = inputs[ORDER].as_array_mut() {
            keys.push(json!(key));
        }
    }
    inputs[key] = value;
}

fn nothing(v: &V) -> bool {
    defaulted(v) || kind(bare(v)) == "nil_literal_expr"
}
fn numbers(v: &V) -> Option<Vec<V>> {
    if let Some(a) = v.as_array() {
        return Some(a.clone());
    }
    let parts: Vec<_> = ["x", "y", "width", "height"]
        .iter()
        .filter_map(|k| v.get(*k).cloned())
        .collect();
    (!parts.is_empty()).then_some(parts)
}
fn both(first: &V, second: &V) -> V {
    let values = |v: &V| [0, 1, 2, 3, 4, 5].map(|i: usize| v[i].as_f64().unwrap_or(f64::NAN));
    let [a, b, c, d, x, y] = values(first);
    let [e, f, g, h, i, j] = values(second);
    json!([
        a * e + b * g,
        a * f + b * h,
        c * e + d * g,
        c * f + d * h,
        x * e + y * g + i,
        x * f + y * h + j
    ])
}
impl Program<'_> {
    fn filter(&self, key: &V, mut inputs: V) -> Read {
        if !list(&self.rules["filters"]).contains(key) {
            return Err(gap(format!("{} is not a filter of the system", text(key))));
        }
        if inputs.get("filter").is_none() {
            inputs["filter"] = key.clone()
        }
        Ok(inputs)
    }
    fn inputs(&self, node: &V, mut inputs: V) -> Read {
        if nothing(node) {
            return Ok(inputs);
        }
        let v = bare(node);
        if kind(v) != "dictionary_expr" {
            return Err(at(
                "the inputs of a filter are made when the app runs",
                &self.place(v),
            ));
        }
        for item in list(&v["elements"]) {
            let pair = &item["elements"];
            let key = self.value(&pair[0])?;
            put(&mut inputs, text(&key), self.value(&pair[1])?);
        }
        Ok(inputs)
    }
    pub(super) fn image_value(&self, node: &V, c: &Call) -> Option<Read> {
        let key = c.symbol;
        if let Some(maker) = self.rules["makers"].get(key) {
            return Some(self.filter(maker, json!({})));
        }
        for table in ["keys", "colors"] {
            if let Some(v) = self.rules[table].get(key) {
                return Some(Ok(v.clone()));
            }
        }
        match key {
            "s:So7CGPointV12CoreGraphicsE4zeroABvpZ" => return Some(Ok(json!({"x":0,"y":0}))),
            "s:So6CGRectV12CoreGraphicsE4zeroABvpZ" => {
                return Some(Ok(json!({"x":0,"y":0,"width":0,"height":0})));
            }
            _ => {}
        }
        for group in list(&self.rules["open"]) {
            if list(&group["usrs"]).iter().any(|k| k == key) {
                return Some(Err(at(text(&group["reason"]), &self.place(node))));
            }
        }
        match self.role(key) {
            "undefined" | "picture" | "set" => None,
            role => Some(self.image_call(c, role)),
        }
    }
    fn image_call(&self, c: &Call, role: &str) -> Read {
        let rule = self.rule(c.symbol);
        let arg = |i| self.value(c.arg(i));
        let receiver = || self.value(c.on);
        let error = |reason: &str, v: &V| at(reason, &self.place(bare(v)));
        match role {
            "pictureImage" => {
                let rep = Call::new(bare(c.on));
                if self.role(rep.symbol) != "picture" {
                    return Err(error(
                        "the representation is made elsewhere in the app",
                        c.on,
                    ));
                }
                self.value(rep.arg(0))
            }
            "file" => {
                if !nothing(c.arg(1)) {
                    return Err(error("the options of a picture are not read", c.arg(1)));
                }
                Ok(json!({"file":arg(0)?}))
            }
            "named" => self.filter(&arg(0)?, self.inputs(c.arg(1), json!({}))?),
            "applied" => {
                let name = arg(0)?;
                let mut inputs = json!({});
                put(&mut inputs, "inputImage", receiver()?);
                let inputs = self.inputs(c.arg(1), inputs)?;
                Ok(json!({"output": self.filter(&name, inputs)?}))
            }
            "output" | "extent" => Ok(json!({(role):receiver()?})),
            "step" => {
                let mut inputs = json!({});
                // Method calls supply their receiver before their arguments.
                let mut fields: Vec<_> = rule["inputs"].as_object().into_iter().flatten().collect();
                fields.sort_by_key(|(_, from)| (from != &"self", from.as_u64()));
                for (key, from) in fields {
                    let value = if from == "self" {
                        receiver()?
                    } else if let Some(i) = from.as_u64() {
                        arg(i as usize)?
                    } else {
                        from.clone()
                    };
                    put(&mut inputs, key, value);
                }
                Ok(json!({"output":self.filter(&rule["filter"],inputs)?}))
            }
            "numbers" | "color" | "transform" => {
                let mut parts = vec![];
                for i in 0..c.args.len() {
                    let v = arg(i)?;
                    if role == "numbers"
                        && let Some(a) = numbers(&v)
                    {
                        parts.extend(a)
                    } else {
                        parts.push(v)
                    }
                }
                if role == "color" && parts.len() == 3 {
                    parts.push(json!(1))
                }
                if role != "transform" {
                    return Ok(V::Array(parts));
                }
                let a = V::Array(parts);
                let matrix = match text(&rule["from"]) {
                    "identity" => json!([1, 0, 0, 1, 0, 0]),
                    "members" => a,
                    "given" => a[0].clone(),
                    "scale" => json!([a[0], 0, 0, a[1], 0, 0]),
                    "translation" => json!([1, 0, 0, 1, a[0], a[1]]),
                    "rotation" => {
                        let (s, c) = a[0].as_f64().unwrap_or(f64::NAN).sin_cos();
                        json!([c, s, -s, c, 0, 0])
                    }
                    _ => return Err(gap("unknown transform")),
                };
                Ok(if rule["before"] == "self" {
                    both(&matrix, &receiver()?)
                } else if rule["after"] == "self" {
                    both(&receiver()?, &matrix)
                } else {
                    matrix
                })
            }
            "number" => {
                let v = arg(0)?;
                Ok(if let Some(b) = v.as_bool() {
                    json!(u8::from(b))
                } else if let Some(s) = v.as_str() {
                    json!(s.parse::<f64>().ok())
                } else {
                    v
                })
            }
            "resource" => {
                if usr(bare(c.on)) != MAIN {
                    return Err(error("the bundle of a picture is not the app's own", c.on));
                }
                let mut out = json!({"bundle":"default"});
                if !nothing(c.arg(0)) {
                    out["name"] = arg(0)?
                }
                if !nothing(c.arg(1))
                    && let Some(ext) = arg(1)?.as_str().filter(|s| !s.is_empty())
                {
                    out["name"] = json!(format!("{}.{ext}", text(&out["name"])))
                }
                Ok(out)
            }
            "path" => Ok(json!({"path":arg(0)?})),
            "data" => arg(0),
            "utf8" | "encoded" => {
                let value = receiver()?;
                let s = text(&value);
                let encoding = if role == "utf8" {
                    "utf8"
                } else {
                    text(&rule["encodings"][usr(bare(c.arg(0)))])
                };
                let data = match encoding {
                    "utf8" => STANDARD.encode(s),
                    "latin1" if s.chars().all(|c| u32::from(c) <= 255) => {
                        STANDARD.encode(s.chars().map(|c| c as u8).collect::<Vec<_>>())
                    }
                    _ => return Err(error("the encoding of a text is not read", c.arg(0))),
                };
                Ok(json!({"$bytes":data}))
            }
            _ => Err(gap("unknown Core Image role")),
        }
    }
}
fn image(v: &V) -> bool {
    v["output"].get("filter").is_some() || v.get("file").is_some()
}
#[derive(Default)]
struct Recipe(Vec<V>);
impl Recipe {
    fn image(&mut self, v: &V) -> Read {
        if let Some(file) = v.get("file") {
            let mut f = file.clone();
            f["kind"] = json!("image");
            return Ok(f);
        }
        let filter = &v["output"];
        let mut inputs = json!({});
        for key in list(&filter[ORDER]).iter().filter_map(V::as_str) {
            inputs[key] = self.input(key, &filter[key])?;
        }
        for (key, value) in filter.as_object().into_iter().flatten() {
            if key != "filter" && key != ORDER && inputs.get(key).is_none() {
                inputs[key] = self.input(key, value)?;
            }
        }
        let program = json!({"function":filter["filter"],"inputs":inputs});
        let i = self
            .0
            .iter()
            .position(|p| p == &program)
            .unwrap_or_else(|| {
                self.0.push(program);
                self.0.len() - 1
            });
        Ok(json!({"kind":"result","program":i}))
    }
    fn input(&mut self, key: &str, v: &V) -> Read {
        if image(v) {
            return self.image(v);
        }
        if image(&v["extent"]) {
            return Ok(json!({"kind":"extent","of":self.image(&v["extent"])?}));
        }
        if let Some(data) = v.get("$bytes") {
            return Ok(json!({"kind":"data","base64":data}));
        }
        if v.is_string() {
            return Ok(json!({"kind":"text","text":v}));
        }
        if v.is_boolean() || v.is_number() {
            let n = v
                .as_bool()
                .map_or_else(|| v.clone(), |b| json!(u8::from(b)));
            return Ok(json!({"kind":"float","values":[n]}));
        }
        if let Some(values) = numbers(v).filter(|a| a.iter().all(V::is_number)) {
            return Ok(json!({"kind":"floatArray","values":values}));
        }
        Err(gap(format!(
            "the value of {key} is not one that a filter takes"
        )))
    }
}
pub(super) fn programs(v: V) -> Read {
    if !image(&v) {
        return Err(gap("the picture of a representation is not known"));
    }
    let mut recipe = Recipe::default();
    let whole = if v.get("file").is_some() {
        json!({"output":{"filter":"CICrop","inputImage":v,"inputRectangle":{"extent":v}}})
    } else {
        v
    };
    recipe.image(&whole)?;
    Ok(V::Array(recipe.0))
}
