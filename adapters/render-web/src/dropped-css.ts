// Declarations the browser drops. A value Chrome does not parse vanishes without an error, so
// a cell whose target or reference writes one can match its baseline or its target by
// accident. `check` installs the watcher before the renderer runs and reads both lists after
// the page settles; a supported cell with any dropped declaration fails.

/**
 * A page script: every style write of the renderer (`setProperty`, a property setter or
 * `cssText`) whose non-empty value `CSS.supports` rejects goes to `window.__duiDroppedCss`.
 */
export const WATCH_DROPPED_CSS = `(() => {
  const dropped = [];
  window.__duiDroppedCss = dropped;
  const split = ${String(splitDeclarations)};
  const check = (name, value) => {
    const text = String(value ?? "").replace(/\\s*!important\\s*$/, "").trim();
    if (text && !name.startsWith("--") && !CSS.supports(name, text)) dropped.push(name + ": " + text);
  };
  const cssName = (key) =>
    (/^webkit[A-Z]/.test(key) ? "-" : "") + key.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
  for (let proto = Object.getPrototypeOf(document.body.style); proto && proto !== Object.prototype; proto = Object.getPrototypeOf(proto)) {
    for (const key of Object.getOwnPropertyNames(proto)) {
      const descriptor = Object.getOwnPropertyDescriptor(proto, key);
      if (!descriptor || typeof descriptor.set !== "function") continue;
      const write = descriptor.set;
      const watched = key === "cssText"
        ? function (value) { for (const [name, text] of split(String(value ?? ""))) check(name, text); write.call(this, value); }
        : key === "cssFloat" || key === "parentRule"
          ? write
          : function (value) { check(cssName(key), value); write.call(this, value); };
      Object.defineProperty(proto, key, { ...descriptor, set: watched });
    }
    const own = Object.getOwnPropertyDescriptor(proto, "setProperty");
    if (own && typeof own.value === "function") {
      const setProperty = own.value;
      Object.defineProperty(proto, "setProperty", { ...own, value: function (name, value, priority) {
        check(String(name), value);
        return setProperty.call(this, name, value, priority);
      } });
    }
  }
})();`;

/**
 * A page expression: the declarations of the reference and baseline stages, in style
 * attributes and style elements, that `CSS.supports` rejects.
 */
export const DROPPED_REFERENCE_CSS = `(() => {
  const split = ${String(splitDeclarations)};
  const out = [];
  const check = (where, name, text) => {
    const value = text.replace(/\\s*!important\\s*$/, "").trim();
    if (value && !name.startsWith("--") && !CSS.supports(name, value)) out.push(where + " " + name + ": " + value);
  };
  for (const id of ["reference", "baseline"]) {
    const root = document.getElementById(id);
    if (!root) continue;
    for (const element of root.querySelectorAll("[style]"))
      for (const [name, text] of split(element.getAttribute("style") ?? "")) check(id, name, text);
    for (const sheet of root.querySelectorAll("style"))
      // Font face rules hold descriptors, not properties.
      for (const block of (sheet.textContent ?? "").matchAll(/(@[\\w-]+)?[^{}]*\\{([^{}]*)\\}/g))
        if (block[1] !== "@font-face") for (const [name, text] of split(block[2])) check(id, name, text);
  }
  return out;
})()`;

/** The `name: value` pairs of a declaration list, split outside brackets and quotes. */
export function splitDeclarations(text: string): [string, string][] {
  const parts: string[] = [];
  let depth = 0;
  let quote = "";
  let start = 0;
  for (let index = 0; index < text.length; index++) {
    const char = text[index];
    if (quote) {
      if (char === "\\") index++;
      else if (char === quote) quote = "";
    } else if (char === '"' || char === "'") quote = char;
    else if (char === "(" || char === "[") depth++;
    else if (char === ")" || char === "]") depth--;
    else if (char === ";" && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(text.slice(start));
  const out: [string, string][] = [];
  for (const part of parts) {
    const colon = part.indexOf(":");
    if (colon < 0) continue;
    const name = part.slice(0, colon).trim().toLowerCase();
    if (name) out.push([name, part.slice(colon + 1).trim()]);
  }
  return out;
}
