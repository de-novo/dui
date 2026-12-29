//! A replay can publish only the complete, ordered set of SDK comparisons.
use super::*;
use std::process::Command;
const UNITS: [&str; 10] = [
    "ch", "ex", "cap", "ic", "lh", "rch", "rex", "rcap", "ric", "rlh",
];
const VIEWS: [&str; 4] = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const HEADER: &str =
    "viewport\tproperty\tunit\tbasis\tvalue\talternate\tomissionMarks\talternateMarks";
const LEDGER: &str = "adapters/render-gpui/fixtures/platform-verdicts.json";
pub(super) struct Host {
    entry: Value,
    home: PathBuf,
    controls: BTreeMap<String, (String, f64)>,
}
type Findings = BTreeMap<String, String>;
impl Host {
    pub(super) fn load(host: &str) -> Result<Self> {
        let (manifest, archive) = match host {
            "appkit-values" => ("apple", "apple-metrics"),
            "mac-catalyst-attributed-text" => ("catalyst", "apple-text-metrics"),
            _ => return Err("unknown Apple metric host".into()),
        };
        let mut entry = read(root().join(format!(
            "adapters/render-gpui/scripts/metric-lengths/{manifest}.json"
        )))?;
        require!(entry["host"] == host, "wrong metric host");
        let groups = entry
            .as_object_mut()
            .and_then(|o| o.remove("groups"))
            .ok_or("missing groups")?;
        let mut controls = BTreeMap::new();
        for group in groups.as_array().ok_or("invalid groups")? {
            let picture = group["picture"].as_str().ok_or("missing picture")?;
            for (key, n) in group["controls"].as_object().ok_or("missing controls")? {
                require!(
                    controls
                        .insert(
                            key.clone(),
                            (picture.to_owned(), n.as_f64().ok_or("invalid amount")?)
                        )
                        .is_none(),
                    "duplicate control"
                );
            }
        }
        require!(!controls.is_empty(), "empty controls");
        Ok(Self {
            entry,
            home: evidence(archive),
            controls,
        })
    }

