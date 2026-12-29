use super::*;
use symbols::{archive, check_rows, findings, home, proof, rows, scores};

#[test]
fn both_recordings_keep_controls_and_only_three_natural_modes() -> Result {
    archive()?;
    let rows = rows()?;
    assert_eq!(rows.iter().filter(|r| r.target()).count(), 24);
    assert_eq!(rows.iter().filter(|r| r.redraw()).count(), 72);
    let scores = scores("scores.tsv")?;
    let cells = findings(&rows, &scores)?;
    assert_eq!(cells.as_object().expect("cells").len(), 3);
    assert_eq!(
        proof(&cells)?,
        fs::read_to_string(home().join("proofs.json"))?
    );
    Ok(())
}

#[test]
fn every_override_needs_matching_omissions_and_visible_effects() -> Result {
    let mut rows = rows()?;
    let mut scores = scores("scores.tsv")?;
    assert!(findings(&rows, &scores[1..]).is_err());
    scores.push(scores[0].clone());
    assert!(findings(&rows, &scores).is_err());
    scores.pop();
    for (i, row) in rows.iter().enumerate() {
        let original = scores[i].clone();
        if row.target() {
            for case in 0..5 {
                match case {
                    0 => scores[i].edges = 1,
                    1 => scores[i].square = 4 * row.scale,
                    2 => scores[i].joint = 8,
                    3 => scores[i].removed = "wrong".into(),
                    _ => scores[i].native = 2 * original.joint,
                }
                assert!(findings(&rows, &scores).is_err(), "{}", row.id);
                scores[i] = original.clone();
            }
        } else if row.id.ends_with("-reset") {
            scores[i].drawn = 99;
            scores[i].edges = 0;
            assert!(findings(&rows, &scores).is_err(), "{}", row.id);
            scores[i] = original;
        }
    }
    rows.retain(|r| r.scale == 1);
    assert!(check_rows(&rows).is_err());
    Ok(())
}

#[test]
fn geometry_and_pixel_checks_reject_incomplete_drawings() -> Result {
    let mut r = rows()?.remove(0);
    let mut report = json!({"open":[],"unresolved":[],"unrenderable":[],"texts":[],"boxes":[]});
    assert!(pictures::report(&r, &report).is_err());
    r.width = 5;
    r.height = 5;
    r.scale = 1;
    r.facts = json!({"width":3,"height":3});
    report["boxes"] = json!([{"id":"parent","x":0,"y":0,"width":5,"height":5},{"id":"child","x":1,"y":1,"width":3,"height":3}]);
    pictures::report(&r, &report)?;
    report["open"] = json!(["fallback"]);
    assert!(pictures::report(&r, &report).is_err());
    let white = vec![255; 100];
    let mut image = white.clone();
    for y in 1..5 {
        for x in 1..5 {
            image[(y * 5 + x) * 4] = 252;
        }
    }
    let s = pictures::measure(&r, &image, &white, &white, &white, &white)?;
    assert_eq!((s.over, s.square, s.peak, s.edges), (16, 4, 3, 0));
    image[0] = 0;
    let s = pictures::measure(&r, &image, &image, &white, &white, &white)?;
    assert_eq!((s.native, s.drawn, s.joint), (1, 1, 1));
    assert!(pictures::measure(&r, &image, &image, &white, &image, &white).is_err());
    image[3] = 0;
    assert!(pictures::measure(&r, &image, &white, &white, &white, &white).is_err());
    Ok(())
}

#[test]
fn metric_publication_is_complete_and_scoped() -> Result {
    let original = read(root().join("adapters/render-gpui/fixtures/platform-verdicts.json"))?;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("ledger.json");
    for (name, count) in [("appkit-values", 60), ("mac-catalyst-attributed-text", 20)] {
        let host = metrics::Host::load(name)?;
        let data = host.archived()?;
        let findings = host.ledger(&data, None)?;
        assert_eq!(findings.len(), count);
        assert_eq!(data.lines().count(), count * 4 + 1);
        let mut copy = original.clone();
        let variant = format!("{name}@metrics");
        copy["hosts"]
            .as_object_mut()
            .expect("hosts")
            .remove(&variant);
        for cell in findings.keys() {
            copy["cells"]
                .as_object_mut()
                .expect("cells")
                .remove(&format!("{variant} {cell}"));
            copy["series"]
                .as_object_mut()
                .expect("series")
                .remove(&format!("{name} {cell}"));
        }
        write(&path, &copy)?;
        let lines: Vec<_> = data.lines().collect();
        let short = lines[..lines.len() - 1].join("\n");
        assert!(host.ledger(&short, Some(&path)).is_err());
        assert_eq!(read(&path)?, copy);
        assert!(
            host.validate(&format!("{}\n{}", data.trim_end(), lines[1]))
                .is_err()
        );
        assert!(
            host.validate(
                &lines
                    .iter()
                    .filter(|l| !l.contains("-2\t"))
                    .copied()
                    .collect::<Vec<_>>()
                    .join("\n")
            )
            .is_err()
        );
        for (index, wrong) in [
            (0, "390x844-3"),
            (1, "width"),
            (2, "unknown"),
            (3, "NaN"),
            (4, "0"),
            (5, "8"),
            (6, "8"),
            (7, "8"),
            (6, "Infinity"),
            (6, "99999"),
        ] {
            let mut fields: Vec<_> = lines[1].split('\t').collect();
            fields[index] = wrong;
            assert!(
                host.validate(&data.replacen(lines[1], &fields.join("\t"), 1))
                    .is_err()
            );
        }
        host.ledger(&data, Some(&path))?;
        assert_eq!(read(&path)?, original);
        assert_eq!(
            fs::read(&path)?,
            fs::read(root().join("adapters/render-gpui/fixtures/platform-verdicts.json"))?
        );
    }
    let apple = metrics::Host::load("appkit-values")?;
    let catalyst = metrics::Host::load("mac-catalyst-attributed-text")?;
    assert!(apple.validate(&catalyst.archived()?).is_err());
    assert!(catalyst.validate(&apple.archived()?).is_err());
    Ok(())
}
