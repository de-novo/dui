use super::{after_checkpoint, json};

const SLOT_SETUP: &str = r#"
const log=[], h=document.body.appendChild(document.createElement("div")),
  r=h.attachShadow({mode:"open"}), x=document.createElement("i"), frame=frames[0];
function add(name) {
  const s=document.createElement("slot");
  s.name=name;
  r.append(s);
  s.addEventListener("slotchange",()=>log.push(name));
  return s;
}
const a=add("a"), b=add("b");
x.slot="b";
h.append(x);
await 0; await 0;
log.length=0;
const tick=t=>Promise.resolve().then(()=>log.push(t));
"#;

#[test]
fn filtered_write_then_reassignment() {
    let script = [
        SLOT_SETUP,
        r#"
new MutationObserver(()=>log.push("page")).observe(h,{attributeFilter:["id"]});
h.title="noise";
tick("p");
x.slot="a";
tick("q");
h.id="hit";
await 0; await 0; await 0;
return log;"#,
    ]
    .concat();
    assert_eq!(
        after_checkpoint(&script),
        json!(["p", "page", "b", "a", "q"])
    );
}

#[test]
fn removed_slot_keeps_signal() {
    let script = [
        SLOT_SETUP,
        r#"
new MutationObserver(()=>log.push("page")).observe(h,{attributeFilter:["id"]});
b.remove();
tick("p");
h.id="hit";
await 0; await 0; await 0;
return log;"#,
    ]
    .concat();
    assert_eq!(after_checkpoint(&script), json!(["page", "b", "p"]));
}

#[test]
fn reassignment_during_callback() {
    let script = [
        SLOT_SETUP,
        r#"
new MutationObserver(()=>{
  log.push("page");
  tick("inner");
  x.slot="b";
}).observe(h,{attributeFilter:["id"]});
x.slot="a";
tick("outer");
h.id="hit";
await 0; await 0; await 0;
return log;"#,
    ]
    .concat();
    assert_eq!(
        after_checkpoint(&script),
        json!(["page", "b", "a", "outer", "inner", "a", "b"])
    );
}

#[test]
fn frame_observers_join_slot_job() {
    let script = [
        SLOT_SETUP,
        r#"
new frame.MutationObserver(()=>log.push("frame")).observe(frame.document.body,{attributes:true});
new MutationObserver(()=>log.push("top")).observe(h,{attributeFilter:["id"]});
x.slot="a";
frame.Promise.resolve().then(()=>log.push("p"));
h.id="hit";
frame.document.body.id="hit";
await 0; await 0; await 0;
return log;"#,
    ]
    .concat();
    assert_eq!(
        after_checkpoint(&script),
        json!(["frame", "top", "b", "a", "p"])
    );
}
