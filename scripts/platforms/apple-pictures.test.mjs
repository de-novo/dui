// The room and the limits of a picture in a control of UIKit, as Mac Catalyst 26.5 draws them.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "./convert.mjs";

const from = { syntax: "inline", text: "test", location: { file: "test", line: 1, column: 1, start: 0, end: 4 } };
const styleOf = (facts, on) => {
  const made = convertElement(facts.map(([path, value, unit]) => ({ platform: "iOS", path: `UIKit.${path}`, value, unit, from })));
  const target = on ? made.parts.find((part) => part.on === on) : made;
  assert.deepEqual(target.unresolvedStyle, []);
  return Object.fromEntries(target.style.map(({ property, value }) => [property, value.value]));
};
const dp = (value) => ({ value, unit: "dp" });
const size = (width, height) => ({ width: dp(width), height: dp(height) });

test("a button keeps room for its picture along the side where the picture stands", () => {
  const reserved = ["UIButton.Configuration.imageReservation", 60, "dp"];
  assert.deepEqual(styleOf([reserved], "icon"), { minWidth: 60 });
  assert.deepEqual(styleOf([["UIButton.Configuration.imagePlacement", "top"], reserved], "icon"), { minHeight: 60 });
});

test("a size of 0 neither keeps room for a picture nor limits it", () => {
  assert.deepEqual(styleOf([["UIListContentConfiguration.ImageProperties.reservedLayoutSize", size(80, 0)]]), { minWidth: 80, minHeight: "auto" });
  for (const owner of ["UIListContentConfiguration", "UIContentUnavailableConfiguration"]) assert.deepEqual(styleOf([[`${owner}.ImageProperties.maximumSize`, size(20, 0)]]), { maxWidth: 20, maxHeight: "none" });
});
