//! Give a screen that waits for memory priority over the pictures it replaces.
//! This test counts allocations for the whole process, so it runs in its own binary.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod pages;

use dui_render_gpui::{
    RenderEnv,
    memory::{Counted, held},
    viewer::{Archive, Drawing},
};
use serde_json::json;

#[global_allocator]
static ALLOCATOR: Counted = Counted;

#[test]
fn plain_screens_can_trade_places_under_pressure() {
    let mut model = pages::model(&["one".into(), "two".into()], 120);
    let mut other = model["components"][0].clone();
    other["id"] = json!("second");
    other["root"]["id"] = json!("second-root");
    for (index, row) in other["root"]["children"]
        .as_array_mut()
        .expect("rows")
        .iter_mut()
        .enumerate()
    {
        row["id"] = json!(format!("line{index}"));
        row["children"][0]["id"] = json!(format!("content{index}"));
    }
    other["root"]["children"][0]["children"][0]["parts"][0]["value"] = json!("second page");
    model["screens"][1]["component"] = json!("second");
    model["components"] = json!([model["components"][0], other]);
    let raw = model.to_string();
    let surface = pages::surface();
    let env = RenderEnv::default();
    let reference = |index: usize| {
        let mut fresh = Archive::read(&raw).expect("plain archive");
        fresh.lay_out(&env, &surface, Some(index));
        let card = fresh.cards[index].frame.as_ref().expect("fresh frame");
        card.layout.tree.clone()
    };
    let first = reference(0);
    let second = reference(1);
    assert_ne!(first, second);

    let mut archive = Archive::read(&raw).expect("the same archive");
    let before = held();
    archive.limit_memory(before);
    archive.show(vec![0, 1]);
    archive.lay_out(&env, &surface, None);
    let after = held();
    assert!(
        after < before,
        "plain model still held, {before} to {after}"
    );
    assert_eq!(archive.draw_next(&env, &surface, || false), Drawing::Done);
    assert!(archive.cards[0].frame.is_ok());

    // No spare memory. The selected screen can displace the older picture,
    // but the other one cannot pre-empt it.
    archive.limit_memory(1);
    for (index, expected) in [(1, &second), (0, &first), (1, &second)] {
        archive.show(vec![index, 1 - index]);
        assert_eq!(archive.draw_next(&env, &surface, || false), Drawing::Done);
        assert_eq!(
            archive.draw_next(&env, &surface, || false),
            Drawing::Nothing
        );
        let card = archive.cards[index]
            .frame
            .as_ref()
            .expect("selected picture");
        assert_eq!(&card.layout.tree, expected);
        assert!(archive.cards[1 - index].frame.is_err());
    }
    println!("plain models held before {before} after {after} bytes");
}
