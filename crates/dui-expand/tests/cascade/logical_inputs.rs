//! Compiled logical declarations and late compositions.
use crate::support::cases::expand_stylesheet;
use serde_json::json;

#[test]
fn compiled_winners() {
    for (parent, css) in [
        (
            "",
            "scroll-margin-inline:10px 20px;scroll-padding-block:12px 18px",
        ),
        (
            "direction:rtl",
            "scroll-padding-inline:1px 2px;scroll-margin-block:-1px 4px",
        ),
        (
            "writing-mode:vertical-rl",
            "scroll-padding-inline:1px 2px;scroll-margin-block:-1px 4px",
        ),
        (
            "",
            "scroll-margin-inline:8px;scroll-margin-left:3px;scroll-padding-block:10% auto",
        ),
        (
            "",
            "--p:3px 5px;scroll-margin-inline:var(--p);scroll-padding-inline:var(--a,1px 6px)",
        ),
        (
            "",
            "scroll-margin-inline:6px;scroll-margin-inline:initial;scroll-padding-block:unset",
        ),
        (
            "scroll-padding-top:8px;scroll-padding-bottom:12px",
            "scroll-padding-block:inherit",
        ),
        ("", "white-space-collapse:preserve"),
        ("", "text-wrap-mode:nowrap"),
        ("white-space:pre", "text-wrap-mode:wrap"),
        ("", "white-space:pre;white-space-collapse:collapse"),
        ("", "white-space:pre;--m:wrap;text-wrap-mode:var(--m)"),
        ("", "white-space:pre;white-space-collapse:initial"),
        ("", "white-space:pre;white-space-collapse:preserve-breaks"),
        ("", "white-space:preserve nowrap"),
        ("", "white-space:pre;text-wrap:wrap"),
        (
            "",
            "display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden",
        ),
        (
            "",
            "display:-webkit-box;-webkit-box-orient:vertical;--n:3;-webkit-line-clamp:var(--n);overflow:hidden",
        ),
    ] {
        let sheet = format!("main{{{parent}}}.target{{{css}}}");
        let el = &expand_stylesheet(&sheet, &["target"])[0];
        let kept = el
            .style
            .iter()
            .filter(|s| {
                let p = json!(s.property).to_string();
                p.contains("scroll")
                    || p.contains("whiteSpace")
                    || p.contains("maxLines")
                    || p.contains("blockEllipsis")
            })
            .map(|s| json!([s.property, s.value, s.from.text, s.important]))
            .collect::<Vec<_>>();
        println!(
            "winner {}",
            json!([sheet, kept, el.unmodeled_style, el.unresolved_style])
        );
    }
}
