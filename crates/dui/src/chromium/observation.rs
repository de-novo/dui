//! Owns recording a screen once it has settled.

use super::{
    Result,
    api_evidence::{TrackedApiRequest, build_api_response_evidence, decode_cdp_response_body},
    connection::Browser,
    request_policy::ApiMode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};

impl Browser {
    /// Walks the focus order with trusted Tab presses and records each stop, so audits can check
    /// that every keyboard target is reached and shows a focus indicator.
    fn keyboard_walk(&mut self, s: Option<&str>) -> Option<Value> {
        const MAX_STOPS: usize = 500;
        let eval = |this: &mut Self, expression: &str| {
            this.call(
                s,
                "Runtime.evaluate",
                json!({"expression": expression, "returnByValue": true}),
            )
            .ok()
            .map(|r| r["result"]["value"].clone())
        };
        let targets = eval(self, "globalThis.__duiRuntime?.keyboardTargets()")?;
        let mut stops: Vec<Value> = Vec::new();
        let mut complete = false;
        for _ in 0..MAX_STOPS {
            for kind in ["keyDown", "keyUp"] {
                self.call(
                    s,
                    "Input.dispatchKeyEvent",
                    json!({"type": kind, "key": "Tab", "code": "Tab",
                           "windowsVirtualKeyCode": 9, "nativeVirtualKeyCode": 9}),
                )
                .ok()?;
            }
            let stop = eval(self, "globalThis.__duiRuntime.focusStop()")?;
            if stop.is_null() {
                // Focus left the document: the walk wrapped around.
                if stops.is_empty() {
                    continue;
                }
                complete = true;
                break;
            }
            if stops
                .first()
                .is_some_and(|first| first["tag"] == stop["tag"] && first["rect"] == stop["rect"])
            {
                complete = true;
                break;
            }
            stops.push(stop);
        }
        let _ = eval(self, "globalThis.__duiRuntime.resetFocus()");
        Some(json!({"targets": targets, "stops": stops, "complete": complete}))
    }

