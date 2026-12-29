//! A measurement is useful evidence even when a different clause could not be judged.

use crate::plan::Seen;
use std::process::Command;

#[derive(Default)]
pub struct Verdict {
    pub wrong: Vec<String>,
    pub missing: Vec<String>,
    pub details: Vec<String>,
    slow: bool,
}

pub struct Machine {
    pub commit: String,
    loads: Vec<f64>,
}

impl Machine {
    pub fn new() -> Self {
        let commit = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map_or_else(
                || "unknown".to_string(),
                |out| String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            );
        Self {
            commit,
            loads: Vec::new(),
        }
    }

    pub fn sample(&mut self) {
        let line = crate::load();
        let value = line
            .split("load average")
            .nth(1)
            .and_then(|rest| rest.split_once(':'))
            .and_then(|(_, s)| s.split_whitespace().next())
            .and_then(|n| n.trim_end_matches(',').parse().ok());
        self.loads.push(value.unwrap_or(f64::INFINITY));
    }

    fn calm(&self, plan: &Seen) -> bool {
        !cfg!(debug_assertions)
            && self.commit != "unknown"
            && !self.loads.is_empty()
            && self.loads.iter().all(|load| *load < plan.calm_load)
    }

    pub fn describe(&self) -> String {
        let loads = &self.loads;
        let max = loads.iter().copied().fold(0., f64::max);
        let min = loads.iter().copied().fold(max, f64::min);
        format!("{} load {min:.1}–{max:.1}", self.commit)
    }
}

impl Verdict {
    pub fn times(
        &mut self,
        kind: &str,
        samples: &mut [f64],
        limit: u64,
        machine: &Machine,
        plan: &Seen,
    ) {
        if !machine.calm(plan) {
            self.missing.push(format!(
                "{kind} timing requires release and load below {}",
                plan.calm_load
            ));
            return;
        }
        if samples.len() != crate::seen::SAMPLES {
            self.missing
                .push(format!("{kind} timing: {} samples", samples.len()));
            return;
        }
        samples.sort_by(f64::total_cmp);
        let median = samples[samples.len() / 2];
        let slowest = samples[samples.len() - 1];
        self.details.push(format!(
            "{kind} n={} median {median:.0} ms, slowest {slowest:.0} ms",
            samples.len()
        ));
        self.slow |= median > limit as f64;
    }

    pub fn outcome(&self) -> &'static str {
        if !self.wrong.is_empty() {
            "wrong"
        } else if self.slow {
            "too slow"
        } else if !self.missing.is_empty() {
            "not judged"
        } else {
            "passed"
        }
    }

    pub fn print(&self, line: u32, machine: &Machine) {
        println!("line {line}: {} ({})", self.outcome(), machine.describe());
        for detail in &self.details {
            println!("  {detail}");
        }
        for problem in &self.wrong {
            println!("  wrong: {problem}");
        }
        for clause in &self.missing {
            println!("  not judged: {clause}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_save_does_not_decide_an_unobserved_clause() {
        let mut verdict = Verdict::default();
        verdict.missing.push("state coverage".into());
        assert_eq!(verdict.outcome(), "not judged");
        verdict.slow = true;
        assert_eq!(verdict.outcome(), "too slow");
        verdict.wrong.push("wrong colour".into());
        assert_eq!(verdict.outcome(), "wrong");
    }
}
