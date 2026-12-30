use serde_json::{Value as V, json};

// Flutter's cubic time error bound times the maximum slope and 25-pixel slide.
const TOLERANCE: f64 = 0.001 * (1.0 - 0.166666) * ((0.82 - 0.4) / (0.208333 - 0.166666)) * 25.0;

pub fn rows(taken: &V, mut convert: impl FnMut(&V) -> Result<V, String>) -> Result<V, String> {
    let mut rows = Vec::new();
    let width = taken["width"].as_f64().ok_or("missing route width")?;
    let step = taken["stepMs"].as_u64().ok_or("missing route stepMs")?;
    for name in ["plain", "timed"] {
        let mut route = json!({"type":"MaterialPageRoute"});
        if name == "timed" {
            route["arguments"] = json!({"transitionDuration":600,"reverseTransitionDuration":200})
        }
        for page in ["top", "below"] {
            let top = page == "top";
            let mut fact = if top {
                route.clone()
            } else {
                json!({"type":"MaterialPageRoute","next":route})
            };
            fact["side"] = json!(if top { "pushed" } else { "below" });
            fact["motion"] = json!("route");
            fact["targetPlatform"] = json!("android");
            for way in ["push", "pop"] {
                let mut at = vec![];
                let frames = taken[name][way]
                    .as_array()
                    .ok_or_else(|| format!("{name} {way}: no frames"))?;
                for (index, frame) in frames.iter().enumerate() {
                    let sample = frame
                        .get(page)
                        .filter(|sample| sample.is_object())
                        .ok_or_else(|| format!("{name} {way} frame {index}: no {page} page"))?;
                    if sample["x"].is_null() {
                        continue;
                    }
                    let x = sample["x"].as_f64().ok_or("invalid route position")? / width * 100.0;
                    let x = if x.fract() == 0.0 {
                        json!(x as i64)
                    } else {
                        json!(x)
                    };
                    at.push(json!([index as u64*step,{"matrix":[1,0,0,1,x,0],"opacity":sample["opacity"]}]));
                }
                let title = if top { "page" } else { "page below" };
                let label = format!("the {title} of a {name} Material route on a {way}");
                let result = convert(&fact)?;
                if let Some(error) = result["unresolved"].get(0) {
                    return Err(format!(
                        "{label}: {}",
                        error["reason"].as_str().unwrap_or("undefined")
                    ));
                }
                let phase = if top == (way == "push") {
                    "enter"
                } else {
                    "exit"
                };
                rows.push(json!({"name":label,"platform":"Flutter","phase":phase,"facts":[fact],"tolerance":TOLERANCE,"animations":result["animations"],"at":at}));
            }
        }
    }
    Ok(V::Array(rows))
}
