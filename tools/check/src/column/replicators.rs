//! An inherited color applies once in each replicator. A single tint
//! cannot qualify this cell, even if it happens to be idempotent.
use super::{Host, Proofs, Result};

const HOST: &str = "appkit-replicators";
const CELL: &str = "style.repeatedCopyColor=inherit";
const FINDING: &str = "shown in nested (light)";
const VIEWS: [&str; 4] = ["1440x920@1x", "1440x920@2x", "390x844@1x", "390x844@2x"];

fn host() -> Host {
    let source = "QuartzCore CAReplicatorLayer, .github/pr-evidence/appkit-ticks/reference.swift, offscreen macOS";
    Host {
        host: HOST.into(),
        source: source.into(),
        options: vec![],
    }
}

pub(super) fn verify(proofs: &Proofs) -> Result {
    let key = format!("{HOST} {CELL}");
    let expected = proofs.cells.get(&key).map(String::as_str) == Some(FINDING);
    let foreign = proofs.cells.keys().any(|k| {
        k != &key
            && k.split_once(' ')
                .is_some_and(|(name, cell)| name == HOST || cell == CELL)
    });
    let complete = proofs.series.get(&key).is_some_and(|views| {
        views.len() == VIEWS.len()
            && VIEWS
                .iter()
                .all(|v| views.get(*v).is_some_and(|outcome| outcome == "equal"))
    });
    if proofs.hosts.get(HOST) != Some(&host()) || !expected || foreign || !complete {
        return Err("missing or inconsistent nested replicator proof".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_picture_cannot_replace_the_two_layer_series() -> Result {
        let mut proofs = Proofs::default();
        let key = format!("{HOST} {CELL}");
        proofs.hosts.insert(HOST.into(), host());
        proofs.cells.insert(key.clone(), FINDING.into());
        assert!(verify(&proofs).is_err());
        let rows = proofs.series.entry(key.clone()).or_default();
        rows.extend(VIEWS.map(|view| (view.to_owned(), "equal".into())));
        verify(&proofs)?;
        proofs.cells.insert(
            format!("appkit-values {CELL}"),
            "shown in single (light)".into(),
        );
        assert!(verify(&proofs).is_err());
        proofs.cells.remove(&format!("appkit-values {CELL}"));
        proofs
            .series
            .entry(key.clone())
            .or_default()
            .remove(VIEWS[0]);
        assert!(verify(&proofs).is_err());
        proofs
            .series
            .entry(key.clone())
            .or_default()
            .insert("1441x920@1x".into(), "equal".into());
        assert!(verify(&proofs).is_err());
        let rows = proofs.series.entry(key).or_default();
        rows.remove("1441x920@1x");
        rows.insert(VIEWS[0].into(), "different".into());
        assert!(verify(&proofs).is_err());
        Ok(())
    }
}
