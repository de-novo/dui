use super::*;
fn bundle(node: &V) -> Read {
    match usr(bare(node)) {
        MAIN => Ok(json!("default")),
        "" | "undefined" => Err(gap("the bundle of a shader library is not a constant")),
        key => Ok(json!(format!("bundle:{key}"))),
    }
}
fn pair(v: &V) -> V {
    let component = |names: [&str; 3]| {
        names
            .into_iter()
            .find_map(|name| v.get(name).filter(|c| !c.is_null()))
    };
    json!([
        component(["x", "dx", "width"]),
        component(["y", "dy", "height"])
    ])
}
fn tried(result: Read, gaps: &mut Vec<V>) -> Option<V> {
    result.map_err(|error| gaps.push(error)).ok()
}
fn hex(v: &V) -> Option<V> {
    let value = v.get("color").or_else(|| v.get("value")).unwrap_or(v);
    let hex = super::super::call("adapters/native-map/rust.mts#color", json!([value]));
    hex.is_string().then_some(hex)
}
impl Program<'_> {
    // Resolve through the same live SDK converter as the native-map proofs. Query the
    // problem in the same batch so it can still identify the returned object.
    fn resolve(&self, value: V) -> (V, V) {
        let fact = json!({"platform":self.given["platform"],"environment":self.given.get("environment").cloned().unwrap_or(json!({})),"value":value});
        let replies = super::super::batch(vec![
            json!(["@sdk.resolve", [[fact]]]),
            json!(["adapters/native-map/inputs.mts#problemOf",[{"$reply":[0,0,"value"]}]]),
        ]);
        (replies[0][0]["value"].clone(), replies[1].clone())
    }
    fn shader_color(&self, v: &V) -> Read {
        let (found, problem) = self.resolve(self.value(v)?);
        hex(&found).ok_or_else(|| {
            at(
                problem
                    .as_str()
                    .unwrap_or("the color of a shader argument is not known"),
                &self.place(bare(v)),
            )
        })
    }
    fn colors(&self, v: &V) -> Read {
        let node = bare(v);
        if kind(node) == "array_expr" {
            return list(&node["elements"])
                .iter()
                .map(|one| self.shader_color(one))
                .collect();
        }
        let (found, _) = self.resolve(self.value(v)?);
        list(&found)
            .iter()
            .map(|one| hex(one).ok_or_else(|| gap("a color of a shader argument is not known")))
            .collect()
    }
    pub(super) fn shader_value(&self, node: &V, c: &Call) -> Option<Read> {
        let rule = self.rule(c.symbol);
        let from = text(&rule["from"]);
        let arg = |i| self.value(c.arg(i));
        Some(match self.role(c.symbol) {
            "library" => match from {
                "default" => Ok(json!("default")),
                "bundle" => bundle(c.arg(0)),
                _ => arg(0).map(|v| json!(format!("{from}:{}", text(&v)))),
            },
            "function" => (|| {
                if from == "arguments" {
                    return Ok(json!({"library":arg(0)?,"name":arg(1)?}));
                }
                let library = if from == "default" {
                    json!("default")
                } else {
                    self.value(&node["base"])?
                };
                Ok(json!({"library":library,"name":self.value(&node["args"]["args"][0]["expr"])?}))
            })(),
            "shader" => (|| {
                let (function, arguments) = if from == "call" {
                    (self.value(c.on)?, arg(0)?)
                } else {
                    (arg(0)?, arg(1)?)
                };
                Ok(json!({"function":function,"arguments":arguments,"dithersColor":false}))
            })(),
            "argument" => self.argument(c, text(&rule["kind"])),
            _ if c.symbol == "s:7SwiftUI5ImageV_6bundleACSS_So8NSBundleCSgtcfc" => (|| {
                Ok(
                    json!({"image":arg(0)?,"bundle":if defaulted(c.arg(1)){json!("default")}else{bundle(c.arg(1))?}}),
                )
            })(),
            _ => return None,
        })
    }
    fn argument(&self, c: &Call, kind: &str) -> Read {
        let v = c.arg(0);
        Ok(match kind {
            "boundingRect" => json!({"kind":kind}),
            "color" => json!({"kind":kind,"color":self.shader_color(v)?}),
            "colorArray" => json!({"kind":kind,"colors":self.colors(v)?}),
            "image" | "data" => {
                let file = self.value(v)?;
                if file.is_string() {
                    json!({"kind":kind,"path":file})
                } else if file["image"].is_string() {
                    let mut out = json!({"kind":kind,"name":file["image"]});
                    if let Some(bundle) = file.get("bundle") {
                        out["bundle"] = bundle.clone()
                    }
                    out
                } else {
                    return Err(at(
                        "the file of a shader argument is not known",
                        &self.place(bare(v)),
                    ));
                }
            }
            "floatArray" => {
                let values = list(&self.value(v)?)
                    .iter()
                    .map(|v| f64::from(v.as_f64().unwrap_or(f64::NAN) as f32))
                    .collect::<Vec<_>>();
                json!({"kind":kind,"values":values})
            }
            _ => {
                let values: V = c
                    .args
                    .iter()
                    .map(|a| self.value(&a["expr"]))
                    .collect::<Read>()?;
                json!({"kind":kind,"values":if values[0].is_object(){pair(&values[0])}else{values}})
            }
        })
    }
    fn effect(&self, effect: &str, c: &Call, programs: &mut Vec<V>, gaps: &mut Vec<V>) {
        let enabled = c.labelled("isEnabled");
        if !defaulted(enabled) && tried(self.value(enabled), gaps) == Some(json!(false)) {
            return;
        }
        let shader = tried(self.value(c.arg(0)), gaps);
        let reach = c.labelled("maxSampleOffset");
        let offset = if reach.is_null() {
            None
        } else {
            tried(self.value(reach), gaps)
        };
        if let Some(shader) = shader {
            let mut program = json!({"effect":effect,"function":shader["function"]["name"],"library":shader["function"]["library"],"arguments":shader["arguments"]});
            if let Some(v) = offset {
                program["maxSampleOffset"] = pair(&v)
            }
            if shader["dithersColor"] == true {
                program["dithersColor"] = json!(true)
            }
            programs.push(program)
        }
    }
    pub(super) fn shader_use(&self, node: &V, inner: &mut HashSet<*const V>) -> Option<V> {
        let c = Call::new(node);
        let mut under = c.on;
        let mut programs = vec![];
        let mut gaps = vec![];
        let mut row = json!({"at":self.place(node)});
        match self.role(c.symbol) {
            "effect" => {
                row["target"] = json!("view");
                let mut chain = vec![];
                let mut current = node;
                loop {
                    let call = Call::new(current);
                    chain.push(call);
                    under = bare(chain.last()?.on);
                    if kind(under) != "call_expr" || self.role(Call::new(under).symbol) != "effect"
                    {
                        break;
                    }
                    inner.insert(under);
                    current = under;
                }
                for call in chain.iter().rev() {
                    self.effect(
                        text(&self.rule(call.symbol)["effect"]),
                        call,
                        &mut programs,
                        &mut gaps,
                    )
                }
            }
            "filter" | "shading" => {
                row["target"] = json!("canvas");
                self.effect(
                    text(&self.rule(c.symbol)["effect"]),
                    &c,
                    &mut programs,
                    &mut gaps,
                );
                let bounds = c.labelled("bounds");
                if !defaulted(bounds)
                    && let Some(b) = tried(self.value(bounds), &mut gaps)
                {
                    row["bounds"] = json!([b["x"], b["y"], b["width"], b["height"]])
                }
            }
            "undefined" => {
                let arg = c.args.iter().find(|a| bare(&a["expr"])["type"] == SHADER)?;
                row["target"] = json!("style");
                if c.symbol != "undefined" {
                    row["into"] = json!(c.symbol)
                }
                let only = Call {
                    args: std::slice::from_ref(arg),
                    ..c
                };
                self.effect("paint", &only, &mut programs, &mut gaps);
                if !c.symbol.starts_with("s:7SwiftUI") {
                    gaps.push(gap(format!(
                        "{} is the app's own and takes the shader",
                        c.symbol
                    )))
                }
            }
            _ => return None,
        }
        if programs.is_empty() && gaps.is_empty() {
            return None;
        }
        if !under.is_null() {
            row["on"] = json!(self.place(under))
        }
        row["programs"] = V::Array(programs);
        row["gaps"] = V::Array(gaps);
        Some(row)
    }
}
