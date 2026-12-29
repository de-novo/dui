//! What a view that moves by itself shows at rest.
use super::*;

fn tree(kind: &str, args: V, calls: &[&str]) -> V {
    let calls: Vec<V> = calls
        .iter()
        .map(|name| json!({"name":name,"arguments":{}}))
        .collect();
    json!(["emptyControl", [{
        "platform":"ios","type":kind,"arguments":args,"calls":calls,
        "location":{"file":"app","line":1,"column":1},
    }]])
}
fn image(args: V, calls: &[&str]) -> V {
    tree("UIKit.UIImageView", args, calls)
}
fn shown(rows: &[V]) -> Vec<&str> {
    rows.iter()
        .map(|row| row["props"]["src"]["value"].as_str().unwrap_or("nothing"))
        .collect()
}

#[test]
fn a_view_shows_the_picture_that_its_state_names_in_any_order_of_the_arguments() {
    let all = [
        ("image", json!("still")),
        ("highlightedImage", json!("lit")),
        ("animationImages", json!(["a", "b"])),
        ("highlightedAnimationImages", json!(["c", "d"])),
    ];
    let mut requests = Vec::new();
    for backwards in [false, true] {
        let mut written = all.clone();
        if backwards {
            written.reverse();
        }
        for (lit, moves) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut args = serde_json::Map::new();
            for (name, value) in &written {
                args.insert((*name).to_owned(), value.clone());
            }
            if lit {
                args.insert("isHighlighted".to_owned(), json!(true));
            }
            if moves {
                args.insert("isAnimating".to_owned(), json!(true));
            }
            requests.push(image(V::Object(args), &[]));
        }
    }
    let names = ["still", "lit", "a", "c"].repeat(2);
    assert_eq!(shown(&run(requests)), names);
}

#[test]
fn a_view_without_a_list_of_its_own_for_the_state_shows_the_other_one() {
    let rows = run(vec![
        image(
            json!({"animationImages":["a"],"isAnimating":true,"isHighlighted":true}),
            &[],
        ),
        image(json!({"image":"still","isHighlighted":true}), &[]),
        image(json!({"image":"still","isAnimating":true}), &[]),
        image(
            json!({"image":"still","animationImages":["a"]}),
            &["startAnimating", "stopAnimating"],
        ),
    ]);
    assert_eq!(shown(&rows), ["a", "still", "still", "still"]);
}

#[test]
fn pictures_that_nobody_gave_stay_open() {
    let moving = node("UIKit.UIImage", json!({"_":"walk","duration":1}));
    let rows = run(vec![
        image(json!({"image":moving}), &[]),
        image(json!({"animationImages":[],"isAnimating":true}), &[]),
    ]);
    for (row, word) in rows.iter().zip(["argument", "animationImages"]) {
        let reason = row["unresolvedStyle"][0]["reason"].as_str();
        assert!(reason.is_some_and(|text| text.contains(word)), "{row}");
    }
}

#[test]
fn a_spinner_that_stands_still_is_hidden_unless_it_says_otherwise() {
    let spinner = |args: V| tree("UIKit.UIActivityIndicatorView", args, &[]);
    let rows = run(vec![
        spinner(json!({"isAnimating":false})),
        spinner(json!({"isAnimating":false,"hidesWhenStopped":false})),
        spinner(json!({"isAnimating":true})),
    ]);
    let display = |row: &V| -> Vec<V> {
        let style = row["style"].as_array().into_iter().flatten();
        style.map(|one| one["value"]["value"].clone()).collect()
    };
    assert_eq!(display(&rows[0]), ["none"]);
    assert!(display(&rows[1]).is_empty());
    assert!(display(&rows[2]).is_empty());
}
