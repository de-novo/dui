// The keys of a menu entry as Flutter writes them beside it, such as `Ctrl+S`: the names of the
// keys in the language of the app, or the signs of Apple's keyboards on macOS and iOS.
// https://api.flutter.dev/flutter/material/MenuItemButton/shortcut.html
const isText = (value) => typeof value === "string";
const own = (object, key) => (Object.hasOwn(object, key) ? object[key] : undefined);

// The order of the modifiers before the key, with the sign of each on Apple's platforms.
const NAMED = ["alt", "control", "meta", "shift"];
const SIGNS = { control: "⌃", alt: "⌥", shift: "⇧", meta: "⌘" };
const ARROWS = { arrowLeft: "←", arrowRight: "→", arrowUp: "↑", arrowDown: "↓", enter: "↵" };
// Keys that write one sign, by their names in `LogicalKeyboardKey`.
const MARKS = {
  exclamation: "!", quote: '"', numberSign: "#", dollar: "$", percent: "%", ampersand: "&", quoteSingle: "'", parenthesisLeft: "(", parenthesisRight: ")", asterisk: "*", add: "+",
  comma: ",", minus: "-", period: ".", slash: "/", colon: ":", semicolon: ";", less: "<", equal: "=", greater: ">", question: "?", at: "@", bracketLeft: "[", backslash: "\\",
  bracketRight: "]", caret: "^", underscore: "_", backquote: "`", braceLeft: "{", bar: "|", braceRight: "}", tilde: "~", tab: "Tab",
};

/** A key as the menu writes it, or `undefined` for one whose name is not known. */
function keyText(name, say) {
  const [, letter] = /^(?:key([A-Z])|digit(\d)|(F\d+))$/i.exec(name)?.filter(Boolean) ?? [];
  if (letter) return letter.toUpperCase();
  return own(ARROWS, name) ?? own(MARKS, name) ?? (say(`material.keyboardKey${name[0].toUpperCase()}${name.slice(1)}`) || undefined);
}

/** The text of a `SingleActivator` or a `CharacterActivator`; `undefined` for another kind. */
export function shortcutText({ type, arguments: { trigger, character, ...given } = {} } = {}, { say, targetPlatform }) {
  const isKey = /(^|\.)SingleActivator$/.test(type);
  if (!isKey && !/(^|\.)CharacterActivator$/.test(type)) return;
  const last = isKey ? isText(trigger) && keyText(trigger.split(".").at(-1), say) : character;
  if (!isText(last) || !last) return;
  // The shift key is a part of the character that it writes.
  const isHeld = (name) => given[name] === true && (isKey || name !== "shift");
  if (["macos", "ios"].includes(targetPlatform)) return [...Object.keys(SIGNS).filter(isHeld).map((name) => SIGNS[name]), last].join(" ");
  const names = { alt: "Alt", control: "Control", meta: targetPlatform === "windows" ? "MetaWindows" : "Meta", shift: "Shift" };
  return [...NAMED.filter(isHeld).map((name) => say(`material.keyboardKey${names[name]}`)), last].join("+");
}
