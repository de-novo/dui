import assert from "node:assert/strict";
import test from "node:test";
import { scrollViewActions } from "./scroll-views.mjs";

const rule = { scrollers: { down: "down", across: "across", hides: "hides", frame: "frame", document: "document" } };
const view = { type: "document", arguments: {} };

/** How much of the document each scroller shows, `[down, across]`: 0 for one that is there with
 * nothing to scroll, and `undefined` for one that is not there. */
function shares(size, given, style = ".legacy") {
  const found = { children: [view], style: [] };
  scrollViewActions.scrollers(found, style, { rule, given: { frame: [200, 120], document: { arguments: { frame: size } }, down: true, ...given } });
  const bars = [];
  const visit = (node) => (node.type === "AppKit.NSScroller" ? bars.push(node) : (node.children ?? []).forEach(visit));
  found.children.forEach(visit);
  const share = (isAcross) => {
    const bar = bars.find(({ arguments: args }) => (args.isAcross === true) === isAcross);
    return bar && (bar.arguments.knobProportion ?? 0);
  };
  return [share(false), share(true)];
}

test("a scroll view of the legacy style shows the scrollers that NSScrollView.tile() leaves", () => {
  // Read from an `NSScrollView` of 200 by 120 points: which scrollers are hidden, and their knobs.
  assert.deepEqual(shares([100, 300], {}), [0.4, undefined]);
  assert.deepEqual(shares([100, 60], {}), [0, undefined]);
  assert.deepEqual(shares([400, 300], { across: true }), [103 / 300, 183 / 400]);
  assert.deepEqual(shares([100, 115], { across: true }), [103 / 115, 0]);
});

test("a scroller goes when it has nothing to scroll and the view hides it then", () => {
  assert.deepEqual(shares([100, 60], { hides: true, across: true }), [undefined, undefined]);
  assert.deepEqual(shares([100, 115], { hides: true, across: true }), [undefined, undefined]);
  assert.deepEqual(shares([100, 300], { hides: true, across: true }), [0.4, undefined]);
  assert.deepEqual(shares([400, 300], { hides: true, across: true }), [103 / 300, 183 / 400]);
});

test("scrollers over the content are not drawn at rest", () => {
  assert.deepEqual(shares([400, 300], { across: true }, ".overlay"), [undefined, undefined]);
});
