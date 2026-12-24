import assert from "node:assert/strict";
import test from "node:test";
import { gapsGone, reportGaps, reportSkipped, reportWithoutPicture, windowEnd } from "./picture-diff.mjs";

test("only the partly covered end of a window of broken size is past it", () => {
  const picture = { width: 2, height: 2, channels: 4, pixels: Uint8Array.from([0, 255, 255, 255].flatMap((alpha) => [9, 9, 9, alpha])) };
  picture.pixels[7] = 18;
  picture.pixels[15] = 18;
  const past = (size, scale = 1) => {
    const end = windowEnd(picture, size, scale);
    return [0, 1].flatMap((y) => [0, 1].map((x) => end(x, y)));
  };
  assert.deepEqual(past({ width: 1.07, height: 2 }), [false, true, false, true]);
  assert.deepEqual(past({ width: 2, height: 1.5 }), [false, false, false, true]);
  assert.deepEqual(past({ width: 2, height: 2 }), [false, false, false, false]);
  assert.deepEqual(past({ width: 1.5, height: 1 }, 2), [false, false, false, false]);
  picture.pixels[11] = 0;
  assert.deepEqual(past({ width: 2, height: 2 }), [false, false, false, false]);
  picture.pixels[15] = 0;
  assert.deepEqual(past({ width: 2, height: 2 }), [false, false, true, true]);
});

test("every picture with pixels past the window is named", () => {
  const rows = [{ id: "button", scene: "light", skipped: 3 }, { id: "switch", scene: "dark", skipped: 0 }, { id: "broken", scene: "dark" }];
  assert.deepEqual(reportSkipped(rows), ["past the window's end: button (light) 3 px", "1 pictures with differing pixels past the window's end, not counted"]);
});

test("a known difference is counted, named with its side and reason, and missed once it is gone", () => {
  const row = { id: "half", scene: "light", verdict: "near", pixels: 80, gap: { of: "host", what: "whole points" } };
  assert.deepEqual(reportGaps([row, { id: "other", scene: "light", verdict: "near", pixels: 9 }]), ["known difference of host: half (light) near, 80 px: whole points", "1 pictures show a known difference, counted as what they are"]);
  assert.equal(gapsGone([row]), false);
  assert.deepEqual(reportGaps([{ ...row, verdict: "equal", pixels: 0 }])[0], "known difference is gone: half (light)");
  assert.equal(gapsGone([{ ...row, verdict: "equal", pixels: 0 }]), true);
  assert.deepEqual(reportGaps([{ id: "other", scene: "light", verdict: "equal", pixels: 0 }]), []);
});

test("a measured case without a picture of the host is named and not left out in silence", () => {
  assert.deepEqual(reportWithoutPicture([]), []);
  assert.deepEqual(reportWithoutPicture(["switch-on", "link"]), ["2 measured cases have no picture of the host and are not compared: switch-on, link"]);
});
