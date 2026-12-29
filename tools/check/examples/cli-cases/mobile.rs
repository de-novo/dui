//! The capture, edit and missing-device steps that Android and iOS share.
use super::{Case, Env, Path, Result, Value, array, find, fs, json, path, read};

pub(super) struct Mobile<'a> {
    pub manifest: Value,
    pub source: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub env: Env<'a>,
    pub missing: Env<'a>,
    pub surface: &'a str,
    pub reason: &'a str,
}

/// A missing device captures nothing, so dui exits 5 with an unrenderable reply.
pub(super) fn unrenderable(
    c: &Case,
    env: Env,
    args: &[&str],
    surface: &str,
    reason: &str,
) -> Result<Value> {
    let reply = c.expect(env, args, 5)?.json()?;
    assert_eq!(reply["status"], "unrenderable");
    assert_eq!(reply["surface"], surface);
    assert_eq!(reply["reason"], reason);
    Ok(reply["reason"].clone())
}

/// The changes of the first cell on `route` that has an element-level difference.
pub(super) fn changes<'a>(diff: &'a Value, route: &str) -> Result<&'a [Value]> {
    let cell = array(&find(&diff["screens"], "path", route)["cells"])
        .iter()
        .find(|cell| cell["renderDiff"].is_object())
        .ok_or_else(|| format!("expected renderDiff on {route}: {diff}"))?;
    Ok(array(&cell["renderDiff"]["changes"]))
}

/// Capture two screens, edit the source and find the changed label. Returns the summary and
/// the first checkout cell.
pub(super) fn check(c: &Case, app: &Mobile) -> Result<(Value, Value)> {
    let source = c.site.join(app.source);
    fs::write(&source, app.before)?;
    let manifest = c.manifest(app.manifest.clone())?;
    let outputs = ["out-1", "out-2", "out-missing"].map(|name| c.dir.path().join(name));
    let run = |env: Env, out: &Path, code| {
        c.expect(
            env,
            &["run", path(&c.site), path(&manifest), path(out)],
            code,
        )?
        .json()
    };
    let [first, second, missing] = &outputs;
    run(app.env, first, 0)?;
    let report = read(first.join("report.json"))?;
    assert_eq!(report["coverage"]["verified"], 2);
    let checkout = find(&report["cells"], "path", "/checkout");
    assert!(first.join(super::string(&checkout["image"])).try_exists()?);
    let nodes = &checkout["observation"]["renderTree"];
    let pay = find(nodes, "id", "pay_btn#0");
    assert_eq!(pay["text"], "Pay $29");
    assert_eq!(pay["tag"], "button");

    // Editing the source must invalidate the cached capture.
    fs::write(&source, app.after)?;
    run(app.env, second, 0)?;
    let diff = c
        .expect(app.env, &["diff", path(first), path(second)], 0)?
        .json()?;
    let changed = &diff["summary"]["changed"];
    assert!(changed.as_u64() >= Some(1), "{diff}");
    let changes = changes(&diff, "/checkout")?;
    assert!(
        changes.iter().any(|change| change["id"] == "pay_btn#0"
            && change["beforeText"] == "Pay $29"
            && change["afterText"] == "Pay $39"),
        "{changes:?}"
    );
    let reason = unrenderable(
        c,
        app.missing,
        &["run", path(&c.site), path(&manifest), path(missing)],
        app.surface,
        app.reason,
    )?;
    let summary = json!({
        "status": "ok",
        "verifiedCells": report["coverage"]["verified"],
        "checkoutNodes": array(nodes).len(),
        "diffChangedCells": changed,
        "missingEnvReason": reason,
    });
    Ok((summary, checkout.clone()))
}
