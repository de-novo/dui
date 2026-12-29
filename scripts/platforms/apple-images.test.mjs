// The facts of Apple images: cap insets, orientation and alignment. The expected tiles and
// turns were measured with a numbered image on Mac Catalyst and macOS 26.5.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "../../adapters/native-map/context-proof.mts";

const IMAGE = "UIKit.UIImage.";
const RESIZABLE = `${IMAGE}resizableImage(withCapInsets:resizingMode:)`;
const SWIFTUI = "SwiftUICore.Image.resizable(capInsets:resizingMode:)";
const caps = (top, left, bottom, right) => ({ top, left, bottom, right });
const size = (width, height) => ({ width, height });
const v = (value) => ({ value });
const pct = (value) => ({ value, unit: "percent" });

function converted(platform, facts, imageSize = size(20, 40)) {
  const path = platform === "iOS" ? `${IMAGE}size` : "AppKit.NSImage.size";
  const around = imageSize ? [[path, imageSize]] : [];
  const [{ style, open = [] }] = convertCase({ platform, facts, around });
  return { ...Object.fromEntries(style), open };
}
const ios = (facts, imageSize) => converted("iOS", facts, imageSize);
const mac = (facts, imageSize) => converted("macOS", facts, imageSize);
const resizable = (insets, mode) => [RESIZABLE, { withCapInsets: v(insets), resizingMode: v(mode) }];
const NONE = { kind: "keyword", value: "none" };

test("cap insets are shares of the image, whose rest stretches or repeats", () => {
  const { imageSlice, open } = ios([resizable(caps(4, 5, 0, 10), "tile")]);
  assert.deepEqual(open, []);
  assert.deepEqual(imageSlice, {
    kind: "imageSlice",
    slice: { top: pct(10), right: pct(50), bottom: 0, left: pct(25) },
    repeat: { x: "repeatStart", y: "repeatStart" },
  });
  const stretched = ios([resizable(caps(4, 5, 0, 10), "stretch")]).imageSlice;
  assert.deepEqual(stretched.repeat, { x: "stretch", y: "stretch" });
});

test("an image without caps repeats whole or is the plain image", () => {
  assert.deepEqual(ios([resizable(caps(0, 0, 0, 0), "stretch")], null).imageSlice, NONE);
  const { slice, repeat } = ios([resizable(caps(0, 0, 0, 0), "tile")], null).imageSlice;
  assert.deepEqual(slice, { top: 0, right: 0, bottom: 0, left: 0 });
  assert.deepEqual(repeat, { x: "repeatStart", y: "repeatStart" });
  assert.equal(ios([[SWIFTUI, { resizingMode: v("stretch") }]], null).replacedContentFit.value, "fill");
});

test("AppKit repeats from the bottom, SwiftUI on macOS from the top", () => {
  const insets = { top: 4, left: 5, bottom: 4, right: 5 };
  const image = [["AppKit.NSImage.capInsets", insets], ["AppKit.NSImage.resizingMode", "tile"]];
  const scaling = (mode) => ["AppKit.NSImageView.imageScaling", mode];
  assert.deepEqual(mac([...image, scaling("scaleAxesIndependently")]).imageSlice.repeat, { x: "repeatStart", y: "repeatEnd" });
  assert.deepEqual(mac([...image, scaling("scaleNone")]).imageSlice, NONE);
  assert.match(mac(image).open[0], /how the view scales its image/);
  const edges = { top: 4, leading: 5, bottom: 4, trailing: 5 };
  const swiftui = mac([[SWIFTUI, { capInsets: v(edges), resizingMode: v("tile") }]]);
  assert.deepEqual(swiftui.imageSlice.repeat, { x: "repeatStart", y: "repeatStart" });
});

test("a view that keeps the size or the ratio of its image does not stretch the caps to its box", () => {
  const mode = (value) => [resizable(caps(4, 5, 4, 5), "stretch"), ["UIKit.UIView.contentMode", value]];
  assert.deepEqual(ios(mode("center")).imageSlice, NONE);
  assert.equal(ios(mode("scaleToFill")).imageSlice.kind, "imageSlice");
  assert.match(ios(mode("scaleAspectFit")).open[0], /keeps its ratio/);
});

test("a stretchable image stretches the one point after its caps", () => {
  const old = (left, top) => ios([[`${IMAGE}stretchableImage(withLeftCapWidth:topCapHeight:)`, { withLeftCapWidth: v(left), topCapHeight: v(top) }]]).imageSlice;
  assert.deepEqual(old(5, 0).slice, { top: 0, right: pct(70), bottom: 0, left: pct(25) });
  assert.deepEqual(old(0, 0), NONE);
});

test("an image turns as its orientation says", () => {
  const turn = (orientation) => ios([[`${IMAGE}imageOrientation`, orientation]]).imageOrientation.value;
  assert.deepEqual(["up", "right", "left", "leftMirrored", "rightMirrored"].map(turn), ["none", "rotate-90", "rotate-270", "flip-rotate-90", "flip-rotate-270"]);
  const init = `${IMAGE}init(cgImage:scale:orientation:)`;
  assert.equal(ios([[init, { cgImage: v("photo"), scale: v(2), orientation: v("down") }]]).imageOrientation.value, "rotate-180");
  const facts = [[`${IMAGE}withHorizontallyFlippedOrientation()`, {}]];
  const flipped = (orientation) => Object.fromEntries(convertCase({ platform: "iOS", facts, around: [[`${IMAGE}imageOrientation`, orientation]] })[0].style).imageOrientation.value;
  assert.deepEqual(["up", "upMirrored", "right"].map(flipped), ["flip", "none", "flip-rotate-270"]);
});

test("the alignment rectangle of an AppKit image is measured from the bottom", () => {
  const { open, ...insets } = mac([["AppKit.NSImage.alignmentRect", { x: 2, y: 4, width: 16, height: 30 }]]);
  assert.deepEqual(open, []);
  const values = Object.fromEntries(Object.entries(insets).map(([side, { value }]) => [side, value]));
  assert.deepEqual(values, { opticalInsetTop: 6, opticalInsetBottom: 4, opticalInsetStart: 2, opticalInsetEnd: 2 });
});
