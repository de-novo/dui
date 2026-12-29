use crate::{Fixture, Result, Transport, controls, find};
use Transport::{Cli, Mcp};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub const BUTTON: &str = "section:first-of-type button:first-child";
const MODE: &str = "section:first-of-type button:nth-child(2)";

pub struct Session<'a> {
    fixture: &'a Fixture,
    pub opened: Value,
    pub id: Value,
    cell: Value,
    via: Transport,
    closed: bool,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        if !self.closed
            && let Err(error) = self.close()
        {
            eprintln!("could not close live session: {error}");
        }
    }
}

impl<'a> Session<'a> {
    pub fn open(fixture: &'a Fixture, opening: &Value, via: Transport) -> Result<Self> {
        let opened = fixture.call("live", opening, via, None)?;
        let id = json!(opened["session"].as_str().ok_or("missing session")?);
        Ok(Self {
            fixture,
            opened,
            id,
            cell: opening["cell"].clone(),
            via,
            closed: false,
        })
    }

    pub fn close(&mut self) -> Result {
        self.call(json!({"op":"close"}), self.via, None)?;
        self.closed = true;
        Ok(())
    }

    pub fn call(&self, mut request: Value, via: Transport, reason: Option<&str>) -> Result<Value> {
        request["session"] = self.id.clone();
        if request.get("cell").is_none() {
            request["cell"] = self.cell.clone();
        }
        self.fixture.call("live", &request, via, reason)
    }

    fn current(&self) -> Result<Value> {
        self.call(json!({"op":"inspect"}), Mcp, None)
    }

    pub fn check_edits(&self, opening: &Value, original: &[u8]) -> Result {
        assert_eq!(self.fixture.call("live", opening, Mcp, None)?, self.opened);
        let initial = self.current()?;
        let before = controls(&initial)?;
        let first = find(before, "open", |c| c["value"] == false)?;
        let other = find(before, "open", |c| c["instance"] != first["instance"])?;
        let same = |c: &Value| c["instance"] == first["instance"];
        let mode = find(before, "mode", same)?;
        let metadata = find(before, "metadata", same)?;
        let change = json!({"op":"set","slot":first["slot"],"instance":first["instance"],"value":true,
            "expectedRevision":0,"requestId":"open-menu","expect":{"selector":BUTTON,"text":"Close"}});
        let mut bad = change.clone();
        bad["requestId"] = json!("bad-type");
        bad["value"] = json!("true");
        self.call(bad, Mcp, Some("invalid-value"))?;
        let mut wrong = change.clone();
        wrong["requestId"] = json!("wrong-cell");
        wrong["cell"] = self.cell.clone();
        wrong["cell"]["width"] = json!(1);
        self.call(wrong, Cli, Some("cell-mismatch"))?;
        let mut readonly = change.clone();
        readonly["requestId"] = json!("read-only");
        readonly["slot"] = metadata["slot"].clone();
        self.call(readonly, Cli, Some("read-only"))?;
        assert_eq!(controls(&self.current()?)?, before);

        let one = self.call(change.clone(), Cli, None)?;
        assert_eq!(one["status"], "verified", "{one}");
        assert_eq!(one["observedValue"], true);
        assert_eq!(self.call(change.clone(), Mcp, None)?, one);
        let mut reused = change.clone();
        reused["value"] = json!(false);
        self.call(reused, Cli, Some("request-id-reused"))?;
        let mut stale = change.clone();
        stale["requestId"] = json!("stale");
        self.call(stale, Mcp, Some("stale-revision"))?;
        assert_eq!(
            find(controls(&self.current()?)?, "open", |c| c["slot"]
                == other["slot"]
                && c["instance"] == other["instance"])?,
            other
        );

        let mode_change = json!({
            "op": "set", "slot": mode["slot"], "instance": first["instance"], "value": "edit",
            "expectedRevision": 1, "requestId": "mode",
            "expect": {"selector": MODE, "text": "intentionally wrong"}
        });
        let two = self.call(mode_change, Mcp, None)?;
        assert_eq!(two["observedValue"], "edit");
        let mismatch = self.call(
            json!({"op":"save","expectedRevision":2,"requestId":"save-mismatch"}),
            Mcp,
            None,
        )?;
        for reply in [&two, &mismatch] {
            assert_eq!(reply["status"], "unverified");
            assert_eq!(reply["reason"], "semantic-mismatch");
        }
        for (control, revision, id, selector, text, value, via) in [
            (mode, 2, "reset-mode", MODE, "view", json!("view"), Cli),
            (first, 3, "reset-menu", BUTTON, "Open", json!(false), Mcp),
        ] {
            let request = json!({
                "op": "reset", "slot": control["slot"], "instance": control["instance"],
                "expectedRevision": revision, "requestId": id,
                "expect": {"selector": selector, "text": text}
            });
            let reset = self.call(request, via, None)?;
            assert_eq!(reset["status"], "verified");
            assert_eq!(reset["observedValue"], value);
        }
        assert_eq!(controls(&self.current()?)?, before);
        let mut last = change;
        last["requestId"] = json!("last");
        last["expectedRevision"] = json!(4);
        assert_eq!(self.call(last.clone(), Cli, None)?["status"], "verified");
        let save = json!({"op":"save","expectedRevision":5,"requestId":"save-verified"});
        let saved = self.call(save.clone(), Cli, None)?;
        assert_eq!(saved["status"], "verified");
        assert_ne!(mismatch["imageSha256"], saved["imageSha256"]);
        assert_eq!(
            fs::read(self.fixture.capture.join("report.json"))?,
            original
        );
        assert_eq!(self.call(save, Mcp, None)?, saved);
        self.call(
            json!({"op":"save","requestId":"stale-save","expectedRevision":4}),
            Cli,
            Some("stale-revision"),
        )?;
        self.check_archive(&saved, first)?;
        self.check_resize(&saved, last)
    }

