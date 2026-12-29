//! Observe the worker from the built page. Request handlers can post more
//! work or finish a transaction before its queued idle check.
mod traversal;

use super::evaluate;
use serde_json::json;

#[test]
fn upgrades_and_reentrant_requests_finish_once_in_observed_order() {
    let seen = evaluate(
        r#"
const trace = [];
function open(version) {
  const req = indexedDB.open('visits', version);
  req.onupgradeneeded = e => {
    trace.push([e.type, e.oldVersion, e.newVersion, req.transaction.mode]);
    if (e.oldVersion === 0) req.result.createObjectStore('pages', {keyPath:'meta.id'});
  };
  return new Promise(resolve => {
    req.onsuccess = () => {
      trace.push([req.readyState, req.result.version, req.transaction === null]);
      resolve(req.result);
    };
  });
}
await open();
await open(1);
const db = await open(3);
const tx = db.transaction('pages', 'readwrite'), store = tx.objectStore('pages');
const written = store.put({meta:{id:7},route:'home'});
written.onsuccess = () => {
  trace.push(['write',written.result]);
  const read = store.get(7);
  read.onsuccess = () => trace.push(['read', read.result.route]);
};
tx.onabort = () => trace.push('unexpected abort');
await new Promise(resolve => {
  tx.oncomplete = () => {
    trace.push('complete');
    tx.commit();
    tx.abort();
    resolve();
  };
});
await open();
return trace;
"#,
    );
    assert_eq!(
        seen,
        json!([
            ["upgradeneeded", 0, 1, "versionchange"],
            ["done", 1, true],
            ["done", 1, true],
            ["upgradeneeded", 1, 3, "versionchange"],
            ["done", 3, true],
            ["write", 7],
            ["read", "home"],
            "complete",
            ["done", 3, true]
        ])
    );
}

#[test]
fn lazy_key_selection_preserves_explicit_path_generated_and_missing_keys() {
    let seen = evaluate(
        r#"
const db = await new Promise(resolve => {
  const req = indexedDB.open('keys');
  req.onupgradeneeded = () => {
    req.result.createObjectStore('pages', {keyPath:'item.id', autoIncrement:true});
    req.result.createObjectStore('events');
  };
  req.onsuccess = () => resolve(req.result);
});
const trace = [], tx = db.transaction(['pages','events'],'readwrite');
const pages = tx.objectStore('pages'), events = tx.objectStore('events');
const explicit = tx.objectStore('pages');
Object.defineProperty(explicit,'keyPath',{get(){trace.push('unexpected path');}});
const onlyPath = tx.objectStore('pages');
Object.defineProperty(onlyPath,'autoIncrement',{get(){trace.push('unexpected id');}});
for(const request of [
  explicit.put({}, 0),
  onlyPath.put({item:{id:42}}),
  pages.put({item:{}}),
  events.put({}),
  events.add({}, 9),
  events.add({}, 9)
]) {
  request.onsuccess = () => trace.push(request.result);
  request.onerror = () => trace.push(request.error.name);
}
await new Promise(resolve => tx.oncomplete = resolve);
return trace;
"#,
    );
    assert_eq!(seen, json!([0, 42, 1, "DataError", 9, "ConstraintError"]));
}

#[test]
fn commit_abort_and_the_initial_checkpoint_dispatch_only_one_terminal_event() {
    let seen = evaluate(
        r#"
const req = indexedDB.open('lifecycle');
req.onupgradeneeded = () => req.result.createObjectStore('records');
const db = await new Promise(resolve => req.onsuccess = () => resolve(req.result));
const trace = [];
for (const first of ['commit', 'abort', 'idle']) {
  const tx = db.transaction('records', 'readwrite');
  tx.oncomplete = () => trace.push(first + ':complete');
  tx.onabort = () => trace.push(first + ':abort');
  if (first === 'idle') continue;
  if (first === 'abort') tx.objectStore('records').put('ignored',1).onsuccess = () => trace.push('unexpected');
  tx[first]();
  tx.abort();
  tx.commit();
}
await Promise.resolve();
return trace;
"#,
    );
    assert_eq!(
        seen,
        json!(["commit:complete", "abort:abort", "idle:complete"])
    );
}
