//! Check the JavaScript values kept by the worker while Rust chooses path
//! offsets and a position in each immutable cursor snapshot.
use super::evaluate;
use serde_json::json;

#[test]
fn nested_key_access_survives_an_interleaved_request_and_preserves_utf16() {
    let seen = evaluate(
        r#"
const parts = ['', 'a🦀', '\ud800', '', 'id', ''];
const req = indexedDB.open('paths');
req.onupgradeneeded = () => {
  req.result.createObjectStore('routes', {keyPath:parts.join('.')});
  req.result.createObjectStore('extra', {keyPath:'a.b'});
};
const db = await new Promise(resolve => req.onsuccess = () => resolve(req.result));
const tx = db.transaction(['routes','extra'],'readwrite');
const routes = tx.objectStore('routes'), extra = tx.objectStore('extra');
const trace = [];
const row = parts.reduceRight((next, part, index) => Object.defineProperty({},part,{
  get() {
    trace.push(index);
    if (index === 1) {
      const nested = extra.put({a:{b:9}});
      nested.onsuccess = () => trace.push(['nested',nested.result]);
      extra.openCursor(null,'prevunique');
    }
    return next;
  }
}), 42);
const request = routes.put(row);
request.onsuccess = () => trace.push(['path',request.result]);
request.onerror = () => trace.push(request.error.name);
const missing = routes.put({'':null});
missing.onerror = () => trace.push(missing.error.name);
await new Promise(resolve => tx.oncomplete = resolve);
return trace;"#,
    );
    assert_eq!(
        seen,
        json!([0, 1, 2, 3, 4, 5, ["path", 42], "DataError", ["nested", 9]])
    );
}

#[test]
fn cursor_steps_use_snapshot_order_and_deliver_an_exhausted_request_once() {
    let seen = evaluate(
        r#"
const open = indexedDB.open('order');
open.onupgradeneeded = () => open.result.createObjectStore('rows');
const db = await new Promise(resolve => open.onsuccess = () => resolve(open.result));
const write = db.transaction('rows','readwrite');
const rows = write.objectStore('rows');
for (const id of [3,1,4,2]) rows.put({id},id);
await new Promise(resolve => write.oncomplete = resolve);
const result = [];
for (const [direction,skip] of [
  ['next',1], ['prev',2], ['prevunique',1], ['nextunique',2], ['next',NaN], ['prev',Infinity]
]) {
  const tx = db.transaction('rows');
  const request = tx.objectStore('rows').openCursor(null,direction);
  const trace = [];
  request.onsuccess = () => {
    const cursor = request.result;
    if (!cursor) {trace.push(null);return;}
    trace.push([cursor.key,cursor.primaryKey,cursor.value.id]);
    cursor.value.id = -1;
    if (skip === 1) cursor.continue();
    else cursor.advance(skip);
  };
  await new Promise(resolve => tx.oncomplete = resolve);
  result.push(trace);
}
const tx = db.transaction('rows','readwrite');
const store = tx.objectStore('rows');
const request = store.openCursor(null,'prev');
const snapshot = [];
request.onsuccess = () => {
  const cursor = request.result;
  if (!cursor) { snapshot.push(null); return; }
  snapshot.push([cursor.key,cursor.primaryKey,cursor.value.id]);
  if (cursor.key === 4) {
    store.delete(3);
    store.put({id:0},0);
  }
  cursor.continue();
};
await new Promise(resolve => tx.oncomplete = resolve);
result.push(snapshot);
return result;"#,
    );
    let expected = [
        [1, 2, 3, 4].as_slice(),
        &[4, 2],
        &[4, 3, 2, 1],
        &[1, 3],
        &[1],
        &[4],
        &[4, 3, 2, 1],
    ]
    .map(|keys| {
        let mut rows = keys
            .iter()
            .map(|id| json!([id, id, id]))
            .collect::<Vec<_>>();
        rows.push(json!(null));
        rows
    });
    assert_eq!(seen, json!(expected));
}

#[test]
fn abort_suppresses_a_queued_cursor_continuation() {
    let seen = evaluate(
        r#"
const req = indexedDB.open('cancel');
req.onupgradeneeded = () => req.result.createObjectStore('rows');
const db = await new Promise(resolve => req.onsuccess = () => resolve(req.result));
const tx = db.transaction('rows','readwrite'), rows = tx.objectStore('rows');
const trace = [];
rows.put('first', 10);
rows.put('last', 20).onsuccess = () => {
  const request = rows.openKeyCursor(null,'prev');
  request.onsuccess = () => {
    trace.push(request.result?.key ?? 'end');
    request.result?.continue();
    tx.abort();
  };
};
tx.oncomplete = () => trace.push('unexpected');
await new Promise(resolve => tx.onabort = () => { trace.push('aborted'); resolve(); });
await Promise.resolve();
return trace;"#,
    );
    assert_eq!(seen, json!([20, "aborted"]));
}