    pub(super) fn archived(&self) -> Result<String> {
        Ok(fs::read_to_string(self.home.join("scores.tsv"))?)
    }
    pub(super) fn validate(&self, data: &str) -> Result<Findings> {
        let mut seen = BTreeSet::new();
        let mut findings = Findings::new();
        let mut lines = data.trim_end().lines();
        require!(lines.next() == Some(HEADER), "invalid metric header");
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            let [
                view,
                key,
                unit,
                basis,
                value,
                alternate,
                omission,
                difference,
            ] = fields.as_slice()
            else {
                return Err("invalid metric fields".into());
            };
            let (picture, amount) = self.controls.get(*key).ok_or("foreign Apple property")?;
            require!(
                VIEWS.contains(view) && UNITS.contains(unit) && seen.insert((*view, *key, *unit)),
                "unexpected or duplicate case"
            );
            let basis = basis.parse::<f64>()?;
            let value = value.parse::<f64>()?;
            let alternate = alternate.parse::<f64>()?;
            require!(
                basis.is_finite()
                    && basis > 0.
                    && value.is_finite()
                    && value != 0.
                    && alternate.is_finite()
                    && alternate != value
                    && value == amount / basis
                    && alternate == amount * 2. / basis,
                "incorrect metric conversion"
            );
            for field in [omission, difference] {
                let n = field.parse::<u64>()?;
                require!(
                    (9..=9_007_199_254_740_991).contains(&n),
                    "invalid metric effect"
                );
            }
            findings.insert(
                format!("style.{key}=length:{unit}"),
                format!("same picture as the proven {picture} (light) with {amount} dp"),
            );
        }
        require!(
            seen.len() == self.controls.len() * VIEWS.len() * UNITS.len(),
            "incomplete proof"
        );
        require!(
            data.trim_end()
                .lines()
                .eq(self.archived()?.trim_end().lines()),
            "stale SDK scores"
        );
        let web = read(root().join("rules/render/web.json"))?;
        let gaps: BTreeSet<_> = web["cells"]
            .as_array()
            .ok_or("missing cells")?
            .iter()
            .filter(|r| r["status"] == "unsupported" && r["reason"] == "no-official-renderer-proof")
            .filter_map(|r| r["cell"].as_str())
            .collect();
        for cell in findings.keys() {
            require!(
                gaps.contains(cell.as_str()),
                format!("not a host evidence gap: {cell}")
            );
        }
        Ok(findings)
    }
    pub(super) fn ledger(&self, data: &str, destination: Option<&Path>) -> Result<Findings> {
        let findings = self.validate(data)?;
        let host = self.entry["host"].as_str().ok_or("missing host")?;
        let variant = format!("{host}@metrics");
        let prefix = format!("{variant} ");
        let default = root().join(LEDGER);
        let file = destination.unwrap_or(&default);
        let mut ledger = if file.try_exists()? {
            read(file)?
        } else {
            json!({"hosts":{},"cells":{}})
        };
        let original = ledger.clone();
        ledger["hosts"][&variant] = self.entry.clone();
        ledger["cells"]
            .as_object_mut()
            .ok_or("invalid ledger")?
            .retain(|k, _| !k.starts_with(&prefix));
        for (cell, note) in &findings {
            ledger["cells"][format!("{prefix}{cell}")] = json!(note);
            let mut views = json!({});
            for view in VIEWS {
                views[format!("{}x", view.replace('-', "@"))] = json!("equal");
            }
            ledger["series"][format!("{host} {cell}")] = views;
        }
        if destination.is_some() {
            #[derive(serde::Deserialize, serde::Serialize)]
            struct Entry {
                host: String,
                source: String,
                options: Vec<String>,
                #[serde(flatten)]
                extra: BTreeMap<String, Value>,
            }
            #[derive(serde::Serialize)]
            struct Ledger<'a> {
                hosts: BTreeMap<String, Entry>,
                cells: &'a Value,
                series: &'a Value,
            }
            write(
                file,
                &Ledger {
                    hosts: serde_json::from_value(ledger["hosts"].clone())?,
                    cells: &ledger["cells"],
                    series: &ledger["series"],
                },
            )?;
        } else {
            require!(original == ledger, "stale Apple metric ledger");
        }
        Ok(findings)
    }
}

pub(super) fn run(args: &[String]) -> Result {
    let [target, out, tool, filter, destination, node, ..] = args else {
        return Err("missing metric arguments".into());
    };
    let host = Host::load(target)?;
    require!(
        filter.is_empty() || host.controls.values().any(|(p, _)| p == filter),
        "unknown metric picture"
    );
    require!(
        destination.is_empty() || filter.is_empty(),
        "cannot publish a filtered run"
    );
    require!(args.len() == 6, "use the committed SDK inputs");
    let out = Path::new(out);
    let invoke = |name: &str, test: bool| -> Result {
        let mut command = Command::new(node);
        command.current_dir(root());
        if test {
            command.arg("--test");
        }
        command.arg(host.home.join(name));
        if !test {
            command.arg(tool).arg(out);
        }
        require!(command.status()?.success(), format!("{name} failed"));
        Ok(())
    };
    let mut files = vec!["images.tsv"];
    if target == "appkit-values" {
        invoke("inputs.test.mts", true)?;
        invoke("sizing.mts", false)?;
    } else {
        files.extend(["fractions.tsv", "findings.json", "scores.tsv"]);
    }
    invoke("check.mts", false)?;
    for name in files {
        require!(
            fs::read(out.join(name))? == fs::read(host.home.join(name))?,
            format!("stale SDK comparison {name}")
        );
    }
    let mut findings = host.ledger(
        &fs::read_to_string(out.join("scores.tsv"))?,
        (!destination.is_empty()).then(|| Path::new(destination)),
    )?;
    if !filter.is_empty() {
        findings.retain(|_, v| v.starts_with(&format!("same picture as the proven {filter} (")));
    }
    write(out.join("equivalences.json"), &findings)
}
