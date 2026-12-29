//! Index the first bounded replay fixture separately from measured CSS support.
//! Registering an expectation cannot change a support verdict.
use super::{Result, Set, Value, fs, json};
use sha2::{Digest, Sha256};

const FIXTURE: &str = "fixtures/state-replay";
const COMMAND: &str = "cargo test --locked -p dui --test browserless_expand_cli --test exploration_deadlines exploration::";
const TEST: &str = "crates/dui/tests/browserless_expand_cli/exploration.rs";
const SERVED_TEST: &str = "crates/dui/tests/browserless_expand_cli/exploration/live.rs";

const REFRESH_TEST: &str = "crates/dui/tests/browserless_expand_cli/exploration/live/refresh.rs";

pub(super) fn catalog() -> Result<Value> {
    const CLIENTS: [&str; 8] = [
        "cached", "choices", "keyboard", "targets", "pointer", "history", "variants", "schedule",
    ];
    let mut digest = Sha256::new();
    for member in [
        "index.html",
        "catalog.built.css",
        "client.ts",
        "refresh.html",
        "refresh.ts",
        "details.ts",
        "inputs.json",
        "cases.json",
        "graph-expected.json",
    ]
    .into_iter()
    .map(String::from)
    .chain(CLIENTS.into_iter().flat_map(|name| {
        [".html", ".ts", ".json", "-expected.json", ".built.css"]
            .into_iter()
            .map(move |suffix| format!("{name}{suffix}"))
            .filter(|file| {
                !file.ends_with(".built.css") || std::path::Path::new(FIXTURE).join(file).is_file()
            })
    })) {
        let bytes = fs::read(format!("{FIXTURE}/{member}"))?;
        digest.update(member.as_bytes());
        digest.update((bytes.len() as u64).to_be_bytes());
        digest.update(bytes);
    }
    let reference: Value =
        serde_json::from_slice(&fs::read("scripts/platforms/reference/web-inputs.v1.json")?)?;
    let manifest: Value = serde_json::from_slice(&fs::read(format!("{FIXTURE}/cases.json"))?)?;
    let inputs: Value = serde_json::from_slice(&fs::read(format!("{FIXTURE}/inputs.json"))?)?;
    let actions = inputs["states"]["default"]["execution"]["replay"]["steps"]
        .as_array()
        .ok_or("missing plan")?;
    if !fs::read_to_string(TEST)?.contains("fn replay_cases_match_the_matrix_at_both_sizes()") {
        return Err("missing replay regression".into());
    }
    let examples = CLIENTS
        .into_iter()
        .map(|name| -> Result<_> {
            let plan: Value = serde_json::from_slice(&fs::read(format!("{FIXTURE}/{name}.json"))?)?;
            let expected: Value =
                serde_json::from_slice(&fs::read(format!("{FIXTURE}/{name}-expected.json"))?)?;
            let test = format!("crates/dui/tests/browserless_expand_cli/exploration/{name}.rs");
            if !fs::read_to_string(&test)?.contains("#[test]") {
                return Err(format!("missing replay regression for {name}").into());
            }
            Ok(Example {
                name,
                plan,
                expected,
                test,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let rows = rows(&manifest, actions, &examples)?;
    let graph: Value =
        serde_json::from_slice(&fs::read(format!("{FIXTURE}/graph-expected.json"))?)?;
    let regression = "crates/dui/tests/browserless_expand_cli/exploration/graph.rs";
    if !fs::read_to_string(regression)?
        .contains("fn select_each_visit_and_verify_the_original_component_location")
    {
        return Err("missing selected visit regression".into());
    }
    let selected = manifest["cases"]
        .as_array()
        .ok_or("missing cases")?
        .iter()
        .filter(|case| case.get("selection").is_some())
        .collect::<Vec<_>>();
    let [case] = selected.as_slice() else {
        return Err("expected one selected visit".into());
    };
    if case["id"] != "graph"
        || case["selection"] != graph["selection"]
        || case["result"] != graph["text"]
        || case["fixture"] != graph["fixture"]
        || rows.iter().filter(|row| row["test"] == regression).count() != 2
    {
        return Err("inconsistent selected visit reference".into());
    }
    if rows.iter().any(|row| row["server"] == true)
        && !fs::read_to_string(SERVED_TEST)?.contains("fn served_paths_match_a_clean_run")
    {
        return Err("missing served replay regression".into());
    }
    if rows.iter().any(|row| row["test"] == REFRESH_TEST)
        && !fs::read_to_string(REFRESH_TEST)?.contains("fn refresh_only_the_affected_branch")
    {
        return Err("missing live refresh regression".into());
    }
    Ok(json!({
        "platform":"web", "webref":reference["webref"]["commit"],
        "fixture":FIXTURE, "fixtureSha256":format!("{:x}",digest.finalize()),
        "test":TEST,"command":COMMAND,"rows":rows,
    }))
}

struct Example {
    name: &'static str,
    plan: Value,
    expected: Value,
    test: String,
}

fn rows(manifest: &Value, actions: &[Value], examples: &[Example]) -> Result<Vec<Value>> {
    if manifest["version"] != 1 || manifest["viewports"] != json!([[390, 844], [1440, 920]]) {
        return Err("expected both replay viewports and version 1".into());
    }
    let mut rows = vec![];
    let mut ids = Set::new();
    for case in manifest["cases"].as_array().ok_or("missing replay cases")? {
        let name = case["id"].as_str().ok_or("missing replay name")?;
        if name.is_empty()
            || !name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
            || !ids.insert(name)
        {
            return Err(format!("invalid or duplicate replay name {name}").into());
        }
        let example = case
            .get("fixture")
            .map(|source| {
                examples
                    .iter()
                    .find(|example| example.name == source)
                    .ok_or("unknown replay fixture")
            })
            .transpose()?;
        let selection = case.get("selection");
        if let Some(address) = selection
            && (example.is_none()
                || address["replay"] != "r0"
                || address["visit"].as_u64().is_none_or(|visit| {
                    !case["steps"]
                        .as_array()
                        .is_some_and(|steps| visit <= steps.len() as u64)
                }))
        {
            return Err("invalid catalog visit".into());
        }
        let actions = if let Some(example) = example {
            if (selection.is_none() && example.expected["text"] != case["result"])
                || case["server"] == true
            {
                return Err("inconsistent replay expectation".into());
            }
            example.plan["states"]["default"]["execution"]["replay"]["steps"]
                .as_array()
                .ok_or("missing example steps")?
        } else {
            actions
        };
        let mut plan = vec![];
        for step in case["steps"]
            .as_array()
            .ok_or("missing action references")?
        {
            let action = step
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|n| actions.get(n))
                .ok_or("dangling action reference")?;
            let kind = action["kind"].as_str().ok_or("missing action kind")?;
            let target = action["targetId"].as_str().ok_or("missing control")?;
            plan.push(match kind {
                "select" | "deselect" => format!(
                    "{kind} {target} {}",
                    action["optionId"].as_str().ok_or("missing option ID")?
                ),
                "back" | "forward" if target == "history" => kind.to_owned(),
                "gesture" => {
                    let g = &action["gesture"];
                    let key = g["kind"].as_str().ok_or("missing gesture")?;
                    match key {
                        "drag" => format!(
                            "drag {target} {} {}",
                            g["to"].as_str().ok_or("missing destination")?,
                            g["moves"].as_u64().ok_or("missing movement count")?
                        ),
                        "scroll" => format!(
                            "scroll {target} {}",
                            g["delta"].as_i64().ok_or("missing scroll delta")?
                        ),
                        "resize" => format!(
                            "resize {target} {}x{}",
                            g["width"].as_u64().ok_or("missing width")?,
                            g["height"].as_u64().ok_or("missing height")?
                        ),
                        "hover" | "leave" | "press" | "release" | "cancel" | "touch" => {
                            format!("{key} {target}")
                        }
                        _ => return Err("unrecognized gesture".into()),
                    }
                }
                "key" => {
                    let stroke = &action["stroke"];
                    let mut label = format!("key {target} ");
                    for (flag, prefix) in [
                        ("ctrl", "Ctrl+"),
                        ("alt", "Alt+"),
                        ("shift", "Shift+"),
                        ("meta", "Meta+"),
                    ] {
                        if stroke[flag] == true {
                            label.push_str(prefix);
                        }
                    }
                    label.push_str(stroke["key"].as_str().ok_or("missing key")?);
                    label
                }
                _ => format!("{kind} {target}"),
            });
        }
        // The catalog indexes the actions that reached the selected screen.
        // Later steps only serve to distinguish it from the terminal visit.
        if let Some(address) = selection {
            plan.truncate(address["visit"].as_u64().ok_or("missing visit")? as usize);
        }
        for viewport in manifest["viewports"]
            .as_array()
            .ok_or("missing viewports")?
        {
            let id = format!("web.catalog.{name}.{}x{}", viewport[0], viewport[1]);
            let mut row = json!({
                "caseId": id, "session":case["session"], "viewport":viewport,
                "actions":plan, "expectedText":case["result"], "status":"unverified",
            });
            if let Some(example) = example {
                row["test"] = json!(example.test);
            }
            if selection.is_some() {
                row["test"] = json!("crates/dui/tests/browserless_expand_cli/exploration/graph.rs");
            }
            if case["server"] == true {
                row["server"] = json!(true);
                row["test"] = json!(match name {
                    "live" => SERVED_TEST,
                    "refresh" => REFRESH_TEST,
                    _ => return Err(format!("no served replay regression for {name}").into()),
                });
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_ids_and_dangling_actions_are_errors() {
        let plan = [json!({"kind":"input","targetId":"query","sampleId":"term","value":"omit"})];
        let case = json!({"id":"edit","session":"guest","steps":[0],"result":"Ready"});
        let mut manifest = json!({"version":1,"viewports":[[390,844],[1440,920]],"cases":[case]});
        let registered = rows(&manifest, &plan, &[]).expect("rows");
        assert_eq!(registered.len(), 2);
        assert!(!json!(registered).to_string().contains("omit"));
        manifest["cases"] = json!([case, case]);
        assert!(rows(&manifest, &plan, &[]).is_err());
        manifest["cases"] = json!([case]);
        manifest["cases"][0]["steps"] = json!([1]);
        assert!(rows(&manifest, &plan, &[]).is_err());
    }
}
