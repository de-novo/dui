use crate::{
    Fixture, Result,
    Transport::{Cli, Mcp},
    controls, find,
    live::{BUTTON, Session},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, process::Command, time::Instant};

const SAMPLES: usize = 30;

fn version(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(format!("{program} {args:?} failed: {out:?}").into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn cpu() -> Option<String> {
    if cfg!(target_os = "macos") {
        return version("sysctl", &["-n", "machdep.cpu.brand_string"]).ok();
    }
    fs::read_to_string("/proc/cpuinfo")
        .ok()?
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key.trim() == "model name").then(|| value.trim().to_owned())
        })
}

fn percentiles(samples: &mut [f64; SAMPLES]) -> Result<(f64, f64)> {
    if samples.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return Err("expected positive finite edit timings".into());
    }
    samples.sort_by(f64::total_cmp);
    let rank = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1];
    Ok((rank(50), rank(95)))
}

pub fn reopen(fixture: &Fixture, mut opening: Value, previous: &Value) -> Result {
    opening["requestId"] = json!("second-open");
    let start = Instant::now();
    let mut session = Session::open(fixture, &opening, Mcp)?;
    let cold = start.elapsed().as_secs_f64() * 1000.0;
    assert_ne!(session.id, *previous);
    assert_eq!(session.opened["revision"], 0);
    let inspected = session.call(json!({"op":"inspect"}), Cli, None)?;
    let items = controls(&inspected)?;
    assert_eq!(items.iter().filter(|c| c["label"] == "open").count(), 2);
    let menu = find(items, "open", |c| c["value"] == false)?;
    find(items, "open", |c| c["value"] == true)?;
    let launches = &session.opened["launches"];
    assert_eq!(*launches, json!({"hostBuilds":1,"browserLaunches":1}));
    let mut counts = launches.clone();
    let mut times = [0.0; SAMPLES];
    for (i, sample) in times.iter_mut().enumerate() {
        let value = i % 2 == 0;
        let text = if value { "Close" } else { "Open" };
        let result = session.call(
            json!({
                "op":"set","slot":menu["slot"],"instance":menu["instance"],"value":value,
                "expectedRevision":i,"requestId":format!("benchmark-{i}"),
                "expect":{"selector":BUTTON,"text":text}
            }),
            Cli,
            None,
        )?;
        assert_eq!(result["status"], "verified", "{result}");
        assert_eq!(result["observedValue"], value);
        *sample = result["elapsedMs"].as_f64().ok_or("missing elapsedMs")?;
        counts = result["launches"].clone();
        assert_eq!(counts, *launches);
    }
    let (p50, p95) = percentiles(&mut times)?;
    let digest = |name: &str| -> Result<String> {
        Ok(format!(
            "{:x}",
            Sha256::digest(fs::read(fixture.project.join(name))?)
        ))
    };
    let mut report = session.opened["environment"].clone();
    let fields = report.as_object_mut().ok_or("missing environment")?;
    if let Some(model) = cpu() {
        fields.insert("cpu".into(), json!(model));
    }
    let mut warm = json!({});
    for key in ["hostBuilds", "browserLaunches"] {
        let total = counts[key].as_u64().ok_or("missing final count")?;
        let initial = launches[key].as_u64().ok_or("missing cold count")?;
        warm[key] = json!(total - initial);
    }
    let metrics = json!({
        "fixture":"replay/inspect","sourceSha256":digest("main.tsx")?,
        "lockSha256":digest("package-lock.json")?,"node":version("node",&["--version"])?,
        "osRelease":version("uname",&["-r"])?,"coldOpenMs":cold,"samples":times.len(),
        "p50Ms":p50,"p95Ms":p95,"cold":launches,"warm":warm
    });
    fields.extend(metrics.as_object().ok_or("invalid metrics")?.clone());
    println!("{report}");
    session.close()
}

#[test]
fn nearest_rank_keeps_the_thirtieth_sample_and_rejects_invalid_times() -> Result {
    let mut times = std::array::from_fn(|i| (SAMPLES - i) as f64);
    assert_eq!(percentiles(&mut times)?, (15.0, 29.0));
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        times[29] = bad;
        assert!(percentiles(&mut times).is_err());
    }
    Ok(())
}
