//! Change the breakpoints of an app and follow the live renderer through `/api/responsive`.
use super::{
    Case, Command, Duration, Path, Result, Value, array, find, fs, json, output, path, png_size,
    string, viewer,
};
use base64::{Engine, engine::general_purpose::STANDARD};

const NOTE: &str = "a note that every size keeps";
const MIN: u64 = 128;
const MAX: u64 = 1024;

/// One open cell.
struct Session {
    api: String,
    origin: String,
    address: Value,
    revision: Value,
    requests: u32,
}
impl Session {
    fn send(&self, origin: Option<&str>, body: &Value) -> Result<(u16, Value)> {
        let mut request = ureq::post(&self.api)
            .config()
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let mut response = request.send(body.to_string())?;
        let reply = response
            .body_mut()
            .with_config()
            .limit(64 << 20)
            .read_to_string()?;
        let reply = serde_json::from_str(&reply).unwrap_or(Value::Null);
        Ok((response.status().as_u16(), reply))
    }
    /// Send one operation of this session. Fields of `data` replace the address.
    fn call(&self, data: &Value) -> Result<Value> {
        let mut body = self.address.clone();
        for (key, value) in data.as_object().ok_or("expected an operation")? {
            body[key] = value.clone();
        }
        let (status, reply) = self.send(Some(&self.origin), &body)?;
        ensure!((200..300).contains(&status), "{body}: {status} {reply}");
        Ok(reply)
    }
    /// An operation on the current revision with a request ID of its own.
    fn request(&mut self, mut data: Value) -> Value {
        self.requests += 1;
        data["requestId"] = json!(format!("00000000-0000-4000-8000-{:012}", self.requests));
        data["expectedRevision"] = self.revision.clone();
        data
    }
    fn change(&mut self, data: Value) -> Result<Value> {
        let request = self.request(data);
        let reply = self.call(&request)?;
        self.revision = reply["revision"].clone();
        Ok(reply)
    }
    fn update(&mut self, data: Value) -> Result<Value> {
        Ok(self.change(data)?["layout"].take())
    }
    fn layout(&self) -> Result<Value> {
        self.call(&json!({"op":"layout"}))
    }
    /// Resize the page or its container. Nothing else about the page may change.
    fn sample(&mut self, initial: &Value, width: u64, container: bool) -> Result<Value> {
        let mut data = json!({"op":"resize","width":width});
        if container {
            data["container"] = initial["containers"][0]["id"].clone();
        }
        let next = self.update(data)?;
        for key in ["path", "height"] {
            assert_eq!(next[key], initial[key], "{key} at {width}");
        }
        kept(&next);
        if container {
            assert_eq!(next["containers"][0]["width"], width);
            assert_eq!(next["width"], initial["width"]);
        } else {
            assert_eq!(next["width"], width);
        }
        Ok(next)
    }
    /// The first width with the wide layout. The search never receives the CSS threshold.
    fn threshold(
        &mut self,
        initial: &Value,
        container: bool,
        wide: impl Fn(&Value) -> bool,
    ) -> Result<u64> {
        let (mut low, mut high) = (MIN, MAX);
        assert!(!wide(&self.sample(initial, low, container)?));
        assert!(wide(&self.sample(initial, high, container)?));
        while high - low > 1 {
            let middle = low.midpoint(high);
            if wide(&self.sample(initial, middle, container)?) {
                high = middle;
            } else {
                low = middle;
            }
        }
        Ok(high)
    }
}
/// The page keeps what was typed and selected.
fn kept(layout: &Value) {
    assert_eq!(layout["fields"][0]["value"], NOTE);
    assert_eq!(layout["fields"][1]["value"], "two");
}
fn rect(layout: &Value, id: &str, side: &str) -> f64 {
    let rect = &find(&layout["renderTree"], "id", id)["rect"];
    rect[side].as_f64().expect("a number")
}
fn number(layout: &Value, key: &str) -> f64 {
    layout[key].as_f64().expect("a number")
}

pub(super) fn check(c: &Case) -> Result<Value> {
    c.app("replay", "project")?;
    output(Command::new("git").args(["init", "-q"]).arg(&c.site))?;
    fs::write(c.site.join("main.tsx"), include_str!("responsive/main.tsx"))?;
    let sizes = [(463, 311), (713, 421)].map(|(media, container)| app(c, media, container));
    let sizes = sizes.into_iter().collect::<Result<Vec<_>>>()?;
    Ok(json!({"ok":true,"sizes":sizes}))
}

