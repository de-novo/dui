// What GTK shows by a property of the widget itself, and the moment of a stream or an animation.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { convertWidget } from "../../adapters/native-map/proof-host.mts";

const converted = (type, args) => convertWidget("gtk", { type, arguments: args });
const child = { type: "GtkLabel", arguments: { label: "A" } };

test("a revealer is closed until it reveals its child, and a bar is open until it is not revealed", () => {
  const isShown = (type, args) => converted(type, args).style?.display !== "none";
  assert.deepEqual([{}, { "reveal-child": false }, { "reveal-child": true, "child-revealed": true }].map((args) => isShown("GtkRevealer", { child, ...args })), [false, false, true]);
  for (const type of ["GtkActionBar", "GtkInfoBar"]) assert.deepEqual([{}, { revealed: true }, { revealed: false }].map((args) => isShown(type, args)), [true, true, false]);
});

test("a stream shows the picture of the moment, and is open without it", () => {
  const shown = (type, args) => {
    const { image, open } = converted("GtkPicture", { paintable: { type, arguments: args } });
    return [image, open?.length ?? 0];
  };
  assert.deepEqual(shown("GtkMediaFile", { file: "a.webm", playing: true, frame: "a.png" }), ["a.png", 0]);
  assert.deepEqual(shown("GtkMediaFile", { file: "a.webm" }), [undefined, 1]);
  assert.deepEqual(shown("GtkSvg", { resource: "a.svg", state: 0, playing: false }), ["a.svg", 0]);
  assert.deepEqual(shown("GtkSvg", { resource: "a.svg", state: 2, playing: true, frame: "b.png" }), ["b.png", 0]);
  assert.deepEqual([{ state: 2 }, { playing: true }].map((args) => shown("GtkSvg", { resource: "a.svg", ...args })[1]), [1, 1]);
  assert.equal(converted("GtkSvgWidget", { resource: "a.svg", state: 1, frame: "b.png" }).image, "b.png");
});

test("a window of shortcuts shows the section that it names, an open button its dialog, an edited cell its field", () => {
  const section = (name) => ({ type: "GtkShortcutsSection", arguments: { "section-name": name, title: name, children: [] } });
  const titles = (given, ...names) => (converted("GtkShortcutsWindow", { ...given, children: names.map(section) }).content ?? []).map(({ slots }) => slots.title[0]);
  assert.deepEqual(titles({}, "basics", "more"), ["basics"]);
  assert.deepEqual(titles({ "section-name": "more" }, "basics", "more"), ["more"]);
  assert.deepEqual(titles({ "section-name": "other" }, "basics"), []);

  const heading = { heading: "Open with", apps: [{ name: "Alpha" }] };
  const dialog = converted("GtkAppChooserButton", { ...heading, isDialogOpen: true }).content[0].content[0];
  assert.deepEqual([dialog.control.kind, dialog.control.variant, dialog.slots.heading], ["app-picker", "dialog", ["Open with"]]);
  assert.equal(converted("GtkAppChooserButton", heading).content, undefined);

  const cell = (given) => converted("GtkCellRendererSpin", { text: "3", digits: 2, ...given });
  const parts = ({ control, slots }) => [control.kind, slots.text];
  assert.deepEqual(parts(cell({})), ["text-label", ["3"]]);
  assert.deepEqual(parts(cell({ editing: true })), ["number-field", ["3.00"]]);
});

test("the text of a tooltip may be narrower than one line, so that a long one wraps", () => {
  for (const look of ["adwaita", "gtk"]) {
    const { controls } = JSON.parse(readFileSync(new URL(`../../rules/controls/${look}.v1.json`, import.meta.url), "utf8"));
    const { style, parts } = controls.tooltip.root;
    assert.ok(style.maxWidth > 0);
    for (const part of parts) assert.deepEqual([part.style.shrink, part.style.minWidth], [1, 0], `${look} ${part.name}`);
  }
});
