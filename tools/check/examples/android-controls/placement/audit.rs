use super::*;
pub struct Group {
    pub id: String,
    input: String,
    pub exact: usize,
    pub rejected: Vec<String>,
}
fn count(v: &V) -> Result<u64> {
    v.as_u64()
        .filter(|n| *n <= 9007199254740991)
        .ok_or_else(|| "invalid pixel count".into())
}
fn digest(v: &V) -> Result<()> {
    let s = word(v)?;
    ensure!(
        s.len() == 64
            && s.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "invalid digest"
    );
    Ok(())
}
pub fn failures(row: &V) -> Result<Vec<String>> {
    let mut reasons = vec![];
    let mut add = |reason: &str| {
        if !reasons.iter().any(|r| r == reason) {
            reasons.push(reason.to_owned());
        }
    };
    let sdk = list(&row["sdk"])?;
    let all = list(&row["all"])?;
    let change = list(&row["change"])?;
    ensure!(
        sdk.len() == 3 && all.len() == 3 && change.len() == 3,
        "incomplete control"
    );
    for img in sdk {
        digest(img)?;
    }
    for (i, (a, b, reason)) in [
        (0, 1, "alternate matches original"),
        (0, 2, "omission matches original"),
        (1, 2, "omission matches alternate"),
    ]
    .into_iter()
    .enumerate()
    {
        let same = count(&change[i])? == 0;
        ensure!(
            same == (sdk[a] == sdk[b]),
            "SDK control digest disagrees with pixels"
        );
        if same {
            add(reason);
        }
    }
    for (i, m) in all.iter().enumerate() {
        if let Some(error) = m.get("error") {
            let reason = word(error)?;
            ensure!(!reason.is_empty(), "empty reason");
            add(reason);
            continue;
        }
        digest(&m["model"])?;
        digest(&m["rgba"])?;
        let diff = count(&m["diff"])?;
        let wrong = count(&m["wrong"])?;
        ensure!(
            (diff == 0) == (m["rgba"] == sdk[i])
                && (wrong == 0) == (m["rgba"] == sdk[usize::from(i == 0)]),
            "measurement digest mismatch"
        );
        ensure!(
            diff != 0 || wrong == count(&change[usize::from(i == 2)])?,
            "wrong control delta"
        );
        if !list(&m["issues"])?.is_empty() {
            add("diagnostic");
        }
        if diff != 0 {
            add("pixel mismatch");
        }
        if wrong == 0 {
            add("wrong control matches");
        }
    }
    Ok(reasons)
}
pub fn inventory(rows: &[V]) -> Result<Vec<Group>> {
    let cases = cases()?;
    ensure!(rows.len() == cases.len() * 4, "wrong window count");
    let mut groups = vec![];
    for c in cases {
        let records: Vec<_> = rows.iter().filter(|r| r["id"] == c.id).collect();
        ensure!(
            records.len() == 4 && records.iter().zip(WINDOWS).all(|(r, s)| r["key"] == key(s)),
            "missing or repeated screen {}",
            c.id
        );
        let mut rejected = vec![];
        let mut exact = 0;
        for r in records {
            for reason in failures(r)? {
                if !rejected.contains(&reason) {
                    rejected.push(reason);
                }
            }
            exact += list(&r["all"])?
                .iter()
                .filter(|m| m["diff"] == 0 && m["issues"] == json!([]))
                .count();
        }
        groups.push(Group {
            id: c.id,
            input: c.input,
            exact,
            rejected,
        });
    }
    Ok(groups)
}
pub fn regression(dir: &Path) -> Result<()> {
    let old = read(dir.join("before.json"))?;
    let results = read(dir.join("results.json"))?;
    let rows = list(&results)?;
    let groups = inventory(rows)?;
    let mut table =
        String::from("group\tXML attribute\texact of 12\tindependent\tremaining reasons\n");
    let mut passed = BTreeSet::new();
    for g in &groups {
        let (ok, why) = if g.rejected.is_empty() {
            passed.insert(g.id.as_str());
            ("yes", "-".into())
        } else {
            ("no", g.rejected.join(" / "))
        };
        table.push_str(&format!(
            "{}\t{}\t{}\t{ok}\t{why}\n",
            g.id, g.input, g.exact
        ));
    }
    ensure!(
        table == fs::read_to_string(dir.join("groups.tsv"))?,
        "placement table changed"
    );
    let mut seen = BTreeSet::new();
    let (mut before, mut after, mut improved) = (0, 0, 0);
    for item in list(&old)? {
        let key = format!("{}/{}", word(&item["key"])?, word(&item["id"])?);
        ensure!(seen.insert(key.clone()), "duplicate {key}");
        let now = rows
            .iter()
            .find(|r| r["key"] == item["key"] && r["id"] == item["id"])
            .ok_or_else(|| format!("missing {key}"))?;
        ensure!(
            item["change"] == now["change"] && list(&item["all"])?.len() == 3,
            "changed SDK control {key}"
        );
        for (old, next) in list(&item["all"])?.iter().zip(list(&now["all"])?) {
            if old.get("error").is_some() {
                ensure!(old == next, "changed rejection {key}");
                continue;
            }
            let a = count(&old["diff"])?;
            let b = count(&next["diff"])?;
            let clear = list(&old["issues"])?.is_empty();
            let clean = list(&next["issues"])?.is_empty();
            ensure!(b <= a && (!clear || clean), "regression {key}");
            before += usize::from(a == 0 && clear);
            after += usize::from(b == 0 && clean);
            improved += usize::from(b < a);
        }
    }
    ensure!(seen.len() == 42 * 4 && before == 220, "changed baseline");
    for id in [
        "gravity_x_ltr",
        "gravity_x_rtl",
        "stack_ltr",
        "stack_rtl",
        "relative_end_ltr",
        "relative_end_rtl",
        "relative_baseline",
        "baseline_image",
        "baseline_boxes",
        "frame_plain",
        "frame_margins",
        "row_margins",
        "column_margins",
        "relative_alignend",
        "relative_aligntop",
    ] {
        ensure!(passed.contains(id), "unproven {id}");
    }
    println!(
        "{}",
        json!({"originalWindows":seen.len()*3,"before":before,"after":after,"improved":improved,"independent":passed.len(),"total":groups.iter().map(|g|g.exact).sum::<usize>()})
    );
    Ok(())
}
