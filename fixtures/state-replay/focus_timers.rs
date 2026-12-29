//! Shared application input for the real browser and bounded worker.
//! The caller supplies a recorder for the page's observed event order.

pub fn input(synchronous: bool) -> String {
    r#"const input = document.body.appendChild(document.createElement('input'));
input.focus();
const first = setTimeout(() => mark('first'), 16);
const second = setTimeout(() => mark('second'), 17);
input.addEventListener('blur', () => {
  mark('blur');
  input.disabled = false;
  input.focus();
  if (SYNC) clearTimeout(first);
  Promise.resolve().then(() => {
    if (!SYNC) clearTimeout(first);
    clearTimeout(second);
    mark('reaction');
  });
}, {once: true});
input.disabled = true;
setTimeout(() => mark('last'), 18);"#
        .replace("SYNC", if synchronous { "true" } else { "false" })
}
