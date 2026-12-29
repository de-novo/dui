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

/// A listener can restore the original element and request another focus
/// check without scheduling a single timer. The guard keeps the input finite.
pub fn repeat(count: u32) -> String {
    r#"const input = document.body.appendChild(document.createElement('input'));
let n = 0;
input.focus();
input.addEventListener('blur', () => {
  document.body.dataset.blurs = String(++n);
  input.disabled = false;
  input.focus();
  Promise.resolve().then(() => {
    if (n < COUNT) input.disabled = true;
  });
});
input.disabled = true;"#
        .replace("COUNT", &count.to_string())
}

/// An application abort from a focus listener is independent of its
/// request timeout. The reference holds /waiting open and answers /ready.
pub fn abort_on_blur(immediate: bool) -> String {
    r#"const result = document.body.appendChild(document.createElement('output'));
result.id = 'result';
const field = document.body.appendChild(document.createElement('input'));
const controller = new AbortController();
fetch('/waiting', {signal: controller.signal}).catch(reason => {
    document.body.dataset.rejected = String(reason);
    result.textContent = String(reason);
});
field.onblur = () => {
    controller.abort('lost-focus');
    document.body.dataset.aborted = String(controller.signal.aborted);
};
fetch('/ready').then(() => { field.focus(); CHANGE });"#
        .replace(
            "CHANGE",
            if immediate {
                "field.blur();"
            } else {
                "field.disabled = true;"
            },
        )
}

/// Allow the host to compare the final page with a replay at the last
/// offered callback time. The browser checks only the visible reaction.
pub const LATE_FOCUS: &str = r#"const result = document.body.appendChild(document.createElement('output'));
result.id = 'result';
const field = document.body.appendChild(document.createElement('input'));
field.onblur = () => {
    document.body.dataset.visible = 'blurred';
    Promise.resolve().then(() => {
        document.body.dataset.done = 'yes';
        result.textContent = document.body.dataset.visible + ';' + document.body.dataset.done;
    });
};
setTimeout(() => { field.focus(); field.disabled = true; }, 600);"#;
