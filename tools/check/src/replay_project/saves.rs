//! Join saved client revisions to the completed frame and the numbered
//! model returned by the same local viewer. Poll arrival time does not
//! stand in for the time the viewer reports painting that revision.
use super::{Path, Result, Value, digest, json, list, read, screen};

fn field(obj: &Value, key: &str) -> Result<u64> {
    obj[key]
        .as_u64()
        .ok_or_else(|| format!("missing save field {key}").into())
}

fn live(status: &Value) -> Result<&Value> {
    let mut screens = list(&status["live"], "live status")?
        .iter()
        .filter(|s| s["screen"] == "route:/");
    let screen = screens.next().ok_or("no live catalog")?;
    if screens.next().is_some() {
        return Err("ambiguous live catalog".into());
    }
    Ok(screen)
}

fn verify(state: &Value, number: u64, when: u64, [w, h]: [u32; 2]) -> Result {
    let current = live(state)?;
    if current["condition"] != "current"
        || !current["reason"].is_null()
        || current["number"] != number
        || current["painted"] != number
        || current["paintedAtMs"].as_f64() != Some(when as f64)
        || state["renderer"] != "gpui"
        || state["ready"] != true
        || state["painted"] != 1
        || state["blank"] != 0
        || state["viewport"][0].as_f64() != Some(w.into())
        || state["viewport"][1].as_f64() != Some(h.into())
    {
        return Err("numbered picture has no matching, current paint".into());
    }
    Ok(())
}

fn sample(dir: &Path, number: u64, when: u64, size: [u32; 2], label: &str) -> Result<Value> {
    let path = dir.join(format!("model-{number}.json"));
    let state_path = dir.join(format!("state-{number}.json"));
    let status = read(&state_path)?;
    verify(&status, number, when, size)?;
    if screen::catalog_result(&read(&path)?["model"])? != label {
        return Err("saved text differs from the painted model".into());
    }
    Ok(json!({"number":number,"modelSha256":digest(path)?,"stateSha256":digest(state_path)?}))
}

fn statistics(durations: &mut [u64], expected: usize) -> Result<Value> {
    if durations.is_empty() || durations.len() > expected {
        return Err("invalid save sample count".into());
    }
    durations.sort_unstable();
    let n = durations.len();
    let middle = if n.is_multiple_of(2) {
        (durations[n / 2 - 1] as f64 + durations[n / 2] as f64) / 2.
    } else {
        durations[n / 2] as f64
    };
    Ok(
        json!({"saves":expected,"painted":n,"missed":expected-n,"medianMs":middle,
        "p95Ms":durations[(95*n).div_ceil(100)-1]}),
    )
}

pub(super) fn report(root: &Path, size: [u32; 2]) -> Result<Value> {
    let dir = root.join(format!("save-{}", size[0]));
    let receipt = read(dir.join("measurements.json"))?;
    if receipt["viewport"] != json!(size) {
        return Err("unexpected save viewport".into());
    }
    let first = &receipt["initial"];
    let mut prior = field(first, "number")?;
    let mut last = first["paintedAtMs"]
        .as_f64()
        .ok_or("unpainted initial catalog")? as u64;
    let mut proof = vec![sample(&dir, prior, last, size, "Ready")?];
    let mut durations = vec![];
    let updates = list(&receipt["updates"], "updates")?;
    for (i, update) in updates.iter().enumerate() {
        let number = field(update, "number")?;
        let saved = field(update, "savedAtMs")?;
        let shown = field(update, "paintedAtMs")?;
        let delay = field(update, "delayMs")?;
        let label = format!("Catalog revision {}", i + 1);
        if update["label"] != label
            || number <= prior
            || saved < last
            || shown.checked_sub(saved) != Some(delay)
            || delay > 45_000
        {
            return Err("reordered or stale save".into());
        }
        proof.push(sample(&dir, number, shown, size, &label)?);
        durations.push(delay);
        prior = number;
        last = shown;
    }
    let summary = statistics(&mut durations, 5)?;
    Ok(json!({"viewport":size,"updates":updates,"measurements":summary,"proof":proof}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn count_missing_saves_and_use_the_nearest_rank_for_p95() {
        let measured = statistics(&mut [8, 13, 1, 6], 5).expect("samples");
        assert_eq!(
            measured,
            json!({"saves":5,"painted":4,"missed":1,"medianMs":7.0,"p95Ms":13})
        );
        assert!(statistics(&mut [], 5).is_err());
        assert!(statistics(&mut [1, 2], 1).is_err());
    }

    #[test]
    fn a_ready_viewer_can_still_be_showing_the_previous_revision() {
        let mut state = json!({"ready":true,"renderer":"gpui","painted":1,"blank":0,"viewport":[390,844],
            "live":[{"screen":"route:/","condition":"current","number":2,"painted":2,"paintedAtMs":1234}]});
        let check = |s: &Value| verify(s, 2, 1234, [390, 844]);
        check(&state).expect("numbered paint");
        state["live"][0]["painted"] = json!(1);
        assert!(check(&state).is_err());
        state["live"][0]["painted"] = json!(2);
        state["live"][0]["condition"] = json!("loading");
        assert!(check(&state).is_err());
        state["live"][0]["condition"] = json!("current");
        state["blank"] = json!(1);
        assert!(check(&state).is_err());
    }
}
