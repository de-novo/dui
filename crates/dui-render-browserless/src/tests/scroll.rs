//! Observable conversions, reentrancy, uncertainty and promise delivery
//! in the shipped document worker.
use super::run_timer_fixture;

#[test]
fn a_nested_viewport_scroll_observes_the_committed_position() {
    let report = run_timer_fixture(
        r#"
const trace=[];
document.addEventListener("scroll", event => {
    trace.push([event.target===document,scrollX,pageYOffset].join(":"));
    if(scrollY===8) scrollTo({top:11});
});
scrollTo(-2,8);
scrollTo(0,11);
scrollTo({top:11,behavior:"smooth"});
scrollTo({left:Infinity});
scrollTo({top:12,behavior:"smooth"});
document.body.dataset.trace=trace.join("/")+"|"+pageXOffset+":"+scrollY;
"#,
    );
    let html = report["html"].as_str().expect("document");
    assert!(html.contains("true:0:8/true:0:11|0:11"), "{html}");
    assert_eq!(report["measurementReads"]["unresolvedScrolls"], 2);
}

#[test]
fn dictionary_members_run_once_and_conversion_failures_reject_promises() {
    let report = run_timer_fixture(
        r#"
const calls=[];
const el=document.createElement("div");
const options={};
for (const member of ["inline","container","block","behavior"]) {
    Object.defineProperty(options,member,{get(){
        calls.push(member);
        return member==="block"?"invalid":undefined;
    }});
}
const actions=[
    el.scrollIntoView(options),
    el.scroll({get behavior(){calls.push("invalid");return "wrong";},get left(){calls.push("late");}}),
    el.scrollIntoView({inline:Symbol()}),
    el.scrollBy({top:2n}),
    el.scrollIntoView(false)
];
Promise.all(actions.map(action=>action.then(
    value=>"done:"+value.interrupted,
    error=>error instanceof TypeError?"type":error.name
))).then(results=>document.body.dataset.trace=calls.join(",")+"|"+results.join(","));
"#,
    );
    let html = report["html"].as_str().expect("document");
    assert!(
        html.contains(
            "behavior,block,container,inline,invalid|type,type,type,TypeError,done:false"
        ),
        "{html}"
    );
}
