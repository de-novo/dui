use super::{Plan, Sweep};
use serde_json::{Value, json};

fn page(window: u32, document: u32) -> Value {
    json!({"innerHeight":window,"innerWidth":1000,"documentHeight":document,"bodyHeight":0})
}

fn shell(parts: Value) -> Value {
    let mut reading = page(800, 800);
    reading["scrollers"] = parts;
    reading
}

fn part(overflow: &str, width: u32, height: u32, content: u32) -> Value {
    json!({"overflowY":overflow,"clientWidth":width,"clientHeight":height,"scrollHeight":content})
}

#[test]
fn a_page_that_fits_its_window_is_not_scrolled() {
    for height in [0, 600, 808] {
        assert!(Sweep::new(&page(800, height)).stops().is_empty());
    }
    assert_eq!(Sweep::new(&page(800, 809)).stops(), [9]);
}

#[test]
fn a_sweep_ends_at_the_last_line_in_at_most_twelve_stops() {
    let stops = |height| Sweep::new(&page(800, height)).stops();
    assert_eq!(stops(2160), [680, 1360]);
    assert_eq!(stops(2161), [680, 1360, 1361]);
    // Longer steps reach the end of a long page.
    let long = stops(12_000);
    assert_eq!((long.len(), long[0], long[11]), (12, 934, 11_200));
    // Nothing below the longest image is visited.
    assert_eq!(stops(50_000), long);
}

#[test]
fn the_taller_of_document_and_body_counts() {
    let mut reading = page(800, 900);
    reading["bodyHeight"] = json!(2000.2);
    assert_eq!(Sweep::new(&reading).plan(&reading).height, 2001);
}

#[test]
fn two_growths_or_one_burst_make_a_page_endless() {
    let grown = |heights: &[u32]| {
        let mut sweep = Sweep::new(&page(800, 2000));
        heights
            .iter()
            .map(|height| sweep.grows_endlessly(&page(800, *height)))
            .collect::<Vec<_>>()
    };
    assert_eq!(grown(&[2000, 2480, 2480]), [false, false, false]);
    assert_eq!(grown(&[2481, 2801, 2802]), [false, false, true]);
    assert_eq!(grown(&[3600]), [false]);
    assert_eq!(grown(&[3601]), [true]);
    let mut near = Sweep::new(&page(800, 11_900));
    assert!(!near.grows_endlessly(&page(800, 12_000)));
    assert!(near.grows_endlessly(&page(800, 12_001)));
}

#[test]
fn an_endless_page_shows_only_what_it_had_at_first() {
    let mut sweep = Sweep::new(&page(800, 2000));
    assert!(sweep.grows_endlessly(&page(800, 5000)));
    assert_eq!(
        sweep.plan(&page(800, 5000)),
        Plan {
            viewport: 800,
            height: 2000,
            expands_shell: false,
            is_endless: true,
            is_cut: true,
        }
    );
}

#[test]
fn a_long_page_is_cut_at_the_longest_image() {
    let plan = |height| {
        let plan = Sweep::new(&page(800, height)).plan(&page(800, height));
        (plan.height, plan.is_cut)
    };
    assert_eq!(plan(12_000), (12_000, false));
    assert_eq!(plan(12_001), (12_000, true));
}

#[test]
fn a_window_grows_only_for_a_large_scrolling_part() {
    let plan = |parts: Value| {
        let reading = shell(parts);
        let sweep = Sweep::new(&reading);
        assert!(sweep.fits(&reading));
        let plan = sweep.plan(&reading);
        (plan.expands_shell, plan.height, plan.is_cut)
    };
    let kept = (false, 800, false);
    assert_eq!(plan(Value::Null), kept);
    assert_eq!(
        plan(json!([part("auto", 600, 700, 1700)])),
        (true, 1800, false)
    );
    assert_eq!(
        plan(json!([
            part("scroll", 400, 280, 400),
            part("auto", 600, 700, 1700)
        ])),
        (true, 1800, false)
    );
    for small in [
        part("visible", 600, 700, 1700),
        part("hidden", 600, 700, 1700),
        part("auto", 399, 700, 1700),
        part("auto", 600, 279, 1700),
        part("auto", 600, 700, 740),
    ] {
        assert_eq!(plan(json!([small])), kept, "{small}");
    }
    assert_eq!(
        plan(json!([part("auto", 600, 700, 20_000)])),
        (true, 12_000, true)
    );
}

#[test]
fn a_page_that_cannot_be_read_keeps_the_window() {
    let plan = Sweep::new(&Value::Null).plan(&Value::Null);
    assert_eq!(plan, Plan::default());
    // A window taller than the longest image is still shown whole.
    let tall = page(13_000, 13_000);
    assert_eq!(Sweep::new(&tall).plan(&tall).height, 13_000);
}
