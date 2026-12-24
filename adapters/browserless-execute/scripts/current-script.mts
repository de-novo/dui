// `document.currentScript` (HTML, "execute the script element"). A classic script stays the
// current one through the microtask checkpoint that ends it, so promise reactions of its own
// turn still see it.
import { window } from "../host/sandbox.mjs";

let current: Element | null = null;
let installed = false;

function install() {
  installed = true;
  Object.defineProperty(window.document, "currentScript", {
    configurable: true,
    get: () => current,
  });
}

/** Runs `run` while `script` is the current script; a script in a shadow tree never is. */
export function runAsCurrentScript<Result>(script: Element, run: () => Result): Result {
  if (!installed) install();
  const before = current;
  current = script.getRootNode() === window.document ? script : null;
  const own = current;
  try {
    return run();
  } finally {
    // The host empties its microtask queue before it takes the next immediate callback.
    if (before) current = before;
    else
      setImmediate(() => {
        if (current === own) current = null;
      });
  }
}
