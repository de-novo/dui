import assert from "node:assert/strict";
import { test } from "node:test";
import {
  isOmittedSvgResourceTag,
  isSvgGeometryTag,
  svgAttributeDecision,
} from "../src/features/model/svgGeometry.ts";

test("ordinary svg, group, and geometry tags are drawable", () => {
  for (const tag of [
    "svg",
    "g",
    "circle",
    "ellipse",
    "line",
    "path",
    "polygon",
    "polyline",
    "rect",
  ])
    assert.equal(isSvgGeometryTag(tag), true);
  assert.equal(isSvgGeometryTag("div"), false);
  assert.equal(isSvgGeometryTag("foreignObject"), false);
});

test("foreignObject, use, and image stay omitted resource tags", () => {
  for (const tag of ["foreignObject", "use", "image"]) {
    assert.equal(isOmittedSvgResourceTag(tag), true);
    assert.equal(isSvgGeometryTag(tag), false);
  }
  assert.equal(isOmittedSvgResourceTag("img"), false);
});

test("lowercased viewBox is written with SVG case", () => {
  assert.deepEqual(svgAttributeDecision("viewbox", "0 0 24 24"), {
    kind: "apply",
    name: "viewBox",
    value: "0 0 24 24",
  });
  assert.deepEqual(svgAttributeDecision("viewBox", "0 0 24 24"), {
    kind: "apply",
    name: "viewBox",
    value: "0 0 24 24",
  });
  assert.deepEqual(svgAttributeDecision("preserveaspectratio", "xMidYMid meet"), {
    kind: "apply",
    name: "preserveAspectRatio",
    value: "xMidYMid meet",
  });
});

test("literal geometry and paint attributes are copied", () => {
  assert.deepEqual(svgAttributeDecision("cx", 12), { kind: "apply", name: "cx", value: "12" });
  assert.deepEqual(svgAttributeDecision("r", "9"), { kind: "apply", name: "r", value: "9" });
  assert.deepEqual(svgAttributeDecision("d", "M7 12.5 L10.2 16"), {
    kind: "apply",
    name: "d",
    value: "M7 12.5 L10.2 16",
  });
  assert.deepEqual(svgAttributeDecision("stroke-width", "2"), {
    kind: "apply",
    name: "stroke-width",
    value: "2",
  });
  assert.deepEqual(svgAttributeDecision("fill", "#123456"), {
    kind: "apply",
    name: "fill",
    value: "#123456",
  });
  assert.deepEqual(svgAttributeDecision("fill", "currentColor"), {
    kind: "apply",
    name: "fill",
    value: "currentColor",
  });
});

test("missing, non-literal, and resource values stay unknown", () => {
  for (const raw of [undefined, null, true, false, Number.NaN, { d: "M0 0" }])
    assert.equal(svgAttributeDecision("d", raw).kind, "unknown");
  assert.equal(svgAttributeDecision("fill", "url(#shade)").kind, "unknown");
  assert.equal(svgAttributeDecision("fill", "url(https://example.test/paint.png)").kind, "unknown");
  assert.equal(svgAttributeDecision("href", "/icon.svg").kind, "unknown");
  assert.equal(svgAttributeDecision("xlink:href", "#glyph").kind, "unknown");
  assert.equal(svgAttributeDecision("src", "https://example.test/icon.svg").kind, "unknown");
  assert.equal(svgAttributeDecision("onclick", "alert(1)").kind, "unknown");
});

test("non-visual names are ignored rather than invented", () => {
  assert.equal(svgAttributeDecision("class", "mark").kind, "ignore");
  assert.equal(svgAttributeDecision("id", "status").kind, "ignore");
  assert.equal(svgAttributeDecision("style", "fill:red").kind, "ignore");
});
