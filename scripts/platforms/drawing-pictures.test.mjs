import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";

const swift = (name, value) => ({
  platform: "iOS",
  path: `SwiftUICore.GraphicsContext.${name}`,
  value,
});
const compose = (path, value) => ({
  platform: "Compose",
  path: `androidx.compose.ui.${path}`,
  value,
});
const rect = { left: 0, top: 0, right: 40, bottom: 20 };
const size = { width: 40, height: 20 };
const draw = (...facts) => convertDrawing(facts, size).commands;
const shaded = (shader, more = {}) =>
  draw(
    compose("graphics.Canvas.drawRect", { rect, paint: { shader, ...more } }),
  )[0].paint;

test("a picture at an anchor keeps its own size", () => {
  const at = { point: { x: 9, y: 8 }, anchor: { x: 0.5, y: 1 } };
  const [image] = draw(
    swift("draw(_:at:anchor:)", { asset: "a.png", scale: 2, ...at }),
  );
  assert.deepEqual(image, {
    op: "image",
    image: { kind: "asset", asset: "a.png" },
    x: 9,
    y: 8,
    anchor: [0.5, 1],
    pixelsPerUnit: 2,
    opacity: 1,
    blend: "source-over",
  });
  const [symbol] = draw(swift("draw(_:at:anchor:)", { element: "dot", ...at }));
  assert.deepEqual(symbol.image, { kind: "element", element: "dot" });
  const [text] = draw(
    swift("draw(_:at:anchor:)", {
      text: "a",
      font: { families: ["x"], size: 9 },
      ...at,
    }),
  );
  assert.equal(text.op, "textBox");
});

test("a shading replaces the colors of a picture and keeps its alpha", () => {
  const commands = draw(
    swift("draw(_:in:style:)", {
      asset: "a.png",
      rect,
      shading: { color: "#0000ff80" },
    }),
  );
  assert.deepEqual(
    commands.map((command) => command.op),
    ["beginLayer", "image", "fill", "endLayer"],
  );
  assert.equal(commands[2].paint.blend, "source-in");
  assert.deepEqual(commands[2].path.segments[0], {
    kind: "move",
    x: -1,
    y: -1,
  });
});

test("a picture drawn without smoothing is its rectangle filled with it", () => {
  const [fill] = draw(
    swift("draw(_:in:style:)", {
      asset: "a.png",
      rect,
      style: { antialiased: false },
    }),
  );
  assert.equal(fill.op, "fill");
  assert.equal(fill.paint.antialias, false);
  assert.deepEqual(fill.paint.source.image, { kind: "asset", asset: "a.png" });
});

test("a sprite is a part of the atlas its sprites are drawn into", () => {
  const atlas = {
    width: 32,
    height: 16,
    sprites: [
      { rect: { left: 0, top: 0, right: 16, bottom: 16 }, asset: "a.png" },
      {
        rect: { left: 16, top: 0, right: 32, bottom: 16 },
        drawing: {
          facts: [compose("graphics.Canvas.drawRect", { rect })],
          width: 8,
          height: 8,
        },
      },
    ],
  };
  const [image] = draw(
    compose("graphics.Canvas.drawImageRect", {
      atlas,
      sourceRect: { left: 16, top: 0, right: 32, bottom: 16 },
      rect,
      paint: { filterQuality: "none" },
    }),
  );
  assert.deepEqual(image.sourceRect, [16, 0, 16, 16]);
  assert.equal(image.interpolation, "none");
  assert.equal(image.image.drawing.source, "compose-draw-scope");
  assert.deepEqual(
    image.image.drawing.commands.map(({ image: of, x, width }) => [
      of.kind,
      x,
      width,
    ]),
    [
      ["asset", 0, 16],
      ["drawing", 16, 16],
    ],
  );
});

test("image shaders tile a picture, and two shaders make one paint", () => {
  const image = {
    kind: "image",
    image: { asset: "a.png" },
    tileX: "repeated",
    tileY: "decal",
  };
  const paint = shaded(image, { antialias: false, dither: true });
  assert.deepEqual(
    [paint.source.tileX, paint.source.tileY],
    ["repeat", "decal"],
  );
  assert.deepEqual([paint.antialias, paint.dither], [false, true]);
  const both = shaded({
    kind: "composite",
    dst: image,
    src: {
      kind: "linear",
      from: { x: 0, y: 0 },
      to: { x: 9, y: 0 },
      colors: ["#000000", "#ffffff"],
    },
    blend: "source-in",
  });
  assert.deepEqual(
    [both.source.destination.kind, both.source.source.kind, both.source.blend],
    ["image", "linearGradient", "source-in"],
  );
});

test("a tiled part of a SwiftUI image keeps its place in the image", () => {
  const { source } = shaded({
    kind: "tiledImage",
    image: { asset: "a.png", size: { width: 16, height: 16 }, scale: 2 },
    origin: { x: 3, y: 0 },
    unitRect: { left: 0.25, top: 0.25, right: 0.75, bottom: 0.75 },
    scale: 2,
  });
  assert.deepEqual(
    [source.x, source.y, source.width, source.height],
    [11, 8, 16, 16],
  );
  assert.deepEqual(source.sourceRect, [8, 8, 16, 16]);
});

test("the glyphs of a range are filled where the whole text puts them", () => {
  const [box] = draw(
    compose("graphics.Canvas.drawPath", {
      path: {
        textRange: {
          text: "one two",
          rect,
          range: [4, 7],
          font: { families: ["x"], size: 9 },
        },
      },
      paint: { color: "#ff0000", style: "stroke", strokeWidth: 1 },
    }),
  );
  assert.deepEqual(
    [box.op, box.range, box.stroke.width],
    ["textBox", [4, 7], 1],
  );
});

test("a UIKit pattern starts at the origin of the context under any transform", () => {
  const { commands: all } = convertDrawing(
    [
      swift("scaleBy(x:y:)", { x: 2, y: 2 }),
      {
        platform: "iOS",
        path: "UIKit.UIImage.drawAsPattern(in:)",
        value: {
          asset: "tile.png",
          size: { width: 8, height: 6 },
          rect: { left: 5, top: 3, right: 19, bottom: 15 },
        },
      },
    ],
    { width: 40, height: 30 },
  );
  const commands = all.filter(({ op }) => op !== "transform");
  assert.deepEqual(
    commands.map(({ op }) => op),
    ["save", "clip", "setTransform", "fill", "restore"],
  );
  assert.deepEqual(commands[2].matrix, [1, 0, 0, 1, 0, 0]);
  const { x, y, width, height, tileX } = commands[3].paint.source;
  assert.deepEqual([x, y, width, height, tileX], [0, 0, 8, 6, "repeat"]);
});
