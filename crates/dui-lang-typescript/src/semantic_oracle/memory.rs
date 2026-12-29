//! The host reports its own RSS. Rust samples descendants within the request budget.
//! Only a total crosses the TypeOracle boundary, never the raw process list.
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

// Drain stdout concurrently so a full pipe cannot stall the deadline. A failed
// or oversized process listing leaves only Node's own RSS, as on Windows.
fn process_table(deadline: std::time::Instant) -> Option<String> {
    use std::{
        io::Read,
        process::{Command, Stdio},
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    if cfg!(windows) || Instant::now() >= deadline {
        return None;
    }
    let end = deadline.min(Instant::now() + Duration::from_secs(1));
    let mut child = Command::new("ps")
        .args(["-eo", "pid=,ppid=,rss="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take().expect("piped ps output");
    let (sender, receiver) = mpsc::channel();
    const LIMIT: u64 = 1024 * 1024;
    thread::spawn(move || {
        let mut table = String::new();
        if stdout.take(LIMIT + 1).read_to_string(&mut table).is_ok()
            && table.len() <= LIMIT as usize
        {
            let _ = sender.send(table);
        }
    });
    let table = receiver
        .recv_timeout(end.saturating_duration_since(Instant::now()))
        .ok();
    while table.is_some() && Instant::now() < end {
        match child.try_wait() {
            Ok(Some(status)) => return table.filter(|_| status.success()),
            Ok(None) => thread::sleep(Duration::from_millis(1)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[derive(Default)]
pub(super) struct Samples {
    last: u64,
}

impl Samples {
    pub(super) fn observe(
        &mut self,
        root: Option<u32>,
        raw: &mut serde_json::Value,
        deadline: std::time::Instant,
    ) {
        if let Some(rss) = raw["rss"].as_u64() {
            let descendants = root
                .and_then(|pid| process_table(deadline).map(|table| descendant_bytes(pid, &table)));
            self.last = rss.saturating_add(descendants.unwrap_or_default());
        }
        raw["memoryBytes"] = self.last.into();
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
        let deadline = std::time::Instant::now();
        let mut warm = json!({"rss":11});
        samples.observe(Some(2), &mut warm, deadline);
        assert_eq!(warm["memoryBytes"], 11);
        let mut cached = json!({});
        samples.observe(Some(2), &mut cached, deadline);
        assert_eq!(cached["memoryBytes"], 11);
        let mut health = json!({"rss":5});
        samples.observe(Some(2), &mut health, deadline);
        assert_eq!(health["memoryBytes"], 5);
    }
}
