//! What an application sees in the names of the platform. These tests need the shipped bundle:
//! its identifiers are shortened, unlike those of the worker's sources.

use super::*;

#[test]
fn interfaces_and_functions_have_the_names_of_the_web_platform() {
    let output = run_timer_fixture(
        r#"
const wrong = [];
for (const key of Object.getOwnPropertyNames(window)) {
  if (key.startsWith('_')) continue; // state of the DOM engine
  const value = Object.getOwnPropertyDescriptor(window, key).value;
  // A legacy second name of one interface keeps the first one.
  if (typeof value === 'function' && value.name !== key && window[value.name] !== value) wrong.push(key + '=' + value.name);
}
const named = [
  MessagePort, new MessageChannel().port1.constructor, document.body.constructor, webkitURL,
  document.body.animate([], 1).constructor, localStorage.constructor, performance.now, crypto.randomUUID,
  Math.random, HTMLImageElement.prototype.decode, performance.mark('m').toJSON,
].map((value) => value.name);
const opening = indexedDB.open('store');
opening.onsuccess = () => {
  named.push(opening.result.constructor.name);
  document.body.textContent = JSON.stringify({ wrong, named });
};
"#,
    );
    let text = output["html"].as_str().expect("html");
    assert!(
        text.contains(
            r#"{"wrong":[],"named":["MessagePort","MessagePort","HTMLBodyElement","URL","Animation","Storage","now","randomUUID","random","decode","toJSON","IDBDatabase"]}"#
        ),
        "{text}"
    );
}

#[test]
fn a_window_error_handler_receives_the_message_and_its_position() {
    let output = run_timer_fixture(
        r#"
window.onerror = (...details) => {
  document.body.textContent = details.slice(0, 4).join('|') + '|' + details[4]?.message;
  return true;
};
window.dispatchEvent(new ErrorEvent('error', {
  message: 'late', filename: 'app.js', lineno: 3, colno: 4, error: new Error('boom'),
}));
"#,
    );
    let text = output["html"].as_str().expect("html");
    assert!(text.contains("<body>late|app.js|3|4|boom</body>"), "{text}");
}

#[test]
fn removing_an_open_popover_hides_it() {
    let output = run_timer_fixture(
        r#"
const popover = document.createElement('div');
popover.popover = 'auto';
document.body.append(popover);
popover.showPopover();
popover.remove();
document.body.append(popover);
document.body.setAttribute('data-open', popover.matches(':popover-open'));
"#,
    );
    let text = output["html"].as_str().expect("html");
    assert!(text.contains(r#"<body data-open="false">"#), "{text}");
}
