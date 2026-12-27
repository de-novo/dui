// Compare resolved SDK fields with the existing whole Apple declarations.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";

const from = {
  syntax: "inline",
  text: "style",
  location: { file: "View.swift", line: 1, column: 1, start: 0, end: 5 },
};
function fact(input: string, value: unknown, unit?: string) {
  const [platform, path] = input.split("/");
  return { platform, path, value, ...(unit ? { unit } : {}), from };
}
type Fact = Parameters<typeof convertElements>[0][number][number];
const convertElement = (fields: Fact[]) => convertElements([fields])[0];
const withValue = (fields: Fact[], index: number, value: unknown) =>
  fields.map((field, i) => (i === index ? { ...field, value } : field));

function parity(fields: Fact[], whole: Fact, count = 1) {
  const expected = convertElement([whole]);
  assert.deepEqual(expected.unresolvedStyle, []);
  assert.equal(expected.style.length, count);
  for (const style of expected.style) assert.deepEqual(style.from, from);
  assert.deepEqual(convertElement([...fields].reverse()), expected);
  const [first, ...rest] = fields;
  const other = { ...from, location: { ...from.location, file: "Other.swift" } };
  const failures = convertElements([
    ...fields.map((_, i) => fields.filter((_, j) => j !== i)),
    ...fields.map((_, i) => withValue(fields, i, false)),
    [{ ...first, from: other }, ...rest],
    [{ ...first, unit: "px" }, ...rest],
    [...fields, first],
  ]);
  for (const result of failures) {
    assert.deepEqual(result.style, []);
    assert.ok(result.unresolvedStyle.length > 0);
  }
  const split = convertElement([{ ...first, state: "selected" }, ...rest]);
  assert.deepEqual(split.style, []);
  assert.ok(split.unresolvedStyle.length > 0);
  assert.ok(split.parts?.length);
  assert.deepEqual(split.parts[0].style, []);
  const [issue] = split.parts[0].unresolvedStyle;
  assert.ok("location" in issue);
  assert.deepEqual(issue.location, from.location);
}

const cells = (name: string, rows: string, values: number[]) =>
  values.map((value, i) => {
    const width = values.length / rows.length;
    const row = rows[Math.floor(i / width)];
    return fact(`iOS/${name}.${rows === "rgba" ? "" : "m"}${row}${(i % width) + 1}`, value);
  });

test("CATransform3D and ProjectionTransform preserve perspective, translation and origin", () => {
  const matrix = [1, 0, 0, 0.125, 0, 1, 0, 0, 0, 0, 1, 0, -4, 7, 0, 1];
  const layer = cells("QuartzCore.CATransform3D", "1234", matrix);
  parity(layer, fact("iOS/QuartzCore.CALayer.transform", matrix));
  const args = Object.fromEntries(
    layer.map(({ path, value }) => [path.split(".").at(-1), { value }]),
  );
  const api =
    "QuartzCore.CATransform3D.init(" +
    Object.keys(args)
      .map((key) => key + ":")
      .join("") +
    ")";
  const projection = {
    api: "SwiftUICore.ProjectionTransform.init(_:)",
    args: { m: { value: { api, args } } },
  };
  parity(
    cells("SwiftUICore.ProjectionTransform", "123", [1, 0, 0.125, 0, 1, 0, -4, 7, 1]),
    fact("iOS/SwiftUI.View.projectionEffect(_:)", { transform: { value: projection } }),
    3,
  );
});

test("ColorMatrix fields include all four biases and the alpha row", () => {
  const fields = cells(
    "SwiftUICore.ColorMatrix",
    "rgba",
    [0.5, 0, 0, 0, 0.1, 0, 0.75, 0, 0, 0.2, 0, 0, 1, 0, -0.1, 0, 0, 0, 1, 0.25],
  );
  const matrix = Object.fromEntries(
    fields.map(({ path, value }) => [path.split(".").at(-1), value]),
  );
  parity(fields, fact("iOS/SwiftUICore.GraphicsContext.Filter.colorMatrix(_:)", matrix));
  const changed = convertElement(withValue(fields, 0, 0.75)).style[0].value;
  assert.ok("operations" in changed && Array.isArray(changed.operations));
  assert.equal(changed.operations[0].values[0], 0.75);
});

test("NSShadow needs the offset, blur and color from one toolkit and declaration", () => {
  const shadow = {
    shadowOffset: { width: -2, height: 4 },
    shadowBlurRadius: 3,
    shadowColor: [32, 64, 128, 255],
  };
  const fields = (name: string) => [
    fact(name + ".shadowColor", shadow.shadowColor),
    fact(name + ".shadowBlurRadius", shadow.shadowBlurRadius, "dp"),
    fact(name + ".shadowOffset", shadow.shadowOffset, "dp"),
  ];
  const ui = fields("iOS/UIKit.NSShadow");
  const app = fields("macOS/AppKit.NSShadow");
  for (const group of [ui, app]) {
    parity(group, fact("iOS/UIKit.NSAttributedString.Key.shadow", shadow, "dp"));
    const clear = convertElement(withValue(group, 1, 0)).style[0].value;
    assert.ok("layers" in clear && Array.isArray(clear.layers));
    assert.equal(clear.layers[0].blur.value, 0);
  }
  const mixed = convertElement([ui[0], app[1], app[2]]);
  assert.deepEqual(mixed.style, []);
  assert.ok(mixed.unresolvedStyle.length > 0);
});
