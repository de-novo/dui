//! Secondary dispatch tables keyed by exact platform and path. An input
//! listed in one still has its original assessment in the style registry.
use super::{Deserialize, Map, Result, fs};

#[derive(Deserialize)]
struct Surroundings {
    platforms: Map<String, Platform>,
}

#[derive(Deserialize)]
struct Platform {
    rules: Vec<Rule>,
    values: Map<String, ValueRule>,
}

#[derive(Deserialize)]
struct Rule {
    by: String,
    inputs: Vec<String>,
}

#[derive(Deserialize)]
struct ValueRule {
    by: String,
}

#[derive(Deserialize)]
struct Drawing {
    entries: Vec<Command>,
}

#[derive(Deserialize)]
struct Command {
    input: String,
    op: String,
}

pub(super) type Consumers = Map<String, Map<String, String>>;

pub(super) fn read() -> Result<Consumers> {
    index(
        serde_json::from_slice(&fs::read("rules/input/native-surroundings.v1.json")?)?,
        serde_json::from_slice(&fs::read("rules/input/drawing.v1.json")?)?,
    )
}

fn index(surroundings: Surroundings, drawing: Drawing) -> Result<Consumers> {
    let mut rules = Consumers::new();
    let mut add = |id: String, table: &str, operation: String| -> Result {
        if rules
            .entry(id.clone())
            .or_default()
            .insert(table.into(), operation)
            .is_some()
        {
            return Err(format!("duplicate {table} operation for {id}").into());
        }
        Ok(())
    };
    for (platform, group) in surroundings.platforms {
        for rule in group.rules {
            for name in rule.inputs {
                add(
                    format!("{platform}/{name}"),
                    "surroundings",
                    rule.by.clone(),
                )?;
            }
        }
        for (name, rule) in group.values {
            add(format!("{platform}/{name}"), "surroundingValue", rule.by)?;
        }
    }
    for command in drawing.entries {
        add(command.input, "drawing", command.op)?;
    }
    Ok(rules)
}

#[test]
fn keeps_operations_on_their_exact_input_ids() -> Result {
    use serde_json::{from_value, json};
    let rules = index(
        from_value(json!({"platforms":{"Qt":{
            "rules":[{"by":"anchors","inputs":["Item.anchors"],"gives":"Item.width"}],
            "values":{"Item.easing":{"by":"curve"}}
        }}}))?,
        from_value(json!({"entries":[{"input":"Qt/Item.anchors","op":"line"}]}))?,
    )?;
    assert_eq!(
        json!(rules),
        json!({
            "Qt/Item.anchors":{"surroundings":"anchors","drawing":"line"},
            "Qt/Item.easing":{"surroundingValue":"curve"}
        })
    );
    Ok(())
}
