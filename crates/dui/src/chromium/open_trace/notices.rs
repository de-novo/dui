//! Observe direct text children of #status in CDP delivery order.
use std::collections::BTreeSet;

use serde_json::Value;

const LIMIT: usize = 8192;

#[derive(Default)]
pub(in crate::chromium) struct Notices {
    target: Option<u64>,
    text: BTreeSet<u64>,
    messages: Vec<String>,
}

impl Notices {
    // Keep the trace across documents, but never reuse document-local node IDs.
    pub(in crate::chromium) fn arm(&mut self, node: u64) {
        self.target = (node != 0).then_some(node);
        self.text.clear();
    }

    pub(in crate::chromium) fn messages(&self) -> &[String] {
        &self.messages
    }

    pub(in crate::chromium) fn observe(&mut self, message: &Value) -> Result<(), String> {
        let Some(target) = self.target else {
            return Ok(());
        };
        let p = &message["params"];
        match message["method"].as_str() {
            Some("DOM.documentUpdated") => self.arm(0),
            Some("DOM.setChildNodes") if p["parentId"] == target => {
                self.text.clear();
                for node in p["nodes"].as_array().ok_or("missing status children")? {
                    self.track(node)?;
                }
            }
            Some("DOM.childNodeInserted") if p["parentNodeId"] == target => {
                let node = &p["node"];
                if self.track(node)? {
                    self.record(&node["nodeValue"])?;
                }
            }
            Some("DOM.characterDataModified")
                if p["nodeId"]
                    .as_u64()
                    .is_some_and(|id| self.text.contains(&id)) =>
            {
                self.record(&p["characterData"])?;
            }
            Some("DOM.childNodeRemoved") if p["nodeId"] == target => self.arm(0),
            Some("DOM.childNodeRemoved") if p["parentNodeId"] == target => {
                self.text.remove(
                    &p["nodeId"]
                        .as_u64()
                        .ok_or("missing removed status child ID")?,
                );
            }
            _ => {}
        }
        Ok(())
    }

    fn track(&mut self, node: &Value) -> Result<bool, String> {
        if node["nodeType"] != 3 {
            return Ok(false);
        }
        if self.text.len() >= LIMIT {
            return Err("too many status text nodes".into());
        }
        self.text.insert(
            node["nodeId"]
                .as_u64()
                .ok_or("missing status text node ID")?,
        );
        Ok(true)
    }

    fn record(&mut self, value: &Value) -> Result<(), String> {
        let text = value.as_str().ok_or("missing status text")?;
        if self.messages.len() >= LIMIT {
            return Err("too many status messages".into());
        }
        self.messages.push(text.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Notices;
    use serde_json::json;

    fn insert(parent: u64, id: u64, value: &str) -> serde_json::Value {
        json!({"method":"DOM.childNodeInserted","params":{"parentNodeId":parent,
            "node":{"nodeId":id,"nodeType":3,"nodeValue":value}}})
    }

    fn change(id: u64) -> serde_json::Value {
        json!({"method":"DOM.characterDataModified","params":{"nodeId":id,"characterData":"Ready"}})
    }

    #[test]
    fn records_even_immediately_replaced_text() -> Result<(), String> {
        let mut notices = Notices::default();
        notices.arm(1);
        notices.observe(&insert(1, 2, "Copied"))?;
        notices.observe(
            &json!({"method":"DOM.childNodeRemoved","params":{"parentNodeId":1,"nodeId":2}}),
        )?;
        notices.observe(&insert(1, 3, "Ready"))?;
        assert_eq!(notices.messages(), ["Copied", "Ready"]);
        Ok(())
    }

    #[test]
    fn seed_is_silent_and_only_live_status_text_can_change() -> Result<(), String> {
        let mut notices = Notices::default();
        notices.arm(1);
        notices.observe(&json!({"method":"DOM.setChildNodes","params":{"parentId":1,
            "nodes":[{"nodeId":2,"nodeType":3,"nodeValue":"Old"},{"nodeId":3,"nodeType":8}]}}))?;
        notices.observe(&insert(9, 4, "Other"))?;
        notices.observe(&change(4))?;
        notices.observe(&change(3))?;
        assert!(notices.messages().is_empty());
        notices.observe(&change(2))?;
        notices.observe(
            &json!({"method":"DOM.childNodeRemoved","params":{"parentNodeId":1,"nodeId":2}}),
        )?;
        notices.observe(&change(2))?;
        assert_eq!(notices.messages(), ["Ready"]);
        Ok(())
    }

    #[test]
    fn navigation_and_rearming_forget_node_ids() -> Result<(), String> {
        let mut notices = Notices::default();
        notices.arm(1);
        notices.observe(&insert(1, 2, "First"))?;
        notices.observe(&json!({"method":"DOM.documentUpdated"}))?;
        notices.observe(&insert(1, 2, "Stale"))?;
        notices.arm(5);
        notices.observe(&insert(5, 6, "Second"))?;
        notices.arm(7);
        notices.observe(&change(6))?;
        notices.observe(&insert(5, 8, "Stale"))?;
        assert_eq!(notices.messages(), ["First", "Second"]);
        Ok(())
    }
}
