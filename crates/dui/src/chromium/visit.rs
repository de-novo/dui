//! Owns opening a screen in its own browser context.

use super::{
    Result, auth_session::collect_auth_session, connection::Browser, request_policy::ApiMode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::path::Path;

impl Browser {
    pub(crate) fn open_page(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        png: &Path,
    ) -> Result<(String, String, Value)> {
        let ctx = self.call(None, "Target.createBrowserContext", json!({}))?["browserContextId"]
            .as_str()
            .ok_or("missing context")?
            .to_owned();
        let (obs, session) = self.visit_with_session(&ctx, spec, input, width, png)?;
        Ok((ctx, session, obs))
    }
    pub(crate) fn close_control(&mut self, ctx: &str) -> Result<()> {
        self.call(
            None,
            "Target.disposeBrowserContext",
            json!({"browserContextId":ctx}),
        )?;
        Ok(())
    }
    pub(crate) fn reference(
        &mut self,
        session: &str,
        input: &Value,
        base: &Value,
        spec: &Value,
    ) -> Result<Value> {
        let baseline = json!({"slots":base["slots"],"semantic":base["semantic"]});
        let expr = format!(
            "globalThis.__duiRuntime.reference({input},{baseline},{},{})",
            spec["readySelector"], spec["assertions"]
        );
        let result = self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression":expr,"awaitPromise":true,"returnByValue":true}),
        )?;
        result["result"].get("value").cloned().ok_or_else(|| {
            format!(
                "reference evaluation failed: {}",
                result["exceptionDetails"]["text"]
            )
            .into()
        })
    }
    pub(crate) fn capture_after_mount(
        &mut self,
        session: &str,
        input: &Value,
        base: &Value,
        spec: &Value,
        width: u32,
        image: &Path,
    ) -> Result<(Value, bool)> {
        // This is an injection retry on a separately mounted page. Keep only branch hits from this trial.
        let baseline = json!({"slots":base["slots"],"semantic":base["semantic"]});
        let apply = format!("globalThis.__duiRuntime.apply({input},{baseline})");
        let changed = self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression":apply,"awaitPromise":true,"returnByValue":true}),
        )?;
        if changed["result"]["value"] != true {
            return Err("state setter unavailable or initial control changed".into());
        }
        let observed = self.observe(session, spec, width, image)?;
        let restore = format!("globalThis.__duiRuntime.restore({baseline})");
        let reset = self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression":restore,"awaitPromise":true,"returnByValue":true}),
        )?;
        Ok((observed, reset["result"]["value"] == true))
    }
    fn visit_context(
        &mut self,
        ctx: &str,
        spec: &Value,
        input: &Value,
        width: u32,
        png: &Path,
    ) -> Result<Value> {
        Ok(self.visit_with_session(ctx, spec, input, width, png)?.0)
    }
    fn visit_with_session(
        &mut self,
        ctx: &str,
        spec: &Value,
        input: &Value,
        width: u32,
        png: &Path,
    ) -> Result<(Value, String)> {
        let visit_started = std::time::Instant::now();
        self.requests.clear();
        self.fulfilled.clear();
        self.responses.clear();
        self.api_errors.clear();
        self.visit += 1;
        self.proxy_pending.clear();
        self.proxy_failures.clear();
        self.response_ids.clear();
        self.api_response_ids.clear();
        self.tracked_api_requests.clear();
        self.live_api_requests.clear();
        self.blocked_mutations.clear();
        self.api_provenance.clear();
        self.in_html_snapshot = false;
        self.api_mode = ApiMode::from_spec(spec);
        self.allow_mutations = spec["allowMutations"].as_bool().unwrap_or(false);
        self.api_base_url = spec["apiBaseUrl"]
            .as_str()
            .and_then(|raw| {
                if let Some(var_name) = raw.strip_prefix("env:") {
                    std::env::var(var_name).ok()
                } else {
                    Some(raw.to_owned())
                }
            })
            .map(|s| s.trim_end_matches('/').to_owned())
            .filter(|s| !s.is_empty());
        self.api_proxy_prefixes.clear();
        if let Some(prefix) = spec["apiProxyPrefix"]
            .as_str()
            .filter(|s| s.starts_with('/'))
        {
            self.api_proxy_prefixes.push(prefix.to_owned());
        }
        if let Some(prefixes) = spec["apiProxyPrefixes"].as_array() {
            for p in prefixes {
                if let Some(s) = p.as_str().filter(|s| s.starts_with('/')) {
                    self.api_proxy_prefixes.push(s.to_owned());
                }
            }
        }
        self.api_headers.clear();
        if let Some(header_envs) = spec["apiHeaderEnv"].as_object() {
            for (header_name, env_val) in header_envs {
                if let Some(var_name) = env_val.as_str()
                    && let Ok(secret_val) = std::env::var(var_name)
                    && !secret_val.is_empty()
                {
                    self.api_headers.push((header_name.clone(), secret_val));
                }
            }
        }
        let origin = self.allowed_origin.clone();
        let path = spec["path"].as_str().ok_or("missing path")?;
        if !path.starts_with('/') || path.starts_with("//") {
            return Err("route must be a local path".into());
        }
        self.generated_get.clear();
        if let Some(entries) = spec["generatedGetResponses"].as_object() {
            for (path, body) in entries {
                let bytes = serde_json::to_vec(body)?;
                let digest = dui_core::model::ResponseBodyDigest::from_bytes(&bytes);
                self.generated_get.insert(
                    format!("{origin}{path}"),
                    ("application/json", STANDARD.encode(&bytes), digest),
                );
            }
        }
        if let Some(entries) = spec["generatedCsvResponses"].as_object() {
            for (path, body) in entries {
                let text = body.as_str().ok_or("invalid CSV mock")?;
                let bytes = text.as_bytes();
                let digest = dui_core::model::ResponseBodyDigest::from_bytes(bytes);
                self.generated_get.insert(
                    format!("{origin}{path}"),
                    ("text/csv", STANDARD.encode(bytes), digest),
                );
            }
        }
        self.mock_responses.clear();
        if let Some(mocks) = spec["mockResponses"].as_object() {
            for (path, payload) in mocks {
                let bytes = serde_json::to_vec(payload)?;
                let digest = dui_core::model::ResponseBodyDigest::from_bytes(&bytes);
                self.mock_responses
                    .insert(format!("{origin}{path}"), (STANDARD.encode(&bytes), digest));
            }
        }
        let id = self.call(
            None,
            "Target.createTarget",
            json!({"url":"about:blank","browserContextId":ctx}),
        )?["targetId"]
            .clone();
        let attached = self.call(
            None,
            "Target.attachToTarget",
            json!({"targetId":id,"flatten":true}),
        )?;
        let s = Some(attached["sessionId"].as_str().ok_or("missing session")?);
        self.call(s, "Page.enable", json!({}))?;
        self.call(s, "Profiler.enable", json!({}))?;
        self.call(
            s,
            "Profiler.startPreciseCoverage",
            json!({"callCount":true,"detailed":true}),
        )?;
        self.call(s, "Network.enable", json!({}))?;
        self.call(s, "Network.setBypassServiceWorker", json!({"bypass":true}))?;
        let auth_session = collect_auth_session(&origin, spec, &mut self.auth_flow_cache)?;
        for (name, value) in &auth_session.cookies {
            self.call(
                s,
                "Network.setCookie",
                json!({"url":origin,"name":name,"value":value}),
            )?;
        }
        let mut extra_headers = auth_session.headers.clone();
        if let Some(locale) = spec["locale"].as_str() {
            extra_headers.insert("Accept-Language".into(), locale.to_owned());
        }
        if !extra_headers.is_empty() {
            self.call(
                s,
                "Network.setExtraHTTPHeaders",
                json!({"headers": extra_headers}),
            )?;
        }
        self.call(
            s,
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":800,"deviceScaleFactor":1,"mobile":false}),
        )?;
        let locale_prelude = if let Some(locale) = spec["locale"].as_str() {
            let _ = self.call(s, "Emulation.setLocaleOverride", json!({"locale": locale}));
            let encoded = serde_json::to_string(locale)?;
            format!(
                "Object.defineProperty(navigator,'language',{{get:()=>({encoded}),configurable:true}});\
                 Object.defineProperty(navigator,'languages',{{get:()=>[{encoded}],configurable:true}});\
                 globalThis.__duiLocale={encoded};\n"
            )
        } else {
            String::new()
        };
        let storage_prelude = dui_core::auth::build_storage_prelude_script(
            &auth_session.local_storage,
            &auth_session.session_storage,
        );
        let init_prelude = spec["initScript"]
            .as_str()
            .map(|s| format!("{s}\n"))
            .unwrap_or_default();
        let script = format!(
            "{storage_prelude}{init_prelude}{locale_prelude}{}\nglobalThis.__duiRuntime.install({input});",
            include_str!(concat!(env!("OUT_DIR"), "/browser/runtime.js"))
        );
        self.call(
            s,
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source":script}),
        )?;
        self.call(s, "Fetch.enable", json!({"patterns":[{"urlPattern":"*"}]}))?;
        self.call(s, "Page.navigate", json!({"url":format!("{origin}{path}")}))?;
        let session = s.ok_or("missing session")?;
        let navigated = visit_started.elapsed();
        let mut v = self.observe(session, spec, width, png)?;
        v["timing"]["navigateMs"] = json!(navigated.as_millis() as u64);
        v["timing"]["totalMs"] = json!(visit_started.elapsed().as_millis() as u64);
        Ok((v, session.to_owned()))
    }
}

impl crate::ports::Renderer for Browser {
    fn capture(&mut self, spec: &Value, input: &Value, width: u32, png: &Path) -> Result<Value> {
        let ctx = self.call(None, "Target.createBrowserContext", json!({}))?["browserContextId"]
            .as_str()
            .ok_or("missing context")?
            .to_owned();
        let result = self.visit_context(&ctx, spec, input, width, png);
        self.call(
            None,
            "Target.disposeBrowserContext",
            json!({"browserContextId":ctx}),
        )?;
        result
    }
}
