//! The browser owns the history list, popstate and anchor dispatch. Compare
//! its opaque entry IDs and visible labels without exporting any URLs.
use super::{Browser, Reference, Result, Value, client, executable, fs, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

struct Visit {
    list: Vec<u64>,
    index: usize,
    text: Value,
    loader: String,
    address: url::Url,
}

impl Visit {
    fn observe(page: &mut Reference<'_>) -> Result<Self> {
        let history = page.call("Page.getNavigationHistory", json!({}))?;
        let entries = history["entries"].as_array().ok_or("missing entries")?;
        let index = usize::try_from(history["currentIndex"].as_u64().ok_or("no current entry")?)?;
        let list = entries
            .iter()
            .map(|e| e["id"].as_u64().ok_or("no entry ID"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let entry = entries.get(index).ok_or("invalid index")?;
        let address = url::Url::parse(entry["url"].as_str().ok_or("no address")?)?;
        let tree = page.call("Page.getFrameTree", json!({}))?;
        let frame = &tree["frameTree"]["frame"];
        let loader = frame["loaderId"]
            .as_str()
            .ok_or("no document ID")?
            .to_owned();
        if frame["url"]
            .as_str()
            .and_then(|v| url::Url::parse(v).ok())
            .is_none_or(|url| {
                url.origin() != address.origin()
                    || url.path() != address.path()
                    || url.query() != address.query()
            })
        {
            return Err("frame has not reached its entry".into());
        }
        Ok(Self {
            list,
            index,
            text: page.text("result")?,
            loader,
            address,
        })
    }

    fn wait(page: &mut Reference<'_>, ready: impl Fn(&Self) -> bool) -> Result<Self> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            if let Ok(visit) = Self::observe(page)
                && ready(&visit)
            {
                return Ok(visit);
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        Err("the browser did not reach the requested history entry and label".into())
    }
}

fn observe_path(
    page: &mut Reference<'_>,
    origin: &str,
    actions: &[Value],
    expected: &Value,
) -> Result<Value> {
    page.call("Page.navigate", json!({"url":origin}))?;
    let mut prior = Visit::wait(page, |v| v.text == expected["results"][0])?;
    let offset = prior.index;
    let mut entries = BTreeMap::new();
    entries.insert(prior.list[offset], 1);
    let mut positions = vec![json!([1, 0, prior.list.len() - offset])];
    let mut results = vec![prior.text.clone()];
    for (i, action) in actions.iter().enumerate() {
        let destination = match action["kind"].as_str() {
            Some("click") => {
                page.click(
                    &format!("#{}", action["targetId"].as_str().ok_or("missing target")?),
                    0,
                )?;
                None
            }
            Some("back" | "forward") => {
                let index = if action["kind"] == "back" {
                    prior.index.checked_sub(1)
                } else {
                    prior.index.checked_add(1)
                };
                let id = index
                    .and_then(|j| prior.list.get(j))
                    .ok_or("missing browser entry")?;
                page.call("Page.navigateToHistoryEntry", json!({"entryId":id}))?;
                Some(*id)
            }
            _ => return Err("unexpected history command".into()),
        };
        let current = Visit::wait(page, |v| {
            v.text == expected["results"][i + 1]
                && if let Some(id) = destination {
                    v.list[v.index] == id
                } else {
                    v.index != prior.index || v.address != prior.address
                }
        })?;
        assert_eq!(current.loader, prior.loader);
        let id = current.list[current.index];
        let next = entries.len() + 1;
        let ordinal = entries.entry(id).or_insert(next);
        let visit = current
            .index
            .checked_sub(offset)
            .ok_or("left the fixture")?;
        let flags = (
            current.address.path() != prior.address.path(),
            current.address.query() != prior.address.query(),
            current.address.fragment() != prior.address.fragment(),
        );
        if i == 1 || i == 2 {
            assert_eq!(flags, (false, true, false));
        }
        if i == 3 {
            assert_eq!(flags, (false, false, false));
        }
        if (6..10).contains(&i) {
            assert_eq!(flags, (false, false, true));
        }
        if i == 10 {
            assert_eq!(current.list.len(), prior.list.len());
            assert!(
                !current
                    .list
                    .contains(prior.list.last().ok_or("missing forward item")?)
            );
        }
        positions.push(json!([ordinal, visit, current.list.len() - offset]));
        results.push(current.text.clone());
        prior = current;
    }
    Ok(json!({"positions":positions,"results":results,"text":prior.text}))
}

#[test]
#[ignore = "requires opt-in native session history verification"]
fn native_history() -> Result<()> {
    let client = client("history")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/history-expected.json"
    ))?;
    let plan: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/history.json"
    ))?;
    let actions = plan["states"]["default"]["execution"]["replay"]["steps"]
        .as_array()
        .ok_or("missing actions")?;
    let root = tempfile::tempdir()?;
    let html = client.html.replace(
        "</body>",
        r#"<script type="module" src="./history.js"></script></body>"#,
    );
    fs::write(root.path().join("index.html"), html)?;
    fs::write(root.path().join("history.js"), client.script)?;
    let server = crate::universal_web::start_universal_session(
        root.path(),
        &json!({"host":"static","root":"."}),
    )
    .map_err(|_| "could not serve the compiled history client")?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), server.port())?;
    let origin = format!("http://127.0.0.1:{}/", server.port());
    for (width, height) in [(390, 844), (1440, 920)] {
        let mut page = Reference::attach(&mut browser, width, height)?;
        let observed = observe_path(&mut page, &origin, actions, &expected)?;
        eprintln!("{width}x{height} {observed}");
        for field in ["positions", "results", "text"] {
            assert_eq!(observed[field], expected[field]);
        }
    }
    Ok(())
}
