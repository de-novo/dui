//! Owns opening a screen in its own browser context.

use super::{
    Result, api_rules::ApiRules, auth_session::collect_auth_session, connection::Browser,
    full_page::VIEWPORT_HEIGHT,
};
use dui_core::auth::{AuthSessionBundle, build_storage_prelude_script};
use serde_json::{Value, json};
use std::{path::Path, time::Instant};

impl Browser {
    pub(crate) fn open_page(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        png: &Path,
    ) -> Result<(String, String, Value)> {
        let ctx = self.new_context()?;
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
        if self.evaluate_async(session, &apply)? != true {
            return Err("state setter unavailable or initial control changed".into());
        }
        let observed = self.observe(session, spec, width, image)?;
        let restore = format!("globalThis.__duiRuntime.restore({baseline})");
        let restored = self.evaluate_async(session, &restore)? == true;
        Ok((observed, restored))
    }
    fn visit_with_session(
        &mut self,
        ctx: &str,
        spec: &Value,
        input: &Value,
        width: u32,
        png: &Path,
    ) -> Result<(Value, String)> {
        let started = Instant::now();
        let origin = self.network.rules.allowed_origin.clone();
        let path = spec["path"].as_str().ok_or("missing path")?;
        if !path.starts_with('/') || path.starts_with("//") {
            return Err("route must be a local path".into());
        }
        self.network
            .begin_visit(ApiRules::from_spec(origin.clone(), spec)?);
        let session = self.open_recorded_tab(ctx)?;
        let auth = collect_auth_session(&origin, spec, &mut self.auth_flow_cache)?;
        self.sign_in(&session, &origin, spec, &auth)?;
        self.set_viewport(&session, width, VIEWPORT_HEIGHT)?;
        self.install_runtime(&session, spec, input, &auth)?;
        let s = Some(session.as_str());
        self.call(s, "Fetch.enable", json!({"patterns":[{"urlPattern":"*"}]}))?;
        self.call(s, "Page.navigate", json!({"url":format!("{origin}{path}")}))?;
        let navigated = started.elapsed();
        let mut observation = self.observe(&session, spec, width, png)?;
        observation["timing"]["navigateMs"] = json!(navigated.as_millis() as u64);
        observation["timing"]["totalMs"] = json!(started.elapsed().as_millis() as u64);
        Ok((observation, session))
    }

    /// Opens an empty tab that records script coverage and network events.
    fn open_recorded_tab(&mut self, ctx: &str) -> Result<String> {
        let target = self.call(
            None,
            "Target.createTarget",
            json!({"url":"about:blank","browserContextId":ctx}),
        )?["targetId"]
            .take();
        let session = self.call(
            None,
            "Target.attachToTarget",
            json!({"targetId":target,"flatten":true}),
        )?["sessionId"]
            .as_str()
            .ok_or("missing session")?
            .to_owned();
        for (method, params) in [
            ("Page.enable", json!({})),
            ("Profiler.enable", json!({})),
            (
                "Profiler.startPreciseCoverage",
                json!({"callCount":true,"detailed":true}),
            ),
            ("Network.enable", json!({})),
            ("Network.setBypassServiceWorker", json!({"bypass":true})),
        ] {
            self.call(Some(&session), method, params)?;
        }
        Ok(session)
    }

    /// Gives the tab the cookies and request headers of the signed-in user and the locale.
    fn sign_in(
        &mut self,
        session: &str,
        origin: &str,
        spec: &Value,
        auth: &AuthSessionBundle,
    ) -> Result<()> {
        for (name, value) in &auth.cookies {
            self.call(
                Some(session),
                "Network.setCookie",
                json!({"url":origin,"name":name,"value":value}),
            )?;
        }
        let mut headers = auth.headers.clone();
        if let Some(locale) = spec["locale"].as_str() {
            headers.insert("Accept-Language".into(), locale.to_owned());
        }
        if !headers.is_empty() {
            self.call(
                Some(session),
                "Network.setExtraHTTPHeaders",
                json!({"headers": headers}),
            )?;
        }
        Ok(())
    }

    /// Makes the page start with the stored session, the spec's own script, the locale and
    /// dui's runtime.
    fn install_runtime(
        &mut self,
        session: &str,
        spec: &Value,
        input: &Value,
        auth: &AuthSessionBundle,
    ) -> Result<()> {
        let locale_prelude = match spec["locale"].as_str() {
            Some(locale) => {
                let _ = self.call(
                    Some(session),
                    "Emulation.setLocaleOverride",
                    json!({"locale": locale}),
                );
                locale_script(locale)?
            }
            None => String::new(),
        };
        let storage_prelude =
            build_storage_prelude_script(&auth.local_storage, &auth.session_storage);
        let init_prelude = spec["initScript"]
            .as_str()
            .map(|script| format!("{script}\n"))
            .unwrap_or_default();
        let script = format!(
            "{storage_prelude}{init_prelude}{locale_prelude}{}\nglobalThis.__duiRuntime.install({input});",
            include_str!(concat!(env!("OUT_DIR"), "/browser/runtime.js"))
        );
        self.call(
            Some(session),
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source":script}),
        )?;
        Ok(())
    }

    fn new_context(&mut self) -> Result<String> {
        let context = self.call(None, "Target.createBrowserContext", json!({}))?;
        Ok(context["browserContextId"]
            .as_str()
            .ok_or("missing context")?
            .to_owned())
    }
}

fn locale_script(locale: &str) -> Result<String> {
    let encoded = serde_json::to_string(locale)?;
    Ok(format!(
        "Object.defineProperty(navigator,'language',{{get:()=>({encoded}),configurable:true}});\
         Object.defineProperty(navigator,'languages',{{get:()=>[{encoded}],configurable:true}});\
         globalThis.__duiLocale={encoded};\n"
    ))
}

impl crate::ports::Renderer for Browser {
    fn capture(&mut self, spec: &Value, input: &Value, width: u32, png: &Path) -> Result<Value> {
        let ctx = self.new_context()?;
        let result = self.visit_with_session(&ctx, spec, input, width, png);
        self.close_control(&ctx)?;
        Ok(result?.0)
    }
}
