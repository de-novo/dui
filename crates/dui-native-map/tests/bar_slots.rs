use dui_native_map::{
    FactValue as F,
    content::widgets::apple::{appearance, arrange, search, top},
};

/// Calls captured from the original toolbar, appearance, search placement
/// and navigation-item tests. Preserve member order on the input side.
#[test]
fn recorded_bar_slots() {
    let cases = include_str!("bar_slots.jsonl");
    let mut failed = vec![];
    for (line, row) in cases.lines().enumerate() {
        let (op, args, want): (String, Vec<F>, F) = serde_json::from_str(row).expect("bar example");
        let get = |i: usize| args.get(i).unwrap_or(&F::Null);
        let value = get(0);
        let got = match op.as_str() {
            "barSlots" => arrange(value, get(1).text().expect("kind"), get(2)),
            "searchApart" => Some(search(
                value.items(),
                &get(1)
                    .items()
                    .iter()
                    .filter_map(F::text)
                    .collect::<Vec<_>>(),
            )),
            "topItem" => top(value.items(), get(1)),
            "barGround" => Some(appearance::bar(value)),
            "stretchedPicture" => appearance::stretched(value, get(1)),
            "appearancesOf" => Some(appearance::appearances(value)),
            "tabItemNumbers" => Some(appearance::numbers(value)),
            "groundView" => appearance::ground(value, &F::Null),
            "tintColor" => appearance::tint(value),
            other => panic!("Unexpected example {other}"),
        }
        .unwrap_or(F::Null);
        if got.to_json() != want.to_json() {
            eprintln!(
                "case {} {op} got {} expected {}",
                line + 1,
                got.to_json(),
                want.to_json()
            );
            failed.push(line + 1)
        }
    }
    assert!(failed.is_empty(), "bar slots changed on lines {failed:?}")
}
