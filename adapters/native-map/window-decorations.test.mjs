import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const convert = (type, given, environment) => controlTree({ platform: "gtk", type, location, arguments: given, environment }, () => ({}));
const label = { type: "GtkLabel", arguments: { label: "Inbox" } };
const leftOut = ({ control: { numbers = {} } }) => Object.keys(numbers).sort();
/** The buttons that each side of a header bar leaves out. */
function sides({ control: { slots = {} }, children }) {
  const at = (slot) => (slots[slot] ?? []).map((id) => children.find((child) => child.id === id)).map((child) => (child.tag === "GtkWindowControls" ? leftOut(child) : child.tag));
  return { leading: at("leading"), trailing: at("trailing") };
}

test("the buttons of a window are those of its side of the layout", () => {
  const shown = (side, layout) => leftOut(convert("GtkWindowControls", { side, "decoration-layout": layout }));
  assert.deepEqual(shown("end", "menu:minimize,maximize,close"), []);
  assert.deepEqual(shown("end", "close:minimize"), ["without-close", "without-maximize"]);
  assert.deepEqual(shown("GTK_PACK_START", "close:minimize"), ["without-maximize", "without-minimize"]);
});

test("an order or a picture that the look does not have stays open", () => {
  const open = (side, layout) => convert("GtkWindowControls", { side, "decoration-layout": layout }).unresolvedStyle?.length;
  assert.equal(open("end", ":close,minimize"), 1);
  assert.equal(open("start", "icon:close"), 1);
  assert.equal(open("end", 3), 1);
});

test("a header bar has the buttons of the desktop unless it names its own", () => {
  const desktop = { "gtk-decoration-layout": "menu:close" };
  const bar = (given, environment) => sides(convert("GtkHeaderBar", { "title-widget": label, ...given }, environment));
  const only = (name) => [["close", "maximize", "minimize"].filter((one) => one !== name).map((one) => `without-${one}`)];
  assert.deepEqual(bar({}, desktop), { leading: [], trailing: only("close") });
  assert.deepEqual(bar({ "decoration-layout": "minimize:" }, desktop), { leading: only("minimize"), trailing: [] });
  assert.deepEqual(bar({ "show-title-buttons": false }, desktop), { leading: [], trailing: [] });
});
