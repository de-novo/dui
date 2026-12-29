//! The live adapter retains the first list and asks for one batch at a time.
use dui_native_map::placement::Action;
use serde_json::{Value, json};

fn stack(count: u64, start: usize) -> Value {
    let action: Action =
        serde_json::from_value(json!({"viewport":"sliverStack"})).expect("registered sliver stack");
    let input = json!({"count":count,"start":start,"order":"firstIsTop","each":"part"});
    action
        .read(&serde_json::from_value(input).expect("request"))
        .to_json()
}

#[test]
fn across_pages_the_first_child_stays_on_top() {
    for count in [0, 1, 255, 256, 257, 512, 1025] {
        let mut at = 0;
        loop {
            let page = stack(count, at);
            let items = page["items"].as_array().expect("sliver items");
            assert!(items.len() <= 256);
            for item in items {
                assert_eq!(item["on"], format!("part-{}", at + 1));
                assert_eq!(item["value"].as_f64(), Some((count - at as u64) as f64));
                at += 1;
            }
            if at as u64 == count {
                assert!(page.get("next").is_none());
                break;
            }
            assert!(!items.is_empty());
            assert_eq!(page["next"].as_f64(), Some(at as f64));
        }
    }
}
#[test]
fn invalid_array_length_is_rejected_before_asking_for_an_item() {
    assert_eq!(stack(1_u64 << 32, 0), json!({"invalidLength":true}));
}
