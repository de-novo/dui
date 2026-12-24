import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";

const rect = { left: 40, top: 40, right: 120, bottom: 120 };
const draw = (name, outline, shadow) =>
  convertDrawing(
    [
      {
        platform: "Compose",
        path: `androidx.compose.ui.graphics.shadow.ShadowContext.${name}`,
        value: { outline, shadow: { color: "#ff000080", ...shadow } },
      },
    ],
    { width: 160, height: 160 },
  ).commands;
const drop = (...args) => draw("createDropShadowPainter", ...args);
const inner = (...args) => draw("createInnerShadowPainter", ...args);
const of = (commands, op) => commands.filter((command) => command.op === op);
const bounds = ({ path }) => {
  const points = path.segments.filter(({ x }) => x !== undefined);
  return [
    Math.min(...points.map(({ x }) => x)),
    Math.max(...points.map(({ x }) => x)),
  ];
};
const rectangle = { kind: "rectangle", rect };

test("a drop shadow is the grown outline blurred, and ends a radius outside it", () => {
  const commands = drop(rectangle, {
    radius: 10,
    spread: 6,
    offset: { x: 5, y: 0 },
  });
  const [layer] = of(commands, "beginLayer").filter(({ filters }) => filters);
  assert.equal(layer.filters[0].kind, "blur");
  assert.ok(Math.abs(layer.filters[0].stdDeviationX - 6.2735) < 1e-9);
  assert.deepEqual(bounds(of(commands, "fill")[0]), [34, 126]);
  assert.deepEqual(bounds(of(commands, "clip")[0]), [29, 141]);
  const ink = of(commands, "fill")[1].paint;
  assert.deepEqual([ink.source.color, ink.blend], ["#ff000080", "source-in"]);
});

test("an inner shadow is what the blurred inner outline leaves of the shape", () => {
  const commands = inner(rectangle, {
    radius: 0,
    spread: 6,
    blend: "multiply",
  });
  const [whole, layer] = of(commands, "beginLayer");
  assert.equal(whole.blend, "multiply");
  assert.deepEqual(
    [layer.filters[0].only, layer.filters[0].inverted],
    [true, true],
  );
  assert.deepEqual(bounds(of(commands, "clip")[0]), [40, 120]);
  assert.deepEqual(bounds(of(commands, "fill")[0]), [46, 114]);
});

test("round corners keep their radius, and a path is grown by a band along it", () => {
  const radii = [{ x: 20, y: 20 }];
  const [fill] = of(
    drop({ kind: "rounded", rect, radii }, { spread: 6 }),
    "fill",
  );
  const arc = fill.path.segments.find(({ kind }) => kind === "arc");
  assert.deepEqual([arc.rx, arc.cx], [20, 106]);
  const path = { data: "M40 40 L120 40 L40 120 Z" };
  const band = (commands) => of(commands, "stroke")[0];
  const outward = band(drop({ kind: "generic", rect, path }, { spread: 6 }));
  assert.deepEqual(
    [outward.stroke.width, outward.paint.blend],
    [12, "source-over"],
  );
  const inward = band(inner({ kind: "generic", rect, path }, { spread: 6 }));
  assert.equal(inward.paint.blend, "destination-out");
});

test("a shadow with a brush is inked with the brush in place of a color", () => {
  const shader = {
    kind: "linear",
    from: { x: 40, y: 0 },
    to: { x: 120, y: 0 },
    colors: ["#ff0000ff", "#0000ffff"],
  };
  const commands = drop(rectangle, { radius: 4, color: undefined, shader });
  assert.deepEqual(of(commands, "unsupported"), []);
  const { source, blend } = of(commands, "fill")[1].paint;
  assert.deepEqual([source.kind, blend], ["linearGradient", "source-in"]);
});
