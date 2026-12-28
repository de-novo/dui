use super::{after_checkpoint, json};

#[test]
fn moving_a_callback_prototype_does_not_move_its_error_or_records() {
    let result = after_checkpoint(
        r#"
const frame = frames[0], log = window.callbackLog = [];
const body = "parent.callbackLog.push(rows instanceof Array); throw new parent.Error('caught')";
frame.addEventListener("error", e => { log.push("frame"); e.preventDefault(); });
window.addEventListener("error", e => { log.push("parent"); e.preventDefault(); });
for (const fromFrame of [true, false]) {
  const [from, other] = fromFrame ? [frame, window] : [window, frame];
  for (const mode of ["changed", "null", "bound", "frozen", "locked"]) {
    const original = from.Function("rows", body);
    const fn = mode === "bound" ? original.bind(null) : original;
    Object.setPrototypeOf(fn, mode === "null" ? null : other.Function.prototype);
    if (mode === "frozen") {
      Object.setPrototypeOf(fn, null);
      Object.freeze(fn);
    }
    if (mode === "locked") {
      const trap = () => { log.push("getter"); throw Error("getter"); };
      Object.defineProperties(fn, {name:{get:trap}, length:{get:trap}});
      Object.setPrototypeOf(fn, new Proxy({}, {get:trap, getPrototypeOf:trap}));
      Object.freeze(fn);
    }
    const observer = new other.MutationObserver(fn);
    const target = other.document.createElement("i");
    observer.observe(target, {attributes:true});
    target.id = mode;
    await 0;
    observer.disconnect();
  }
}
return log;"#,
    );
    assert_eq!(
        result,
        json!([
            true, "frame", true, "frame", true, "frame", true, "frame", true, "frame", true,
            "parent", true, "parent", true, "parent", true, "parent", true, "parent"
        ])
    );
}

#[test]
fn lookup_does_not_touch_callable_proxy_traps_or_function_properties() {
    let result = after_checkpoint(
        r#"
const frame=frames[0], log=window.callbackLog=[];
const fn=frame.Function("rows", "parent.callbackLog.push(rows instanceof Array); throw new parent.Error('caught')");
const trap=()=>{log.push("trap");throw Error("unexpected lookup")};
const proxy=new Proxy(fn,{get:trap,getPrototypeOf:trap,getOwnPropertyDescriptor:trap,isExtensible:trap});
window.addEventListener("error", e=>{log.push("parent");e.preventDefault()});
frame.addEventListener("error", e=>{log.push("frame");e.preventDefault()});
const target=frame.document.body;
const p=new MutationObserver(proxy);
p.observe(target,{attributes:true});
const other=frame.Function("rows", "parent.callbackLog.push(rows instanceof Array)");
Object.defineProperties(other,{name:{get:trap},length:{get:trap}});
Object.setPrototypeOf(other,new Proxy({}, {getPrototypeOf:trap, get:trap}));
const q=new MutationObserver(other);
q.observe(target,{attributes:true});
target.id="x";
await 0;
return log;"#,
    );
    assert_eq!(result, json!([false, "parent", true]));
}
