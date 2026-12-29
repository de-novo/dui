//! Verify live comparison, comments, persistence and the new-run notice.
use super::super::super::open::progress::tab_open;
use super::{Duration, Result, Value, Visit, Workspace, controls, json, thread};
use std::time::Instant;

fn find<'a>(s: &'a Value, field: &str, expected: &str) -> Option<&'a Value> {
    s["screenThreads"]
        .as_array()?
        .iter()
        .find(|v| v[field] == expected)
}

impl Visit<'_, '_> {
    pub(super) fn comments(&mut self, workspace: &Workspace, report: &mut Value) -> Result<()> {
        let keys = workspace.keys()?;
        let after = &keys[0];
        let oldest = keys.last().ok_or("missing comparison run")?;
        let live = &workspace.url;
        self.go(&live.join(&format!("/?compare={oldest}"))?)?;
        self.wait("live comparison", |s| {
            s["activeProject"] == *after
                && s["hasDiff"] == true
                && s["writableComments"] == true
                && s["tab"] == "diff"
                && super::comparison_drawn(s)
                && s["selection"]["route"] == "/orders"
        })?;
        let diff = format!("/api/diff?before={oldest}&after={after}&pixels=0");
        if self.events()?.count(live, "GET", &diff) == 0 {
            return Err("no request for the live comparison".into());
        }
        self.frame("live-compare")?;
        controls::focus(self.page, "textarea")?;
        self.key("3")?;
        let opened = self.wait("live comments", |s| tab_open(s, "comments"))?;
        let count = opened["screenComments"]
            .as_u64()
            .ok_or("no initial comment count")?;
        if controls::attr(self.page, "#composer", "hidden")?.is_some() {
            return Err("hidden live composer".into());
        }
        controls::focus(self.page, "#comment")?;
        self.key("/")?;
        if controls::value(self.page, "#comment", "value")? != "/"
            || controls::active(self.page)? != "comment"
        {
            return Err("a slash in the composer activated another control".into());
        }
        self.key("Backspace")?;
        self.compose(
            "comment",
            &["ㅈ", "주", "주문", "주문 ", "주문 확", "주문 확인"],
        )?;
        self.composition("comment", false)?;
        let body = format!("주문 확인 {}", self.width);
        for text in ["주문 확인".to_owned(), format!(" {}", self.width)] {
            self.page.call("Input.insertText", json!({"text":text}))?;
        }
        if controls::value(self.page, "#comment", "value")? != body {
            return Err("wrong composed comment".into());
        }
        let ime = self.composition("comment", true)?;
        if self.events()?.count(live, "POST", "") != 0 {
            return Err("composition submitted a comment".into());
        }
        self.key("Enter")?;
        let added = self.wait("saved comment", |s| {
            s["screenComments"] == count + 1 && find(s, "body", &body).is_some()
        })?;
        if self.events()?.count(live, "POST", "/api/comments") != 1
            || controls::value(self.page, "#comment", "value")? != ""
        {
            return Err("expected one submission and a cleared composer".into());
        }
        let item = find(&added, "body", &body).ok_or("comment not found")?;
        let id = item["id"].as_str().ok_or("missing comment id")?;
        self.select_thread(&added, id)?;
        self.page.click("#resolve", 0)?;
        let is_resolved = |s: &Value| find(s, "id", id).is_some_and(|v| v["status"] == "resolved");
        self.wait("resolved comment", is_resolved)?;
        self.frame("live-comment")?;
        self.page.call("Page.reload", json!({}))?;
        self.wait("reloaded comparison", |s| {
            s["activeProject"] == *after
                && super::comparison_drawn(s)
                && s["tab"] == "diff"
                && s["selection"]["route"] == "/orders"
        })?;
        controls::focus(self.page, "textarea")?;
        self.key("3")?;
        self.wait("persisted resolution", |s| {
            tab_open(s, "comments") && is_resolved(s)
        })?;
        report["liveComments"] = json!({"run":after,"route":added["selection"]["route"],"body":body,
            "imeEvents":ime,"before":count,"after":added["screenComments"],"resolved":"resolved","persistedAfterReload":true});

        workspace.save()?;
        let updated = workspace.keys()?;
        if updated.len() <= keys.len() || updated[0] == *after {
            return Err("a new run was not saved".into());
        }
        let limit = Instant::now() + Duration::from_secs(15);
        loop {
            let hidden = controls::attr(self.page, "#reload", "hidden")?.is_some();
            let status = controls::value(self.page, "#status", "textContent")?;
            if !hidden
                && status
                    .as_str()
                    .is_some_and(|v| v.contains("Archive updated"))
            {
                report["reloadSignal"] = json!({"hidden":false,"status":status});
                break;
            }
            self.events()?;
            if Instant::now() >= limit {
                return Err(format!("no archive update signal: {status}").into());
            }
            thread::sleep(Duration::from_millis(150));
        }
        self.frame("live-reload")?;
        report["layout"] = controls::layout(self.page, self.width, self.height)?;
        Ok(())
    }

    fn select_thread(&mut self, added: &Value, id: &str) -> Result<()> {
        if controls::value(self.page, "#thread", "value")? == id {
            return Ok(());
        }
        // The browser's native menu handles arrows differently on macOS and
        // Linux. Type the initial letter of the next open comment's label.
        if !find(added, "id", id).is_some_and(|item| item["status"] == "open") {
            return Err("comment did not start open".into());
        }
        controls::focus(self.page, "#thread")?;
        self.page.key("o", "KeyO", 79, "o", 0)?;
        if controls::value(self.page, "#thread", "value")? != id {
            let index = controls::value(self.page, "#thread", "selectedIndex")?;
            return Err(format!("submitted thread is not selected (option {index})").into());
        }
        Ok(())
    }
}
