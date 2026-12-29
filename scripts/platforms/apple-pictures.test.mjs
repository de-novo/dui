// The room and the limits of a picture in a control of UIKit, as Mac Catalyst 26.5 draws them.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { convertCase } from "./surroundings-proofs.mjs";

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

/** A background that adds the margins of its view, 8 at each edge, at the edges that a set names. */
function withMargins(edges) {
  const facts = [["UIKit.UIBackgroundConfiguration.edgesAddingLayoutMarginsToBackgroundInsets", edges, { direction: "ltr" }]];
  const around = [["UIKit.UIView.directionalLayoutMargins", { top: 8, leading: 8, bottom: 8, trailing: 8 }]];
  const [{ style, open }] = convertCase({ platform: "iOS", facts, around });
  return { open, insets: Object.fromEntries(style.map(([property, { value }]) => [property, value])) };
}

test("each edge puts the picture of a button on its side, and the margins of a view into that side of its background", () => {
  const directions = { leading: "row", trailing: "row-reverse", top: "column", bottom: "column-reverse" };
  const sides = { leading: "left", trailing: "right", top: "top", bottom: "bottom" };
  for (const edge of Object.keys(directions)) {
    const name = { api: `UIKit.UIDirectionalRectEdge.${edge}` };
    assert.deepEqual(styleOf([["UIButton.Configuration.imagePlacement", name]]), { direction: directions[edge] }, edge);
    const { insets } = withMargins([name]);
    for (const side of Object.values(sides)) assert.equal(insets[side], side === sides[edge] ? 8 : 0, `${edge}: ${side}`);
  }
  assert.match(withMargins(["sideways"]).open[0], /The edge "sideways" is not known/);
});

test("a size of 0 neither keeps room for a picture nor limits it", () => {
  assert.deepEqual(styleOf([["UIListContentConfiguration.ImageProperties.reservedLayoutSize", size(80, 0)]]), { minWidth: 80, minHeight: "auto" });
  for (const owner of ["UIListContentConfiguration", "UIContentUnavailableConfiguration"]) assert.deepEqual(styleOf([[`${owner}.ImageProperties.maximumSize`, size(20, 0)]]), { maxWidth: 20, maxHeight: "none" });
});