    fn check_archive(&self, saved: &Value, first: &Value) -> Result {
        let output = Path::new(saved["output"].as_str().ok_or("missing output")?);
        let report: Value = serde_json::from_slice(&fs::read(output.join("report.json"))?)?;
        let snapshot: Value = serde_json::from_slice(&fs::read(output.join("snapshot.json"))?)?;
        assert_eq!(snapshot["commit"], self.fixture.commit);
        assert_eq!(snapshot["id"], saved["run"]);
        let history = self.fixture.call("history", &json!({}), Cli, None)?;
        assert!(
            history["snapshots"]
                .as_array()
                .ok_or("missing snapshots")?
                .iter()
                .any(|s| s["id"] == saved["run"] && s["output"] == saved["output"])
        );
        assert!(
            snapshot["worktree"]
                .as_str()
                .is_some_and(|path| !path.is_empty())
        );
        let assertion = &report["cells"][0]["assertion"];
        assert_eq!(assertion["visibleText"], "Close");
        assert_eq!(assertion["observedValue"], true);
        let image = saved["image"].as_str().ok_or("missing image")?;
        let png = fs::read(output.join(image))?;
        check_png(&png, &self.cell["width"], &saved["imageSha256"])?;
        assert!(fs::read_to_string(output.join("graph.json"))?.contains(image));
        let inspected = self.fixture.call(
            "inspect",
            &json!({"directory":output,"selection":saved["cell"]}),
            Cli,
            None,
        )?;
        assert!(
            controls(&inspected)?
                .iter()
                .any(|c| c["slot"] == first["slot"]
                    && c["instance"] == first["instance"]
                    && c["value"] == true)
        );
        Ok(())
    }

    fn check_resize(&self, saved: &Value, mut change: Value) -> Result {
        let width = self.cell["width"].as_u64().ok_or("missing width")? + 13;
        let resize = json!({
            "op": "resize", "width": width, "expectedRevision": saved["revision"],
            "requestId": "resize-after-save"
        });
        let resized = self.call(resize, Cli, None)?;
        let premature_save = json!({
            "op": "save", "requestId": "save-without-state-assertion",
            "expectedRevision": resized["revision"]
        });
        self.call(premature_save, Mcp, Some("no-state-assertion-for-revision"))?;
        change["requestId"] = json!("state-at-new-width");
        change["expectedRevision"] = resized["revision"].clone();
        let edited = self.call(change, Cli, None)?;
        let updated = self.call(
            json!({"op":"save","requestId":"save-new-width","expectedRevision":edited["revision"]}),
            Cli,
            None,
        )?;
        assert_eq!(updated["cell"]["width"], resized["layout"]["width"]);
        let output = Path::new(updated["output"].as_str().ok_or("missing resized output")?);
        let report: Value = serde_json::from_slice(&fs::read(output.join("report.json"))?)?;
        assert_eq!(report["live"]["sourceCell"], self.cell);
        assert_eq!(report["cells"][0]["height"], resized["layout"]["height"]);
        Ok(())
    }
}

fn check_png(png: &[u8], width: &Value, hash: &Value) -> Result {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("missing PNG signature".into());
    }
    let pixels = u32::from_be_bytes(png.get(16..20).ok_or("truncated PNG")?.try_into()?);
    if *width != pixels || *hash != format!("{:x}", Sha256::digest(png)) {
        return Err("capture width or SHA-256 mismatch".into());
    }
    Ok(())
}

#[test]
fn archive_checks_signature_width_and_digest() -> Result {
    let mut png = *b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\x80";
    let hash = json!(format!("{:x}", Sha256::digest(png)));
    check_png(&png, &json!(384), &hash)?;
    assert!(check_png(&png[..19], &json!(384), &hash).is_err());
    assert!(check_png(&png, &json!(385), &hash).is_err());
    assert!(check_png(&png, &json!(384), &json!("wrong")).is_err());
    png[0] = 0;
    assert!(
        check_png(
            &png,
            &json!(384),
            &json!(format!("{:x}", Sha256::digest(png)))
        )
        .is_err()
    );
    Ok(())
}
