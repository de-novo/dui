import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlScreen } from "./controls.mjs";

const location = { file: "Screen", line: 12, column: 3, start: 54, end: 56 };
const screen = (platform, type, args) => controlScreen({ platform, type, arguments: args, location }, convertElement).node;
const reasons = (node) => node.unresolvedStyle.map((issue) => {
  assert.deepEqual(issue.location, location);
  return issue.reason;
});

test("decimal text chooses the same scale icon without hiding a separate numeric binding diagnostic", () => {
  const icons = ["audio-volume-muted-symbolic", "audio-volume-high-symbolic"];
  const scale = (args) => screen("gtk", "GtkScaleButton", { icons, lower: 0, upper: 100, value: 100, ...args });
  for (const [key, value, index] of [["value", "0", 0], ["lower", "  01  ", 1], ["upper", "  01  ", 1]]) {
    const node = scale({ [key]: value });
    assert.equal(node.children[0].symbol.name, icons[index]);
    assert.deepEqual(reasons(node), ["The argument " + key + " of GtkScaleButton is not a known part of the control"]);
  }
  for (const lower of [null, true, [], "", "∞", "NaN", "100"]) {
    const node = scale({ lower });
    assert.equal(node.children, undefined);
    assert.match(reasons(node)[0], /argument icons/);
  }
});

test("an invalid sheet alignment leaves the original background in place", () => {
  const backdrop = { type: "SwiftUICore.Image", arguments: { _: "paper" } };
  const sheet = (args) => screen("macos", "SwiftUI.Sheet", { backdrop, ...args });
  const prior = sheet({});
  for (const backdropAlignment of [[true, false], [null], true, { type: "Item" }, -1, { a: 1 }, {}, false, { name: "🐈" }]) {
    const node = sheet({ backdropAlignment });
    assert.deepEqual(node.children, prior.children);
    assert.deepEqual(node.control.slots, prior.control.slots);
    assert.match(reasons(node)[0], /backdropAlignment/);
  }
  assert.equal(sheet({ backdropAlignment: "bottomTrailing" }).children[0].tag, "place");
});

test("a malformed package cannot silently select the application's unqualified icon font", () => {
  const icon = (fontPackage) => screen("flutter", "widgets.Icon", {
    icon: { type: "widgets.IconData", arguments: { codePoint: 128586, fontFamily: "Brand", fontPackage } },
  });
  assert.deepEqual(icon("brand").symbol.glyph.families, ["packages/brand/Brand"]);
  assert.deepEqual(icon(null).symbol.glyph.families, ["Brand"]);
  const invalid = icon(["A", "B", "C"]);
  assert.equal(invalid.symbol, undefined);
  assert.match(reasons(invalid)[0], /argument icon/);
});

test("an excessive segment count leaves prior labels intact and reports the argument", () => {
  const segments = (segmentCount) => screen("macos", "AppKit.NSSegmentedControl", { labels: ["One", "Two"], segmentCount });
  const previous = segments(2);
  const invalid = segments(4097);
  assert.deepEqual(invalid.children, previous.children);
  assert.match(reasons(invalid)[0], /segmentCount/);
});