    pub(super) fn observe(
        &mut self,
        session: &str,
        spec: &Value,
        width: u32,
        png: &Path,
    ) -> Result<Value> {
        let observe_started = std::time::Instant::now();
        let ms = |d: Duration| d.as_millis() as u64;
        let s = Some(session);
        let origin = self.allowed_origin.clone();
        let selector = spec["readySelector"]
            .as_str()
            .ok_or("missing DOM assertion")?;
        let selector = serde_json::to_string(selector)?;
        let assertion = if spec["screenAssertion"].is_object() {
            serde_json::to_string(&spec["screenAssertion"])?
        } else {
            "null".to_owned()
        };
        let expr = format!("globalThis.__duiRuntime?.observe({selector},false,{assertion})");
        let mut v;
        let mut settled = false;
        let mut settle = dui_core::settle::Settle::default();
        // Wait between samples in the page so the CDP loop keeps serving intercepted requests.
        let delayed = format!("globalThis.__duiRuntime?.observe({selector},true,{assertion})");
        let mut empty_since = None;
        let budget = Duration::from_millis(
            spec["settleTimeoutMs"]
                .as_u64()
                .unwrap_or(dui_core::settle::DEFAULT_TIMEOUT_MS),
        );
        let started = std::time::Instant::now();
        // The first sample waits for the loaded page (at most 3 s, never past the budget), so a
        // page that is finished by then settles after three identical samples.
        let first_wait = budget.min(Duration::from_secs(3)).as_millis();
        self.call(
            s,
            "Runtime.evaluate",
            json!({"expression":format!("globalThis.__duiRuntime?.whenLoaded({first_wait})"),"awaitPromise":true,"returnByValue":true}),
        )?;
        let mut polls = 0u32;
        loop {
            let next = self.call(
                s,
                "Runtime.evaluate",
                json!({"expression":if polls == 0 { &expr } else { &delayed },"awaitPromise":true,"returnByValue":true}),
            )?["result"]["value"]
                .clone();
            polls += 1;
            let stable = settle.sample(&next, width);
            v = next;
            if v["emptyMount"] == true {
                let start = empty_since.get_or_insert_with(std::time::Instant::now);
                if start.elapsed() >= Duration::from_secs(2) {
                    break;
                }
                continue;
            }
            empty_since = None;
            // A request the tab started recently can still change the screen; one open for
            // more than two seconds is a background connection.
            // Proxied live API requests are in it too, as the page's own requests.
            let waiting = v["pendingTimers"].as_u64().is_some_and(|n| n > 0)
                || self.in_flight.iter().any(|((tab, _), started)| {
                    tab == session && started.elapsed() < Duration::from_secs(2)
                });
            if stable
                && !waiting
                && spec["requiredRequests"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .all(|r| {
                        r.as_str().is_some_and(|r| {
                            self.responses
                                .get(&format!("{origin}{r}"))
                                .is_some_and(|s| (200..300).contains(s))
                        })
                    })
            {
                settled = true;
                break;
            }
            if started.elapsed() >= budget {
                break;
            }
        }
        if let Some(fields) = v.as_object_mut() {
            fields.remove("volatile");
        }
        let settle_ms = ms(observe_started.elapsed());
        let shot_started = std::time::Instant::now();
        let mut keyboard_ms = 0;
        // A state that set a compiler-found dialog open: record the dialog it shows.
        if spec["forcedOverlay"] == true
            && let Ok(open) = self.call(
                s,
                "Runtime.evaluate",
                json!({"expression": "globalThis.__duiRuntime.openDialog()", "returnByValue": true}),
            )
            && v.is_object()
        {
            v["forcedOverlay"] = open["result"]["value"].clone();
        }
        let ignored = settle.ignored();
        if !ignored.is_empty() {
            v["ignoredChanges"] = json!(ignored);
        }
        if !settled && v.is_object() {
            v["unsettled"] = json!(settle.unsettled(10));
        }
        if let Some(fields) = v.as_object_mut() {
            let document_origin = fields.remove("documentOrigin");
            if spec["path"] != "/"
                || document_origin.as_ref().and_then(Value::as_str) != Some(&origin)
            {
                fields.remove("redirectedTo");
            }
        }
        // Always collect same-origin navigation anchors so the 2D screen map renders
        // connecting edges between captured screens even when BFS crawling is off.
        let link_selector = spec["routeSelector"].as_str().unwrap_or("a[href]");
        let selector_json = serde_json::to_string(link_selector)?;
        if let Ok(links) = self.call(
            s,
            "Runtime.evaluate",
            json!({"expression": format!("globalThis.__duiRuntime.links({selector_json})"), "returnByValue": true}),
        ) && let Some(arr) = links["result"]["value"].as_array()
        {
            v["links"] = arr.clone().into();
        }
        if spec["measureSemantics"] == true {
            let tree = self.call(s, "Runtime.evaluate",json!({"expression":"globalThis.__duiRuntime.semantic()","awaitPromise":true,"returnByValue":true}))?;
            v["semantic"] = tree["result"]["value"].clone();
        }
        if spec["locale"].is_string() {
            let audit = self.call(
                s,
                "Runtime.evaluate",
                json!({"expression":"globalThis.__duiRuntime.auditLocale()","returnByValue":true}),
            )?;
            v["localeAudit"] = audit["result"]["value"].clone();
        }
        // A blinking caret would make identical screens differ; hidden before geometry is
        // measured so the render tree and the image see the same document.
        let caret =
            |on: bool| json!({"expression": format!("globalThis.__duiRuntime.hideCaret({on})")});
        let _ = self.call(s, "Runtime.evaluate", caret(true));
        const MAX_FULL_PAGE_HEIGHT: u32 = 12_000;
        let reveal_info = self
            .call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": format!("globalThis.__duiRuntime.revealForFullPageCapture({MAX_FULL_PAGE_HEIGHT})"),
                    "awaitPromise": true,
                    "returnByValue": true
                }),
            )
            .ok()
            .map(|res| res["result"]["value"].clone())
            .unwrap_or_else(|| json!({}));

        let vp_h = reveal_info["vpH"].as_u64().unwrap_or(800).max(1) as u32;
        let target_h = reveal_info["captureH"]
            .as_u64()
            .unwrap_or(vp_h as u64)
            .clamp(vp_h as u64, MAX_FULL_PAGE_HEIGHT as u64) as u32;
        let expanded_shell = reveal_info["expandedShell"].as_bool().unwrap_or(false);
        let infinite_scroll = reveal_info["infiniteScrollDetected"]
            .as_bool()
            .unwrap_or(false);
        let truncated = reveal_info["truncated"].as_bool().unwrap_or(false);
        if infinite_scroll {
            v["infiniteScrollDetected"] = json!(true);
        }
        if truncated {
            v["truncatedHeight"] = json!(true);
        }

        if expanded_shell {
            let _ = self.call(
                s,
                "Emulation.setDeviceMetricsOverride",
                json!({"width": width, "height": target_h, "deviceScaleFactor": 1, "mobile": false}),
            );
            let _ = self.call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": "new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))",
                    "awaitPromise": true,
                    "returnByValue": true
                }),
            );
        }
        if target_h > vp_h {
            self.call(
                s,
                "Runtime.evaluate",
                json!({"expression": "globalThis.__duiRuntime.setCaptureGutter(true)"}),
            )?;
        }
        if (expanded_shell || target_h > vp_h)
            && let Ok(refreshed) = self.call(
                s,
                "Runtime.evaluate",
                json!({"expression": &expr, "awaitPromise": true, "returnByValue": true}),
            )
            && let Some(tree) = refreshed["result"]["value"]
                .get("renderTree")
                .filter(|t| t.is_array())
        {
            v["renderTree"] = tree.clone();
        }

        let shot_params = if target_h > vp_h {
            json!({
                "format": "png",
                "captureBeyondViewport": true,
                "clip": {
                    "x": 0,
                    "y": 0,
                    "width": width,
                    "height": target_h,
                    "scale": 1
                }
            })
        } else {
            json!({"format": "png"})
        };
        let screenshot = self.call(s, "Page.captureScreenshot", shot_params);
        // The same moment as the PNG, as HTML (docs/en/web-viewer.md#html-cards): taken before
        // the scrollbar gutter, caret and viewport set for the screenshot are restored, so the
        // snapshot lays out exactly as the PNG did.
        let snapshot_started = std::time::Instant::now();
        if spec["htmlSnapshots"] != false
            && let Some(out_dir) = png.parent()
            && screenshot.is_ok()
        {
            v["htmlSnapshot"] = self.html_snapshot(s, width, out_dir);
        }
        let snapshot_ms = ms(snapshot_started.elapsed());
        let _ = self.call(s, "Runtime.evaluate", caret(false));
        // Keyboard evidence in the render tree's layout: trusted Tab presses walk the focus order.
        // It costs a CDP round trip per focus stop, so it runs only when an audit asks for it.
        let keyboard_started = std::time::Instant::now();
        if (spec["keyboardEvidence"] == true
            || std::env::var("DUI_KEYBOARD_EVIDENCE").is_ok_and(|v| v == "1"))
            && let Some(keyboard) = self.keyboard_walk(s)
        {
            v["keyboard"] = keyboard;
            keyboard_ms = ms(keyboard_started.elapsed());
        }
        if target_h > vp_h {
            self.call(
                s,
                "Runtime.evaluate",
                json!({"expression": "globalThis.__duiRuntime.setCaptureGutter(false)"}),
            )?;
        }
        if expanded_shell {
            let _ = self.call(
                s,
                "Emulation.setDeviceMetricsOverride",
                json!({"width": width, "height": 800, "deviceScaleFactor": 1, "mobile": false}),
            );
        }
        let data = screenshot?;
        let png_bytes = STANDARD.decode(data["data"].as_str().ok_or("missing image")?)?;
        fs::write(png, &png_bytes)?;
        let screenshot_ms = ms(shot_started.elapsed())
            .saturating_sub(keyboard_ms)
            .saturating_sub(snapshot_ms);
        let mut overlays_ms = 0;
        // After screenshot capture, safely expand collapsed WAI-ARIA nav disclosures to
        // discover hidden submenu links without mutating the captured image.
        if spec["routeSelector"].is_string()
            && let Ok(expanded) = self.call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": format!("globalThis.__duiRuntime.discoverLinks({selector_json})"),
                    "awaitPromise": true,
                    "returnByValue": true
                }),
            )
            && let Some(arr) = expanded["result"]["value"].as_array()
        {
            v["links"] = arr.clone().into();
        }
        let overlays_started = std::time::Instant::now();
        if spec["discoverOverlays"] == true
            && let Some(out_dir) = png.parent()
            && let Ok(listed) = self.call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": "globalThis.__duiRuntime.listOverlayTriggers()",
                    "returnByValue": true
                }),
            )
            && let Some(triggers) = listed["result"]["value"].as_array()
        {
            let mut overlays = Vec::new();
            let mut seen_slugs = std::collections::BTreeSet::new();
            for trigger in triggers.iter().take(12) {
                if overlays.len() >= 4 {
                    break;
                }
                let Some(idx) = trigger["index"].as_u64() else {
                    continue;
                };
                // A header trigger (same label and rectangle) opens the same overlay on every
                // screen, so it is probed once per width and later screens reuse the result.
                let probe_key = (trigger["scope"] == "header")
                    .then(|| format!("{width}|{}|{}", trigger["label"], trigger["rect"]));
                if let Some(cached) = probe_key.as_ref().and_then(|k| self.overlay_probes.get(k)) {
                    if let Some(overlay) = cached
                        && overlay["slug"]
                            .as_str()
                            .is_some_and(|slug| seen_slugs.insert(slug.to_owned()))
                    {
                        let mut overlay = overlay.clone();
                        overlay["probe"] = json!("reused");
                        overlays.push(overlay);
                    }
                    continue;
                }
                let captured_before = overlays.len();
                let Ok(opened) = self.call(
                    s,
                    "Runtime.evaluate",
                    json!({
                        "expression": format!("globalThis.__duiRuntime.openOverlayTrigger({idx})"),
                        "awaitPromise": true,
                        "returnByValue": true
                    }),
                ) else {
                    continue;
                };
                let res = &opened["result"]["value"];
                if res["opened"] != true {
                    if let Some(key) = probe_key {
                        self.overlay_probes.insert(key, None);
                    }
                    continue;
                }
                if res["imagePreview"] != true
                    && let Some(slug) = res["slug"].as_str()
                    && seen_slugs.insert(slug.to_owned())
                    && self.call(s, "Runtime.evaluate", caret(true)).is_ok()
                    && let Ok(shot) =
                        self.call(s, "Page.captureScreenshot", json!({"format": "png"}))
                    && self.call(s, "Runtime.evaluate", caret(false)).is_ok()
                    && let Some(b64) = shot["data"].as_str()
                    && let Ok(bytes) = STANDARD.decode(b64)
                {
                    use sha2::{Digest, Sha256};
                    let mut hasher = Sha256::new();
                    hasher.update(&bytes);
                    let hex: String = hasher
                        .finalize()
                        .iter()
                        .take(8)
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    let file_name = format!("{hex}-overlay-{width}-{slug}.png");
                    if fs::write(out_dir.join(&file_name), &bytes).is_ok() {
                        overlays.push(json!({
                            "slug": slug,
                            "title": res["title"],
                            "triggerLabel": res["triggerLabel"],
                            "scope": res["scope"],
                            "image": file_name,
                            "width": width,
                            "renderTree": res["renderTree"],
                        }));
                    }
                }
                let _ = self.call(
                    s,
                    "Input.dispatchKeyEvent",
                    json!({
                        "type": "keyDown",
                        "key": "Escape",
                        "code": "Escape",
                        "windowsVirtualKeyCode": 27,
                        "nativeVirtualKeyCode": 27
                    }),
                );
                let _ = self.call(
                    s,
                    "Input.dispatchKeyEvent",
                    json!({
                        "type": "keyUp",
                        "key": "Escape",
                        "code": "Escape",
                        "windowsVirtualKeyCode": 27,
                        "nativeVirtualKeyCode": 27
                    }),
                );
                // Did the trusted Escape close the overlay and return focus to its trigger?
                let dismissal = self
                    .call(
                        s,
                        "Runtime.evaluate",
                        json!({
                            "expression": "globalThis.__duiRuntime.overlayDismissal()",
                            "awaitPromise": true,
                            "returnByValue": true
                        }),
                    )
                    .ok()
                    .map(|r| r["result"]["value"].clone())
                    .filter(Value::is_object);
                if let (Some(dismissal), Some(last)) = (dismissal, overlays.last_mut())
                    && last["slug"] == res["slug"]
                {
                    last["dismissal"] = dismissal;
                }
                let _ = self.call(
                    s,
                    "Runtime.evaluate",
                    json!({
                        "expression": "globalThis.__duiRuntime.closeOverlay()",
                        "awaitPromise": true,
                        "returnByValue": true
                    }),
                );
                // Remember a captured overlay or an image preview. A repeated slug on this
                // screen says nothing about the trigger, so it is probed again next time.
                if let Some(key) = probe_key {
                    if overlays.len() > captured_before {
                        self.overlay_probes.insert(key, overlays.last().cloned());
                    } else if res["imagePreview"] == true {
                        self.overlay_probes.insert(key, None);
                    }
                }
            }
            if !overlays.is_empty() {
                v["overlays"] = json!(overlays);
            }
            overlays_ms = ms(overlays_started.elapsed());
        }
        if !v.is_object() {
            v = json!({"ready":false});
        }
        v["settled"] = json!(settled);
        let assertions = spec.get("assertions").cloned().unwrap_or(json!([]));
        let eval = format!("globalThis.__duiRuntime.assertions({assertions})");
        v["assertions"] = self.call(
            s,
            "Runtime.evaluate",
            json!({"expression":eval,"returnByValue":true}),
        )?["result"]["value"]
            .clone();
        let mut checked = BTreeMap::new();
        if let Some(checks) = spec["responseChecks"].as_object() {
            for (path, expected) in checks {
                let request = self.response_ids.get(&format!("{origin}{path}")).cloned();
                let payload = request
                    .and_then(|id| {
                        self.call(s, "Network.getResponseBody", json!({"requestId":id}))
                            .ok()
                    })
                    .and_then(|r| decode_cdp_response_body(&r))
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                let matches = expected.as_object().is_some_and(|fields| {
                    fields
                        .iter()
                        .all(|(k, value)| payload.as_ref().and_then(|p| p.get(k)) == Some(value))
                });
                checked.insert(path.as_str(), matches);
            }
        }
        for path in spec["requiredRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let url = format!("{origin}{path}");
            if (self.generated_get.contains_key(&url) || self.mock_responses.contains_key(&url))
                && !self.fulfilled.contains(&url)
            {
                checked.insert(path, false);
            }
        }
        v["responseChecks"] = json!(checked);
        let ranges = self.call(s, "Profiler.takePreciseCoverage", json!({}))?;
        let scripts:Vec<_>=ranges["result"].as_array().into_iter().flatten().filter(|script|script["url"].as_str().is_some_and(|u|u.starts_with(&format!("{origin}/")))).map(|script|{
            let ranges:Vec<_>=script["functions"].as_array().into_iter().flatten().flat_map(|f|f["ranges"].as_array().into_iter().flatten()).collect();
            json!({"url":script["url"].as_str().and_then(|u|u.strip_prefix(&origin)),"ranges":ranges.len(),"executed":ranges.iter().filter(|r|r["count"].as_u64().unwrap_or(0)>0).count()})
        }).collect();
        v["v8Scripts"] = json!(scripts);
        v["responses"] = json!(
            self.responses
                .iter()
                .filter_map(|(u, s)| u
                    .strip_prefix(&origin)
                    .filter(|p| !p.starts_with("/assets/"))
                    .map(|p| (p, *s)))
                .collect::<BTreeMap<_, _>>()
        );
        // Live proxy requests still waiting for the API when the screen was captured, and the
        // ones that failed (timeout or connection error), by page path.
        self.drain_proxy();
        let page_path = |u: &String| u.strip_prefix(&origin).unwrap_or(u).to_owned();
        if !self.proxy_pending.is_empty() {
            v["apiPending"] = json!(self.proxy_pending.iter().map(page_path).collect::<Vec<_>>());
        }
        if !self.proxy_failures.is_empty() {
            v["apiFailures"] = json!(
                self.proxy_failures
                    .iter()
                    .map(|(u, reason)| (page_path(u), reason.clone()))
                    .collect::<BTreeMap<_, _>>()
            );
        }
        // Failed API calls of this screen: same-origin as a path, the live API origin as a URL.
        v["apiErrors"] = json!(
            self.api_errors
                .iter()
                .filter_map(|(u, s)| {
                    let same_origin = u.strip_prefix(&origin).filter(|p| p.starts_with('/'));
                    let live_api = self.api_base_url.as_deref().is_some_and(|base| {
                        u.strip_prefix(base)
                            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                    });
                    same_origin
                        .map(str::to_owned)
                        .or_else(|| live_api.then(|| u.clone()))
                        .map(|key| (key, *s))
                })
                .collect::<BTreeMap<_, _>>()
        );
        v["fulfilledMocks"] = json!(
            self.fulfilled
                .iter()
                .filter_map(|url| url.strip_prefix(&origin))
                .collect::<Vec<_>>()
        );
        v["requests"] = json!(
            self.requests
                .iter()
                .filter_map(|url| url.strip_prefix(&origin))
                .filter(|url| !url.starts_with("/assets/"))
                .collect::<Vec<_>>()
        );
        if self.api_mode != ApiMode::Mock {
            v["apiMode"] = json!(self.api_mode.as_str());
            v["liveApiRequests"] = json!(self.live_api_requests.iter().collect::<Vec<_>>());
            v["blockedMutations"] = json!(self.blocked_mutations.iter().collect::<Vec<_>>());
            v["apiProvenance"] = json!(self.api_provenance);
        }
        let api_responses = self.collect_api_responses(s, spec, &origin);
        if !api_responses.is_empty() {
            v["apiResponses"] = json!(api_responses);
        }
        v["screenEvidence"] = dui_core::verification::screen_evidence(spec, &v);
        // Where this capture spent its time; `navigateMs` and `totalMs` are added by the visit.
        v["timing"] = json!({
            "settleMs": settle_ms,
            "settlePolls": polls,
            "screenshotMs": screenshot_ms,
            "overlaysMs": overlays_ms,
            "keyboardMs": keyboard_ms,
            "snapshotMs": snapshot_ms,
        });
        Ok(v)
    }

    fn collect_api_responses(
        &mut self,
        session: Option<&str>,
        spec: &Value,
        origin: &str,
    ) -> BTreeMap<String, dui_core::model::ApiResponseEvidence> {
        use dui_core::model::ApiResponseProvenance;

        let mut tracked = self.tracked_api_requests.clone();
        let mut explicit_paths = std::collections::BTreeSet::new();
        for path in spec["requiredRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .chain(
                spec["responseChecks"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(path, _)| path.as_str()),
            )
        {
            explicit_paths.insert(path.to_owned());
            if tracked.contains_key(path) {
                continue;
            }
            let url = format!("{origin}{path}");
            if self.api_response_ids.contains_key(&url)
                || self.response_ids.contains_key(&url)
                || self.responses.contains_key(&url)
            {
                let provenance = if self.fulfilled.contains(&url) {
                    ApiResponseProvenance::Mock
                } else {
                    ApiResponseProvenance::SameOrigin
                };
                tracked.insert(
                    path.to_owned(),
                    TrackedApiRequest {
                        url,
                        http_method: "GET".to_owned(),
                        provenance,
                        fallback_status: None,
                        fallback_body: None,
                    },
                );
            }
        }

        let api_response_ids = self.api_response_ids.clone();
        let response_ids = self.response_ids.clone();
        let responses = self.responses.clone();
        let fulfilled = self.fulfilled.clone();

        let mut out = BTreeMap::new();
        for (label, entry) in &tracked {
            let api_response_id = api_response_ids.get(&entry.url);
            let allow_fallback_id =
                entry.provenance == ApiResponseProvenance::Mock || explicit_paths.contains(label);
            let fallback_id = allow_fallback_id
                .then(|| response_ids.get(&entry.url).and_then(Value::as_str))
                .flatten();
            let observed_status = responses.get(&entry.url).copied();
            let was_fulfilled = fulfilled.contains(&entry.url);
            let evidence = build_api_response_evidence(
                entry,
                api_response_id,
                fallback_id,
                observed_status,
                was_fulfilled,
                |req_id| {
                    self.call(
                        session,
                        "Network.getResponseBody",
                        json!({"requestId": req_id}),
                    )
                    .ok()
                    .and_then(|res| decode_cdp_response_body(&res))
                },
            );
            out.insert(label.clone(), evidence);
        }
        out
    }
}
