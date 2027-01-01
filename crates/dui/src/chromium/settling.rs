//! Owns waiting until a screen no longer changes.

use super::{Result, connection::Browser, screen_reads};
use dui_core::settle::{DEFAULT_TIMEOUT_MS, Settle};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long a mount point may stay empty before the screen is taken as it is.
const EMPTY_MOUNT_WAIT: Duration = Duration::from_secs(2);

/// Reads the screen that a spec describes.
pub(super) struct ScreenReader {
    selector: String,
    /// The source fact that proves the screen, or `null`.
    assertion: Value,
}

impl ScreenReader {
    pub(super) fn new(spec: &Value) -> Result<Self> {
        let selector = spec["readySelector"]
            .as_str()
            .ok_or("missing DOM assertion")?;
        Ok(Self {
            selector: serde_json::to_string(selector)?,
            assertion: Some(&spec["screenAssertion"])
                .filter(|assertion| assertion.is_object())
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// `delayed` waits between samples in the page, so the CDP loop keeps serving intercepted
    /// requests.
    pub(super) fn read(
        &self,
        browser: &mut Browser,
        session: &str,
        delayed: bool,
    ) -> Result<Value> {
        let Self {
            selector,
            assertion,
        } = self;
        let fact = &assertion["fact"];
        let reading = browser.evaluate_async(
            session,
            &format!("globalThis.__duiRuntime?.observe({selector},{delayed},{fact})"),
        )?;
        Ok(screen_reads::observation(reading, assertion))
    }
}

/// The last sample of a screen and whether it had stopped changing.
pub(super) struct SettledScreen {
    pub(super) observation: Value,
    pub(super) settled: bool,
    pub(super) polls: u32,
    settle: Settle,
}

impl SettledScreen {
    /// Notes in the observation what kept changing.
    pub(super) fn describe_changes(&mut self) {
        let ignored = self.settle.ignored();
        if !ignored.is_empty() {
            self.observation["ignoredChanges"] = json!(ignored);
        }
        if !self.settled && self.observation.is_object() {
            self.observation["unsettled"] = json!(self.settle.unsettled(10));
        }
    }
}

impl Browser {
    /// Samples the screen until it stays the same and nothing it waits for is open, or the
    /// spec's time budget is spent.
    pub(super) fn settle_screen(
        &mut self,
        session: &str,
        spec: &Value,
        reader: &ScreenReader,
        width: u32,
    ) -> Result<SettledScreen> {
        let budget = Duration::from_millis(
            spec["settleTimeoutMs"]
                .as_u64()
                .unwrap_or(DEFAULT_TIMEOUT_MS),
        );
        let started = Instant::now();
        // The first sample waits for the loaded page (at most 3 s, never past the budget), so a
        // page that is finished by then settles after three identical samples.
        let first_wait = budget.min(Duration::from_secs(3)).as_millis();
        self.evaluate_async(
            session,
            &format!("globalThis.__duiRuntime?.whenLoaded({first_wait})"),
        )?;
        let mut screen = SettledScreen {
            observation: Value::Null,
            settled: false,
            polls: 0,
            settle: Settle::default(),
        };
        let mut empty_since = None;
        loop {
            screen.observation = reader.read(self, session, screen.polls > 0)?;
            screen.polls += 1;
            let stable = screen.settle.sample(&screen.observation, width);
            if screen.observation["emptyMount"] == true {
                if empty_since.get_or_insert_with(Instant::now).elapsed() >= EMPTY_MOUNT_WAIT {
                    break;
                }
                continue;
            }
            empty_since = None;
            screen.settled = stable && !self.may_still_change(session, spec, &screen.observation);
            if screen.settled || started.elapsed() >= budget {
                break;
            }
        }
        if let Some(fields) = screen.observation.as_object_mut() {
            fields.remove("volatile");
        }
        Ok(screen)
    }

    /// Whether the page waits for a timer, a recent request (proxied ones too) or a required
    /// response.
    fn may_still_change(&self, session: &str, spec: &Value, observation: &Value) -> bool {
        observation["pendingTimers"].as_u64().is_some_and(|n| n > 0)
            || self.network.awaits_response(session)
            || !self
                .network
                .traffic
                .required_requests_succeeded(spec, &self.network.rules.allowed_origin)
    }
}
