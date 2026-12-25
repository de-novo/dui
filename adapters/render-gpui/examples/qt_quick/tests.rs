use super::cases::SCREENS;
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn each_tile_omits_one_registered_input_from_both_consumers() {
    let rules: Value = serde_json::from_str(include_str!("../../../../rules/input/native.v1.json"))
        .expect("registry");
    for screen in SCREENS {
        let inputs = screen.inputs();
        if !screen.layers {
            assert_eq!(inputs.iter().collect::<BTreeSet<_>>().len(), inputs.len());
        }
        let (base, data) = screen.scene(false);
        let (omit, control) = screen.scene(true);
        let mut removed = BTreeSet::new();
        for (index, name) in inputs.iter().enumerate() {
            let path = format!("Item.{name}");
            assert!(
                rules["entries"]
                    .as_array()
                    .expect("entries")
                    .iter()
                    .any(|r| r["input"] == format!("Qt/{path}"))
            );
            let before = &data["children"][index];
            let after = &control["children"][index];
            let mut count = 0;
            for (n, item) in before["children"]
                .as_array()
                .expect("items")
                .iter()
                .enumerate()
            {
                let values = |v: &Value| {
                    v["facts"]
                        .as_array()
                        .expect("facts")
                        .iter()
                        .map(|f| (f["path"].clone(), f["value"].clone()))
                        .collect::<Vec<_>>()
                };
                let mut facts = values(item);
                if let Some(i) = facts.iter().position(|(p, _)| p == &path) {
                    let fact = &item["facts"][i];
                    let line = fact["from"]["location"]["line"].as_u64().expect("line") as usize;
                    assert_eq!(
                        base.qml.lines().nth(line - 1),
                        fact["from"]["text"].as_str()
                    );
                    removed.insert(line);
                    facts.remove(i);
                    count += 1;
                }
                assert_eq!(values(&after["children"][n]), facts);
            }
            assert_eq!(count, 1, "{name}");
        }
        let retained = base
            .qml
            .lines()
            .enumerate()
            .filter_map(|(i, line)| (!removed.contains(&(i + 1))).then_some(line));
        assert!(retained.eq(omit.qml.lines()));
    }
}
