use super::*;
fn geometry(key: &str) -> Option<&str> {
    let key = key.strip_prefix("s:So")?;
    let rest = ["7CGPointV", "6CGSizeV", "8CGVectorV", "6CGRectV"]
        .into_iter()
        .find_map(|s| key.strip_prefix(s))?;
    Some(rest.strip_prefix("12CoreGraphicsE").unwrap_or(rest))
}
fn color(key: &str) -> bool {
    key.starts_with("s:7SwiftUI5ColorV")
        && !key
            .as_bytes()
            .windows(2)
            .any(|p| p[0] == b'E' && p[1].is_ascii_digit())
}
fn number(key: &str) -> bool {
    key.ends_with("fc")
        && ["s:Sd", "s:Sf", "s:Si", "s:14CoreFoundation7CGFloatV"]
            .iter()
            .any(|s| key.starts_with(s))
}
impl Program<'_> {
    pub(super) fn value(&self, node: &V) -> Read {
        let node = bare(node);
        let place = self.place(node);
        for key in [place.as_str(), usr(node)] {
            if !key.is_empty()
                && key != "undefined"
                && let Some(v) = self.given["values"].get(key)
            {
                return Ok(v.clone());
            }
        }
        let c = Call::new(node);
        if let Some(result) = if self.image {
            self.image_value(node, &c)
        } else {
            self.shader_value(node, &c)
        } {
            return result;
        }
        let computed = || {
            at(
                format!("the value at {place} is computed when the app runs"),
                &place,
            )
        };
        match kind(node) {
            "integer_literal_expr" | "float_literal_expr" => {
                let num = &node["value"];
                let x = num
                    .as_f64()
                    .or_else(|| text(num).parse().ok())
                    .ok_or_else(computed)?;
                Ok(json!(if node["negative"] == true { -x } else { x }))
            }
            "boolean_literal_expr" => Ok(json!(node["value"] == true || node["value"] == "true")),
            "string_literal_expr" => Ok(node["value"].clone()),
            "array_expr" => list(&node["elements"])
                .iter()
                .map(|v| self.value(v))
                .collect(),
            "call_expr" => {
                if number(c.symbol)
                    && c.args.len() == 1
                    && let Some(n) = self.value(c.arg(0))?.as_f64()
                {
                    return Ok(json!(if c.symbol.starts_with("s:Sf") {
                        f64::from(n as f32)
                    } else {
                        n
                    }));
                }
                if geometry(c.symbol).is_some_and(|s| {
                    s.starts_with(|ch: char| ch.is_ascii_digit()) && s.ends_with("fc")
                }) {
                    let mut out = json!({});
                    for a in c.args {
                        let label = a["label"].as_str().unwrap_or("");
                        match label {
                            "x" | "y" | "dx" | "dy" | "width" | "height" => {
                                out[label] = self.value(&a["expr"])?
                            }
                            "origin" | "size" => {
                                let part = self.value(&a["expr"])?;
                                for key in if label == "origin" {
                                    ["x", "y"]
                                } else {
                                    ["width", "height"]
                                } {
                                    out[key] = part.get(key).cloned().unwrap_or(json!(0))
                                }
                            }
                            _ => {
                                return Err(gap(format!(
                                    "the argument {label} of a structure is not read"
                                )));
                            }
                        }
                    }
                    return Ok(out);
                }
                if color(c.symbol) {
                    return self.color(node, &c);
                }
                Err(computed())
            }
            "dot_syntax_call_expr" => self.reference(bare(&node["fn"]), &place),
            "member_ref_expr" | "declref_expr" => self.reference(node, &place),
            _ => Err(computed()),
        }
    }
    fn color(&self, node: &V, c: &Call) -> Read {
        let name = text(&bare(&bare(&node["fn"])["fn"])["decl"]["base_name"]);
        let mut labels = String::new();
        let mut args = json!({});
        for a in c.args {
            let label = a["label"].as_str().unwrap_or("");
            labels.push_str(if label.is_empty() { "_" } else { label });
            labels.push(':');
            if !defaulted(&a["expr"]) {
                let key = if !label.is_empty() {
                    label
                } else if name == "init" {
                    "colorSpace"
                } else {
                    name
                };
                args[key] = json!({"value":self.value(&a["expr"])?});
            }
        }
        if name != "init" {
            args["self"] = json!({"value":self.value(c.on)?})
        }
        Ok(json!({"api":format!("SwiftUICore.Color.{name}({labels})"),"args":args}))
    }
    fn reference(&self, node: &V, place: &str) -> Read {
        let key = usr(node);
        if key.is_empty() {
            return self.local(node, place);
        }
        if geometry(key).is_some_and(|s| s.starts_with("4zero") && s.ends_with("vpZ")) {
            return Ok(json!({"x":0,"y":0,"dx":0,"dy":0,"width":0,"height":0}));
        }
        let base = text(&node["decl"]["base_name"]);
        if key.starts_with("s:7SwiftUI5ColorV13RGBColorSpaceO") {
            return Ok(json!({"api":format!("SwiftUICore.Color.RGBColorSpace.{base}")}));
        }
        if color(key) && key.ends_with("vpZ") {
            return Ok(json!({"api":format!("SwiftUICore.Color.{base}")}));
        }
        let var = self.declared.get(key).ok_or_else(|| {
            at(
                format!("the value at {place} is one of the running app"),
                place,
            )
        })?;
        let init = self
            .initial(var)
            .ok_or_else(|| at(format!("{} is state of the app", name(var)), key))?;
        let value = self.value(init)?;
        if self.image && value.get("filter").is_some() && self.shared(key) {
            return Err(at(
                format!("{} is an object that the app keeps and changes", name(var)),
                key,
            ));
        }
        Ok(value)
    }
}
