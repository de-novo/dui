//! The host samples its own RSS and runs ps inside the service timeout.
//! Only a total crosses the TypeOracle boundary, never the raw process list.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn descendant_bytes(root: u32, table: &str) -> u64 {
    let mut children = BTreeMap::<u32, Vec<(u32, u64)>>::new();
    for line in table.lines() {
        let mut cells = line.split_ascii_whitespace();
        let (Some(pid), Some(parent), Some(kib), None) =
            (cells.next(), cells.next(), cells.next(), cells.next())
        else {
            continue;
        };
        let (Ok(pid), Ok(parent), Ok(kib)) = (pid.parse(), parent.parse(), kib.parse::<u64>())
        else {
            continue;
        };
        children.entry(parent).or_default().push((pid, kib));
    }
    let mut seen = BTreeSet::new();
    let mut pending = children.remove(&root).unwrap_or_default();
    let mut bytes = 0u64;
    while let Some((pid, kib)) = pending.pop() {
        if seen.insert(pid) {
            bytes = bytes.saturating_add(kib.saturating_mul(1024));
            pending.extend(children.remove(&pid).into_iter().flatten());
        }
    }
    bytes
}

#[derive(Default)]
pub(super) struct Samples {
    last: u64,
}

impl Samples {
    pub(super) fn normalize(&mut self, root: u32, reply: &mut Value) {
        let body = if reply.get("health").is_some() {
            &mut reply["health"]
        } else {
            reply
        };
        let Some(sample) = body
            .as_object_mut()
            .and_then(|object| object.remove("memorySample"))
        else {
            return;
        };
        if let Some(rss) = sample["rss"].as_u64() {
            let table = sample["processes"].as_str().unwrap_or("");
            self.last = rss.saturating_add(descendant_bytes(root, table));
        }
        body["memoryBytes"] = self.last.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn excludes_unrelated_processes_and_counts_one_copy_per_child() {
        assert_eq!(
            descendant_bytes(
                8,
                "1 0 1\n8 1 777\n9 8 3\n10 9 4\n10 9 4\n9 10 3\n11 1 100\n12 8 9 extra\n4 8 -5"
            ),
            7 * 1024
        );
    }
    #[test]
    fn warmup_sample_is_consumed_before_reuse_and_health_can_refresh() {
        let mut samples = Samples::default();
        let mut warm = json!({"memorySample":{"rss":11,"processes":"7 2 3"}});
        samples.normalize(2, &mut warm);
        assert_eq!(warm, json!({"memoryBytes":3083}));
        let mut cached = json!({"memorySample":null});
        samples.normalize(2, &mut cached);
        assert_eq!(warm, cached);
        let mut health = json!({"health":{"memorySample":{"rss":5}}});
        samples.normalize(2, &mut health);
        assert_eq!(health, json!({"health":{"memoryBytes":5}}));
    }
}
