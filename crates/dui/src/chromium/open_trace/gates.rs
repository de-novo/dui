//! Count actual requests, browser composition events and accessibility announcements.
//! The CDP session routes only the gate's tab here.
use serde_json::Value;
use url::Url;

#[derive(Default)]
pub(in crate::chromium) struct GateEvents {
    requests: Vec<(String, Url)>,
    pub(in crate::chromium) composition: Vec<String>,
    pub(in crate::chromium) notices: super::notices::Notices,
    pub(in crate::chromium) finished: bool,
}

impl GateEvents {
    pub(super) fn observe(&mut self, message: &Value) -> Result<(), String> {
        let params = &message["params"];
        match message["method"].as_str() {
            Some("Network.requestWillBeSent") => {
                let request = &params["request"];
                let url = Url::parse(request["url"].as_str().ok_or("missing request URL")?)
                    .map_err(|e| e.to_string())?;
                if url.scheme() == "http" || url.scheme() == "https" {
                    let method = request["method"].as_str().ok_or("missing request method")?;
                    self.requests.push((method.into(), url));
                }
            }
            Some("Tracing.dataCollected") => {
                for record in params["value"].as_array().ok_or("invalid input trace")? {
                    if record["name"] == "EventDispatch"
                        && let Some(
                            kind @ ("compositionstart" | "compositionupdate" | "compositionend"),
                        ) = record["args"]["data"]["type"].as_str()
                    {
                        self.composition.push(kind.into());
                    }
                }
            }
            Some("Tracing.tracingComplete") => {
                if params["dataLossOccurred"] == true {
                    return Err("incomplete input trace".into());
                }
                self.finished = true;
            }
            _ => self.notices.observe(message)?,
        }
        if self.requests.len() + self.composition.len() > 8192 {
            return Err("too many viewer events".into());
        }
        Ok(())
    }

    pub(in crate::chromium) fn count(&self, origin: &Url, method: &str, target: &str) -> usize {
        self.requests
            .iter()
            .filter(|(verb, url)| {
                url.origin() == origin.origin()
                    && (method.is_empty() || method == verb)
                    && (target.is_empty()
                        || &url[url::Position::BeforePath..url::Position::AfterQuery] == target)
            })
            .count()
    }

    pub(in crate::chromium) fn static_count(&self, origin: &Url) -> Result<usize, String> {
        let mut count = 0;
        for (method, url) in &self.requests {
            if url.origin() != origin.origin() || url.path().starts_with("/api/") || method != "GET"
            {
                return Err(format!("unexpected static request {method} {url}"));
            }
            count += 1;
        }
        if count == 0 {
            return Err("no requests reached the static viewer".into());
        }
        Ok(count)
    }
}

#[test]
fn native_composition_requires_complete_browser_observations() {
    use serde_json::json;
    let mut events = GateEvents::default();
    let trace = json!({"method":"Tracing.dataCollected","params":{"value":[
        {"name":"Other","args":{"data":{"type":"compositionstart"}}},
        {"name":"EventDispatch","args":{"data":{"type":"input"}}},
        {"name":"EventDispatch","args":{"data":{"type":"compositionstart"}}}
    ]}});
    events.observe(&trace).expect("input records");
    assert_eq!(events.composition, ["compositionstart"]);
    let message = json!({"method":"Tracing.tracingComplete","params":{"dataLossOccurred":true}});
    assert!(events.observe(&message).is_err());
    assert!(!events.finished);
}

#[test]
fn distinguish_static_api_calls_and_count_duplicate_posts() {
    use serde_json::json;
    let mut events = GateEvents::default();
    let origin = Url::parse("http://127.0.0.1:8444/").expect("local URL");
    let event = |method: &str, target: &str| json!({"method":"Network.requestWillBeSent","params":{"request":{"method":method,"url":format!("{origin}{target}")}}});
    assert!(events.static_count(&origin).is_err());
    events.observe(&event("GET", "index.html")).expect("page");
    assert_eq!(events.static_count(&origin), Ok(1));
    for _ in 0..2 {
        events
            .observe(&event("POST", "api/comments"))
            .expect("post");
    }
    assert!(events.static_count(&origin).is_err());
    assert_eq!(events.count(&origin, "POST", "/api/comments"), 2);
    assert_eq!(events.count(&origin, "GET", "/api/comments"), 0);
    assert_eq!(events.count(&origin, "POST", "/api/comments?run=old"), 0);
}
