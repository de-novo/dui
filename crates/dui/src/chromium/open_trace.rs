mod gates;
mod notices;
pub(super) use gates::GateEvents;
use std::collections::BTreeSet;

use serde_json::Value;
use url::Url;

#[derive(Default)]
pub(super) struct OpenTrace {
    requests: BTreeSet<String>,
    error: Option<String>,
    pub(super) gates: Option<GateEvents>,
}

impl OpenTrace {
    pub(super) fn observe(&mut self, message: &Value) {
        if self.error.is_some() {
            return;
        }
        let params = &message["params"];
        if let Some(gates) = &mut self.gates
            && let Err(error) = gates.observe(message)
        {
            self.error = Some(error);
            return;
        }
        self.error = match message["method"].as_str() {
            Some("Network.requestWillBeSent") => {
                let Ok(url) = Url::parse(params["request"]["url"].as_str().unwrap_or_default())
                else {
                    self.error = Some("Invalid request URL".into());
                    return;
                };
                let mut path = url.path().to_owned();
                if path.to_ascii_lowercase().ends_with(".png") {
                    Some(format!("Unexpected PNG request {path}"))
                } else {
                    if let Some(query) = url.query().filter(|q| !q.is_empty()) {
                        path.push('?');
                        path.push_str(query);
                    }
                    self.requests.insert(path);
                    None
                }
            }
            Some("Network.loadingFailed") if params["canceled"] != true => {
                Some(format!("Network.loadingFailed: {}", params["errorText"]))
            }
            Some("Network.responseReceived") => {
                let response = &params["response"];
                let url = response["url"].as_str().unwrap_or_default();
                if response["status"]
                    .as_f64()
                    .is_some_and(|status| status >= 400.0)
                {
                    Some(format!("HTTP {} {url}", response["status"]))
                } else if response["mimeType"] == "image/png" || params["type"] == "Image" {
                    Some(format!("Unexpected image response {url}"))
                } else {
                    None
                }
            }
            Some("Runtime.exceptionThrown") => Some(
                params["exceptionDetails"]["exception"]["description"]
                    .as_str()
                    .unwrap_or("Uncaught exception")
                    .to_owned(),
            ),
            Some("Runtime.consoleAPICalled") if params["type"] == "error" => {
                Some(format!("Console error: {}", params["args"]))
            }
            Some("Log.entryAdded") if params["entry"]["level"] == "error" => {
                Some(format!("Log error: {}", params["entry"]["text"]))
            }
            _ => None,
        };
    }

    pub(super) fn check(&self) -> Result<(), String> {
        match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }

    pub(super) fn verify(&self, run: &Value) -> Result<(), String> {
        self.check()?;
        let key = run["key"].as_str().ok_or("Missing run key")?;
        let archive = run["archive"].as_str().ok_or("Missing run archive")?;
        let require = |path: &str| {
            if self.requests.contains(path) {
                Ok(())
            } else {
                Err(format!("Missing request {path}"))
            }
        };
        require("/archive/runs.json")?;
        require(&format!("/archive/{archive}"))?;
        // The server gives the model of each screen by itself.
        let model = format!("/archive/{key}/screen-model-");
        if !(self.requests.iter()).any(|request| request.starts_with(&model)) {
            return Err(format!("Missing request {model}*"));
        }
        let source = format!("/archive/{key}/source-model.json");
        if self.requests.iter().any(|request| {
            request
                .split_once('?')
                .map_or(request.as_str(), |(path, _)| path)
                == source
        }) {
            return Err(format!("Unexpected request {source}"));
        }
        require(&format!("/api/comments?run={key}"))?;
        if let Some(first) = run["diffWith"].as_array().and_then(|runs| runs.first()) {
            let before = first.as_str().ok_or("Invalid first diff run key")?;
            require(&format!("/api/diff?before={before}&after={key}&pixels=0"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::OpenTrace;
    use serde_json::json;

    fn request(trace: &mut OpenTrace, path: &str) {
        trace.observe(&json!({"method":"Network.requestWillBeSent",
            "params":{"request":{"url":format!("http://127.0.0.1{path}")}}}));
    }

    #[test]
    fn requires_exact_paths_and_first_diff_only() {
        let mut trace = OpenTrace::default();
        let mut run = json!({"key":"new","archive":"new/map.json"});
        for path in [
            "/archive/runs.json?#fragment",
            "/archive/new/map.json",
            "/archive/new/screen-model-0.json",
            "/api/comments?run=new&extra=1",
        ] {
            request(&mut trace, path);
        }
        assert!(trace.verify(&run).is_err());
        request(&mut trace, "/api/comments?run=new#fragment");
        assert_eq!(trace.verify(&run), Ok(()));
        run["diffWith"] = json!(["old", "older"]);
        request(&mut trace, "/api/diff?before=older&after=new&pixels=0");
        assert!(trace.verify(&run).is_err());
        request(&mut trace, "/api/diff?before=old&after=new&pixels=0");
        assert_eq!(trace.verify(&run), Ok(()));
        request(&mut trace, "/archive/new/source-model.json?v=1");
        assert!(trace.verify(&run).is_err());
        trace.requests.remove("/archive/new/source-model.json?v=1");
        assert_eq!(trace.verify(&run), Ok(()));
        request(&mut trace, "/archive/new/source-model.json");
        assert!(trace.verify(&run).is_err());
    }

    #[test]
    fn ignores_cancellation_and_matches_png_on_path_only() {
        let mut trace = OpenTrace::default();
        trace.observe(&json!({"method":"Network.loadingFailed","params":{"canceled":true}}));
        request(&mut trace, "/map?file=example.png");
        assert_eq!(trace.check(), Ok(()));
        request(&mut trace, "/example.PnG?v=1");
        let first = trace.check();
        assert!(first.is_err());
        trace.observe(&json!({"method":"Runtime.exceptionThrown"}));
        assert_eq!(trace.verify(&json!({})), first);
    }

    #[test]
    fn rejects_each_browser_error_independently() {
        for (method, params) in [
            ("Network.loadingFailed", json!({"errorText":"failed"})),
            (
                "Network.responseReceived",
                json!({"response":{"status":400}}),
            ),
            (
                "Network.responseReceived",
                json!({"response":{"mimeType":"image/png"}}),
            ),
            (
                "Network.responseReceived",
                json!({"type":"Image","response":{"mimeType":"image/jpeg"}}),
            ),
            ("Runtime.exceptionThrown", json!({})),
            ("Runtime.consoleAPICalled", json!({"type":"error"})),
            ("Log.entryAdded", json!({"entry":{"level":"error"}})),
        ] {
            let mut trace = OpenTrace::default();
            trace.observe(&json!({"method":method,"params":params}));
            assert!(trace.check().is_err(), "{method} {params}");
        }
    }
}
