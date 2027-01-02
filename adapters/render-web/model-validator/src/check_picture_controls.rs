//! Run after the web build. Plain validator tests never require dist or Node.
use serde_json::{Value, json};
use std::{path::Path, process::Command};

fn inputs() -> Value {
    json!({
        "first": ["input", "text"],
        "change": {"borderWidth":"0px"},
        "lookups": [
            ["input","text"], ["input","search"], ["input",""], ["input","constructor"],
            ["input","__proto__"], ["constructor","radio"], ["button","radio"],
            ["input","checkbox"], ["input","range"], ["progress","text"]
        ],
        "element": ["input", {"marginStart":"7px","display":"grid"}, [], {"type":"radio"}],
        "invalid": ["button", {"zBad":1,"aBad":2}]
    })
}

fn expected() -> Value {
    let field = json!({
        "borderWidth":"2px","borderStyle":"inset","borderColor":"#767676",
        "paddingTop":"1px","paddingEnd":"2px","paddingBottom":"1px","paddingStart":"2px",
        "background":"#ffffff"
    });
    let styles = json!([
        field,field,field,field,field,{},
        {"borderWidth":"2px","borderStyle":"outset","borderColor":"#767676",
         "paddingTop":"1px","paddingEnd":"6px","paddingBottom":"1px","paddingStart":"6px",
         "boxSizing":"border-box","textAlign":"center"},
        {"marginTop":"3px","marginEnd":"3px","marginBottom":"3px","marginStart":"4px","boxSizing":"border-box"},
        {"marginTop":"2px","marginEnd":"2px","marginBottom":"2px","marginStart":"2px"},
        {"boxSizing":"border-box","verticalAlign":"-0.2em"}
    ]);
    let margin = |side: &str, n: u8| {
        json!({
            "property":side,"value":{"kind":"length","value":n,"unit":"px"},"userAgent":true
        })
    };
    let node = json!({
        "id":"","tag":"input","props":{"type":"radio"},
        "style":[
            margin("marginTop",3),margin("marginEnd",3),margin("marginBottom",0),margin("marginStart",5),
            {"property":"boxSizing","value":{"kind":"keyword","value":"border-box"},"userAgent":true},
            {"property":"display","value":{"kind":"keyword","value":"grid"}},
            {"property":"marginStart","value":{"kind":"length","value":7,"unit":"px"}}
        ],
        "children":[]
    });
    json!([styles, node, "the model has no property zBad"])
}

fn compare(actual: &[u8]) -> Result<(), String> {
    let expected = expected().to_string();
    if actual == expected.as_bytes() {
        return Ok(());
    }
    let at = actual
        .iter()
        .zip(expected.as_bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(actual.len().min(expected.len()));
    Err(format!(
        "picture control output differs at byte {at} (expected {} bytes, received {})",
        expected.len(),
        actual.len()
    ))
}

pub(super) fn check(root: &Path) -> Result<(), String> {
    let output = Command::new("node")
        .current_dir(root)
        .arg("dist/picture-control-host.js")
        .arg(inputs().to_string())
        .output()
        .map_err(|e| format!("start picture control host: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "picture control host failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    compare(&output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_radio_margins_and_reordered_declarations() {
        let mut reply = expected();
        assert!(compare(reply.to_string().as_bytes()).is_ok());
        reply[1]["style"][3]["value"]["value"] = json!(4);
        assert!(compare(reply.to_string().as_bytes()).is_err());
        let mut reordered = expected();
        reordered[1]["style"]
            .as_array_mut()
            .expect("declarations")
            .swap(0, 1);
        assert!(compare(reordered.to_string().as_bytes()).is_err());
    }
}
