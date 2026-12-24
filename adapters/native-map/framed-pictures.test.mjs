import assert from "node:assert/strict";
import test from "node:test";
import { contentRules } from "./content-rules.mjs";
import { framed } from "./framed-pictures.mjs";

const TYPE = "AppKit.NSImageView";
const rule = contentRules("macos", TYPE).exact.$frame;
const view = (more, facts = []) => ({ type: TYPE, id: "photo", arguments: { image: "photo.png", ...more }, facts });

test("a frame is a control around the picture, and each keeps what is said of it", () => {
  const [size, scaling] = [{ path: "AppKit.NSView.frame", value: 1 }, { path: `${TYPE}.imageScaling`, value: "scaleNone" }];
  const { id, control, facts, slots } = framed(view({ imageFrameStyle: ".photo" }, [size, scaling]), rule);
  assert.deepEqual([id, control, facts], ["photo", { kind: "image-view", variant: "photo" }, [size]]);
  const [picture] = slots.icon;
  assert.deepEqual([picture.arguments, picture.facts], [{ image: "photo.png" }, [scaling]]);
});

test("a view without a frame stays as it is, and its cell can have the frame", () => {
  for (const plain of [view({}), view({ imageFrameStyle: ".none" })]) assert.equal(framed(plain, rule), plain);
  const cell = { type: "AppKit.NSImageCell", arguments: { imageFrameStyle: "groove" } };
  assert.equal(framed(view({ cell }), rule).control.variant, "groove");
});
