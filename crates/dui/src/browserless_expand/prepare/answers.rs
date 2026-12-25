//! Whether the sizes that a page was told are those of the layout of what it came to.

use serde_json::Value;

/// What the rectangle of an element and its place in the viewport are made of.
const RECTANGLE: [&str; 13] = [
    "x",
    "y",
    "width",
    "height",
    "visualX",
    "visualY",
    "visualWidth",
    "visualHeight",
    "visualStatus",
    "initialVisual",
    "hidden",
    "sizeOnly",
    "rectSize",
];

/// The first answer to a size question of the page that `now`, the boxes of its layout, does
/// not confirm. `given` are the measurements that the execution started with.
pub(super) fn refuted_answer(
    given: Option<&Value>,
    reads: &Value,
    lookups: &Value,
    now: &Value,
) -> Option<String> {
    let told = given.map_or(&Value::Null, |given| &given["boxes"]);
    let rows = reads["reads"].as_array().into_iter().flatten();
    let refuted = rows
        .filter(|read| read["status"] != "deterministic")
        .find_map(|read| {
            let api = read["api"].as_str()?;
            let path = settled_path(read, lookups)?;
            let (told, now) = (&told[path], &now[path]);
            let part = parts(api).iter().find(|part| told[**part] != now[**part])?;
            let (told, now) = (words(&told[*part]), words(&now[*part]));
            Some(format!(
                "{api} of {path}: the page was told {part} {told}, the layout has {now}"
            ))
        });
    if refuted.is_some() || reads["truncated"].as_u64().unwrap_or(0) == 0 {
        return refuted;
    }
    // The page asked more than the reads list.
    let rows = lookups.as_array().into_iter().flatten();
    rows.filter(|lookup| lookup["disconnected"] != true)
        .filter_map(|lookup| lookup["settledXpath"].as_str())
        .find(|path| told[*path] != now[*path])
        .map(|path| format!("the box of {path} is not the one that the page was told"))
}

/// Where the element of a question ended up; nothing when it is gone.
fn settled_path<'a>(read: &'a Value, lookups: &'a Value) -> Option<&'a str> {
    let lookup = read["lookupIndex"]
        .as_u64()
        .and_then(|index| lookups.get(usize::try_from(index).ok()?))
        .filter(|lookup| lookup["xpath"] == read["xpath"]);
    match lookup {
        Some(lookup) => lookup["settledXpath"].as_str(),
        None => read.get("settledXpath").unwrap_or(&read["xpath"]).as_str(),
    }
}

/// The fields of a box that answer `api`.
fn parts(api: &str) -> &[&str] {
    match api {
        "clientWidth" => &["clientWidth"],
        "clientHeight" => &["clientHeight"],
        "offsetWidth" => &["offsetWidth"],
        "offsetHeight" => &["offsetHeight"],
        "scrollWidth" => &["scrollWidth"],
        "scrollHeight" => &["scrollHeight"],
        "offsetLeft" => &["offsetLeft"],
        "offsetTop" => &["offsetTop"],
        "ResizeObserver" => &["resize"],
        _ => &RECTANGLE,
    }
}

fn words(part: &Value) -> String {
    match part {
        Value::Null => "nothing".to_owned(),
        Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => part.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PATH: &str = "/html[1]/p[1]";

    fn read(api: &str) -> Value {
        json!({"truncated": 0, "reads": [
            {"api": api, "xpath": "/old", "status": "known", "lookupIndex": 0},
        ]})
    }

    fn lookups() -> Value {
        json!([{"xpath": "/old", "settledXpath": PATH}])
    }

    fn boxes(x: f64, width: f64) -> Value {
        json!({PATH: {"x": x, "width": width, "clientWidth": width}})
    }

    #[test]
    fn only_what_the_page_asked_for_refutes_an_answer() {
        let given = json!({"boxes": boxes(0.0, 40.0)});
        let refuted =
            |api: &str, now: &Value| refuted_answer(Some(&given), &read(api), &lookups(), now);
        assert_eq!(refuted("clientWidth", &boxes(9.0, 40.0)), None);
        assert_eq!(refuted("getBoundingClientRect", &boxes(0.0, 40.0)), None);
        assert_eq!(
            refuted("clientWidth", &boxes(9.0, 41.0)),
            Some(format!(
                "clientWidth of {PATH}: the page was told clientWidth 40.0, the layout has 41.0"
            ))
        );
        let moved = refuted("getBoundingClientRect", &boxes(9.0, 40.0));
        assert!(moved.is_some_and(|reason| reason.contains("told x 0.0")));
    }

    #[test]
    fn a_page_that_was_told_nothing_is_right_when_the_layout_knows_no_more() {
        let refuted = |now: &Value| refuted_answer(None, &read("clientWidth"), &lookups(), now);
        assert_eq!(refuted(&json!({})), None);
        let known = refuted(&boxes(0.0, 40.0));
        assert!(known.is_some_and(|reason| reason.contains("told clientWidth nothing")));
        let none = json!({"truncated": 0, "reads": []});
        assert_eq!(
            refuted_answer(None, &none, &json!([]), &boxes(0.0, 40.0)),
            None
        );
    }

    #[test]
    fn questions_beyond_the_list_are_compared_as_well() {
        let mut reads = read("clientWidth");
        reads["truncated"] = json!(3);
        let given = json!({"boxes": boxes(0.0, 40.0)});
        let refuted = refuted_answer(Some(&given), &reads, &lookups(), &boxes(9.0, 40.0));
        assert!(refuted.is_some_and(|reason| reason.contains(PATH)));
    }
}
