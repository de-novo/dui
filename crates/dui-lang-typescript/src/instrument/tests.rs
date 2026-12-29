use super::*;
use serde_json::{Value, json};

const HELPERS: Helpers = Helpers {
    typed: "function __duiTools(): void {}",
    plain: "function __duiTools() {}",
};

/// The span of the first occurrence, in the compiler's UTF-16 offsets.
fn span(text: &str, part: &str) -> Span {
    let at = text.find(part).expect("part");
    let start = text[..at].encode_utf16().count();
    [start, start + part.encode_utf16().count()]
}

/// The instrumented text before the appended runtime, with the name of the tools shortened.
fn probed(text: &str, facts: Value) -> Result<String, String> {
    let facts: Vec<Fact> = serde_json::from_value(facts).expect("facts");
    let out = instrument(text, &facts, HELPERS)?;
    let digest = format!("{:x}", Sha256::digest(&facts[0].file));
    let out = out.replace(&format!("__duiTools_{}", &digest[..12]), "$");
    let (body, runtime) = out.rsplit_once('\n').expect("runtime");
    assert_eq!(runtime, "function $(): void {}");
    Ok(body.to_owned())
}

fn branch_fact(text: &str, whole: &str, condition: &str, arms: Value) -> Value {
    let [start, end] = span(text, whole);
    json!({"file": "a.tsx", "kind": "branch", "start": start, "end": end, "label": condition,
        "condition": span(text, condition), "arms": arms})
}

fn slot_fact(text: &str, call: &str, init: &str) -> Value {
    let [start, end] = span(text, call);
    json!({"file": "a.tsx", "kind": "slot", "start": start, "end": end, "label": "v",
        "setter": "setV", "init": span(text, init), "after": end + 1,
        "shape": {"kind": "boolean"}})
}

#[test]
fn branches_report_the_arm_that_runs() {
    let text = "/*é😀*/if (a) b(); c && d; e ? f : g;";
    let facts = json!([
        branch_fact(
            text,
            "if (a) b();",
            "a",
            json!({"kind": "if", "yes": span(text, "b();"), "no": null})
        ),
        branch_fact(
            text,
            "c && d",
            "c",
            json!({"kind": "logical", "right": span(text, "d"), "and": true})
        ),
        branch_fact(
            text,
            "e ? f : g",
            "e",
            json!({"kind": "conditional", "yes": [31, 32], "no": span(text, "g")})
        ),
    ]);
    assert_eq!(
        probed(text, facts).expect("instrumented"),
        "/*é😀*/if (a) {$().probe()?.branch(\"a.tsx#7:18:branch\",true);b();}else{$().probe()?.branch(\"a.tsx#7:18:branch\",false);} \
         $().logical(\"a.tsx#19:25:branch\",true,(c && $().right((d)))); \
         e ? ($().probe()?.branch(\"a.tsx#27:36:branch\",true),(f)) : ($().probe()?.branch(\"a.tsx#27:36:branch\",false),(g));"
    );
}

#[test]
fn a_changed_source_is_refused() {
    let text = "if (a) b();";
    let facts = |text| {
        json!([branch_fact(
            text,
            "if (a) b();",
            "a",
            json!({"kind": "if", "yes": span(text, "b();"), "no": null})
        )])
    };
    let error = probed("if (z) b();", facts(text)).expect_err("stale branch");
    assert_eq!(error, "stale compiler positions: \"a.tsx#0:11:branch\"");

    let text = "let [v,setV]=useState(true);";
    let slot = json!([slot_fact(text, "useState(true)", "true")]);
    assert!(probed(text, slot.clone()).is_ok());
    for stale in [
        "let [v,setV]=useState(true, 1);",
        "let [v,setV]=useState(!true);",
        "const broken = (((;",
    ] {
        let error = probed(stale, slot.clone()).expect_err(stale);
        assert!(
            error.starts_with("slot initializer disagrees with compiler: "),
            "{error}"
        );
    }
}

#[test]
fn an_initial_value_may_have_comments_around_it() {
    let text = "let [v,setV]=useState<boolean>(/* ( */ true // )\n , /* end */);";
    let call = "useState<boolean>(/* ( */ true // )\n , /* end */)";
    let out = probed(text, json!([slot_fact(text, call, "true")])).expect("instrumented");
    assert!(
        out.contains("(/* ( */ $().initial(\"a.tsx#13:62:slot\",()=>(true)) // )"),
        "{out}"
    );
}

#[test]
fn the_tools_never_take_a_name_of_the_application() {
    let digest = format!("{:x}", Sha256::digest("a.tsx"));
    let taken = format!("__duiTools_{}", &digest[..12]);
    let text = format!("let {taken}; a && b;");
    let facts: Vec<Fact> = serde_json::from_value(json!([branch_fact(
        &text,
        "a && b",
        "a &&",
        json!({"kind": "logical", "right": span(&text, "b;"), "and": true})
    )]))
    .expect("facts");
    let out = instrument(&text, &facts, HELPERS).expect("instrumented");
    assert!(
        out.ends_with(&format!("function {taken}_(): void {{}}")),
        "{out}"
    );
}
