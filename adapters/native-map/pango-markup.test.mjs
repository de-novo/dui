import assert from "node:assert/strict";
import test from "node:test";
import { pangoMarkup } from "./pango-markup.mjs";

const declared = (node) => Object.fromEntries(node.declares);

test("a text with tags becomes texts and inline boxes", () => {
  const [before, bold, after] = pangoMarkup("Save <b>all <i>open</i></b> files");
  assert.deepEqual([before, after], ["Save ", " files"]);
  assert.equal(declared(bold).fontWeight, 700);
  assert.equal(bold.children[0], "all ");
  assert.equal(declared(bold.children[1]).fontStyle, "italic");
  assert.deepEqual(pangoMarkup("1 &lt; 2 &amp; &#169;"), ["1 < 2 & ©"]);
});

test("a span takes its attributes by their long and short names", () => {
  const [span] = pangoMarkup(`<span font_weight='bold' foreground="#FF0000" size="12pt" underline="single">Now</span>`);
  assert.deepEqual(declared(span), {
    display: "inline",
    fontWeight: 700,
    color: { kind: "color", value: "#ff0000" },
    fontSize: 16,
    textDecorationLine: "underline",
  });
  // 1024 units to a point, as `size="12288"` for 12 points.
  assert.equal(declared(pangoMarkup(`<span size="12288">Now</span>`)[0]).fontSize, 16);
});

test("markup that is not understood is not read in part", () => {
  for (const text of ["<b>open", "a</b>", "<b><i>x</b></i>", "<a href='x'>y</a>", "<span gravity='east'>x</span>", "a < b", "&nope;"])
    assert.equal(pangoMarkup(text), undefined, text);
});
