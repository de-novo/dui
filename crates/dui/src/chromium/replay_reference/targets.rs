//! Use browser box models, focus and native input to check the app's own events.
use super::{Browser, Reference, Result, Value, client, executable, json};
use std::collections::BTreeMap;

fn by_id<'a>(root: &'a Value, id: &str) -> Option<&'a Value> {
    if root["attributes"].as_array().is_some_and(|a| {
        a.as_chunks::<2>()
            .0
            .iter()
            .any(|[name, value]| name == "id" && value == id)
    }) {
        return Some(root);
    }
    root["children"]
        .as_array()?
        .iter()
        .find_map(|c| by_id(c, id))
}

impl Reference<'_> {
    fn center(&mut self, node: &Value) -> Result<(i32, i32)> {
        let model = self.call(
            "DOM.getBoxModel",
            json!({"backendNodeId":node["backendNodeId"]}),
        )?;
        let center = |off: usize| -> Result<i32> {
            let n = |i: usize| {
                model["model"]["border"][i]
                    .as_f64()
                    .ok_or("missing browser coordinate")
            };
            Ok(n(off)?.midpoint(n(off + 4)?).floor() as i32)
        };
        Ok((center(0)?, center(1)?))
    }
    fn hit(&mut self, node: &Value, width: i32, height: i32) -> Result<bool> {
        let (x, y) = self.center(node)?;
        if x < 0 || y < 0 || x >= width || y >= height {
            return Ok(false);
        }
        let hit = self.call(
            "DOM.getNodeForLocation",
            json!({"x":x,"y":y,"includeUserAgentShadowDOM":false}),
        )?;
        Ok(hit["backendNodeId"] == node["backendNodeId"])
    }
}

#[test]
#[ignore = "requires opt-in native browser targeting"]
fn native_targets() -> Result<()> {
    let fixture = client("targets")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/targets-expected.json"
    ))?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), 0)?;
    let mut outcomes = BTreeMap::new();
    for (width, height) in [(390, 844), (1440, 920)] {
        let mut page = Reference::open(&mut browser, &fixture, width, height)?;
        let tree = page.call("DOM.getDocument", json!({"depth":-1,"pierce":true}))?;
        let node = |id: &str| by_id(&tree["root"], id).ok_or("missing target");
        let mut focused = Vec::new();
        let mut hit = Vec::new();
        let ids = [
            "blocked", "idle", "veiled", "through", "under", "cut", "off",
        ];
        for id in ids {
            if page.hit(node(id)?, width as i32, height as i32)? {
                hit.push(id);
            }
        }
        for id in ids {
            let target = node(id)?;
            let _focus = page.call(
                "DOM.focus",
                json!({"backendNodeId":target["backendNodeId"]}),
            );
            if page
                .browser
                .evaluate(&page.session, "document.activeElement.id")?
                == id
            {
                focused.push(id);
            }
        }
        page.click("main > button:first-child", 0)?;
        page.click("main > button:nth-child(3)", 0)?;
        let root = &node("panel")?["shadowRoots"][0];
        let shadow = by_id(root, "inside").ok_or("shadow button")?;
        let (x, y) = page.center(shadow)?;
        page.press(x.into(), y.into(), 0)?;
        page.click("#slotted", 0)?;
        let frame = &node("child")?["contentDocument"];
        let inner = by_id(frame, "inside").ok_or("frame button")?;
        let (x, y) = page.center(inner)?;
        page.press(x.into(), y.into(), 0)?;
        let actual = json!({"text":page.text("result")?,"events":page.text("events")?,"focus":focused,"hit":hit});
        eprintln!("{width}x{height} {actual}");
        outcomes.insert(width, actual);
    }
    for (width, actual) in outcomes {
        for field in ["text", "events", "focus"] {
            assert_eq!(actual[field], expected[field]);
        }
        assert_eq!(actual["hit"], expected["hit"][width.to_string()]);
    }
    Ok(())
}
