// What GTK shows by a property of the widget itself, and the moment of a stream or an animation.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertWidget } from "./input-proofs.mjs";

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
