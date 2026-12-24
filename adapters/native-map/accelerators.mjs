// The keys of a keyboard shortcut that an application writes as one text, such as
// `<Control><Shift>a` of GTK, as the texts that a shortcut label shows.
const MODIFIERS = {
  control: "Ctrl", ctrl: "Ctrl", primary: "Ctrl", shift: "Shift", alt: "Alt", mod1: "Alt", super: "Super", meta: "Meta", hyper: "Hyper",
};
const KEYS = { comma: ",", period: ".", slash: "/", backslash: "\\", minus: "-", plus: "+", equal: "=", space: "Space", question: "?", Return: "Enter", Escape: "Esc", Page_Up: "Page Up", Page_Down: "Page Down" };

/** A shortcut as one text from the names of its key and its modifiers in GDK, such as
 * `GDK_KEY_s` and `GDK_CONTROL_MASK`. */
export function acceleratorOf(key, modifiers = []) {
  const names = [modifiers].flat().map((name) => `<${String(name).replace(/^GDK_/, "").replace(/_MASK$/, "")}>`);
  return names.join("") + String(key).replace(/^GDK_KEY_/, "");
}

/** The texts of the keys, or `undefined` for a shortcut that names no single key. */
export function acceleratorKeys(value) {
  const [, before, key] = (typeof value === "string" && value.match(/^((?:<\w+>)*)(\w+)$/)) || [];
  if (!key) return;
  const modifiers = [...before.matchAll(/<(\w+)>/g)].map(([, name]) => MODIFIERS[name.toLowerCase()]);
  if (modifiers.includes(undefined)) return;
  const known = Object.hasOwn(KEYS, key) ? KEYS[key] : key.length === 1 ? key.toUpperCase() : /^(F\d+|Tab|Delete|Insert|Home|End|Up|Down|Left|Right)$/.test(key) ? key : undefined;
  return known && [...modifiers, known];
}

// The signs of the modifiers in the order in which macOS writes them.
const SIGNS = { control: "⌃", option: "⌥", shift: "⇧", command: "⌘" };

/** The key equivalent of a menu item as macOS writes it: the key, and the signs of the others that
 * stand before it, such as `C` and `⇧⌘`. A capital letter stands for the shift key too, and
 * without other modifiers it goes with the command key. The list is empty when there is none, and
 * `undefined` stands for a key that has no sign of its own here. */
export function keySigns(key, modifiers = ["command"]) {
  if (key === "") return [];
  const names = [modifiers].flat().map((name) => String(name).split(".").at(-1));
  if (typeof key !== "string" || !/^[!-~]$/.test(key) || names.some((name) => !Object.hasOwn(SIGNS, name))) return;
  const held = new Set(/^[A-Z]$/.test(key) ? [...names, "shift"] : names);
  const signs = Object.keys(SIGNS).filter((name) => held.has(name)).map((name) => SIGNS[name]);
  return [key.toUpperCase(), signs.join("")];
}