fn app(c: &Case, media: u64, container: u64) -> Result<Value> {
    let page = include_str!("responsive/index.html")
        .replace("MEDIA", &media.to_string())
        .replace("PANE", &(container + 37).to_string())
        .replace("CONTAINER", &container.to_string());
    fs::write(c.site.join("index.html"), page)?;
    c.manifest(json!({"readySelector":"main h1","widths":[media + 79]}))?;
    let report = c.run(&["map", path(&c.site), "--capture"])?;
    let row = &report["cells"][0];
    assert_eq!(row["status"], "verified");
    let folder = string(&report["output"]);
    let archive = Path::new(folder).join("report.json");
    let original = fs::read(&archive)?;

    let mut command = c.command(&[], &["open", "--no-open", folder]);
    // The server opens live sessions only for the project it was started in.
    command.current_dir(&c.site);
    let (_server, url) = viewer::start(&mut command, Duration::from_secs(15))?;
    let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
    let run = array(&runs).first().ok_or("the server lists no run")?;
    assert_eq!(run["responsiveAvailable"], true);
    let mut session = Session {
        api: format!("{url}/api/responsive"),
        origin: url,
        address: json!({"cell":{"state":row["state"],"width":row["width"]}}),
        revision: Value::Null,
        requests: 0,
    };
    let open = json!({"op":"open","run":run["key"]});
    assert_eq!(
        session.send(None, &open)?.0,
        403,
        "a request without an origin"
    );
    let opened = session.change(open)?;
    session.address["session"] = opened["session"].clone();
    let result = sizes(&mut session, media, container);
    session.call(&json!({"op":"close"}))?;
    result?;
    assert_eq!(
        fs::read(&archive)?,
        original,
        "the session changed the archive"
    );
    Ok(
        json!({"media":media,"container":container,"runtime":opened["environment"]["renderer"],"revision":session.revision}),
    )
}

fn sizes(session: &mut Session, media: u64, container: u64) -> Result {
    let first = session.layout()?;
    session.update(json!({"op":"fill","field":first["fields"][0]["id"],"text":NOTE}))?;
    let initial =
        session.update(json!({"op":"fill","field":first["fields"][1]["id"],"text":"two"}))?;

    // A sampled interval records evidence, reports the widths it skipped and restores the size.
    let probe = json!({"op":"sample","axis":"width","min":MIN,"max":MAX,"budget":24});
    let request = session.request(probe.clone());
    let survey = session.call(&request)?;
    assert_eq!(session.call(&request)?, survey, "a repeated request");
    session.revision = survey["revision"].clone();
    let changes = array(&survey["observedChanges"]);
    assert!(changes.contains(&json!([media - 1, media])), "{changes:?}");
    assert!(!array(&survey["unresolvedIntervals"]).is_empty());
    assert_eq!(session.layout()?, initial);
    let mut inner = probe;
    inner["container"] = initial["containers"][0]["id"].clone();
    inner["budget"] = json!(2);
    let survey = session.change(inner)?;
    assert_eq!(survey["unresolvedIntervals"], json!([[MIN + 1, MAX - 1]]));
    assert_eq!(session.layout()?, initial);

    let row = |layout: &Value| rect(layout, "#first", "y") == rect(layout, "#second", "y");
    assert_eq!(session.threshold(&initial, false, row)?, media);
    let width = initial["width"].as_u64().ok_or("missing width")?;
    session.sample(&initial, width, false)?;
    let more = |layout: &Value| {
        let nodes = array(&layout["renderTree"]);
        nodes.iter().any(|node| node["id"] == "#more")
    };
    assert_eq!(session.threshold(&initial, true, more)?, container);
    let narrow = session.sample(&initial, MIN, true)?;
    let before = session.sample(&initial, 512, true)?;
    assert!(rect(&narrow, "#wrap", "height") > rect(&before, "#wrap", "height"));

    let height = before["height"].as_u64().ok_or("missing height")? + 97;
    let after = session.update(json!({"op":"resize","height":height}))?;
    assert_eq!(after["width"], before["width"]);
    assert_eq!(after["height"], height);
    assert_eq!(
        rect(&after, "#bottom", "y") - rect(&before, "#bottom", "y"),
        97.0
    );
    assert!(number(&after, "scrollHeight") > number(&before, "scrollHeight"));
    kept(&after);
    let frame = session.call(&json!({"op":"frame"}))?;
    let (width, height) = png_size(&STANDARD.decode(string(&frame["imageBase64"]))?)?;
    assert_eq!(after["width"], width);
    assert_eq!(after["height"], height);
    Ok(())
}
