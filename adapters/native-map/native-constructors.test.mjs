import assert from "node:assert/strict";
import test from "node:test";
import { problem, problemOf, typeOf, typed } from "./inputs.mts";
import { fitArguments, resolveValues, withDeclared } from "./native-values.mjs";

const arg = (value) => ({ value });
const dp = (value) => ({ value, unit: "dp" });
const call = (api, args) => ({ api, args });
const resolve = (value, environment) => resolveValues([{ platform: "iOS", value, environment }])[0].value;
const descriptor = (fields) => call("UIKit.UIFontDescriptor.init(fontAttributes:)", { fontAttributes: arg(fields) });

test("a zero descriptor size preserves its face and attributes are applied in SDK order", () => {
  const face = descriptor({ traits: arg({ weight: arg("bold") }), size: dp(15), family: arg("Serif") });
  const result = resolve(call("UIKit.UIFont.init(descriptor:size:)", { descriptor: arg(face), pointSize: dp(0) }));
  assert.equal(typeOf(result), "font");
  assert.deepEqual(result, { size: dp(15), familyName: arg("Serif"), weight: arg("bold") });
  assert.match(problemOf(resolve(descriptor({ unsupported: arg(1) }))), /attribute unsupported/);
});

test("missing runtime facts and missing OpenType settings keep separate reasons", () => {
  assert.match(problemOf(resolve(call("SwiftUICore.Font.body"))), /contentSize/);
  const settings = [{ type: arg(35), selector: arg(2) }, { type: arg(35), selector: arg(3) }];
  assert.deepEqual(resolve(descriptor({ featureSettings: arg(settings) })).features, arg({ ss01: 0 }));
  assert.match(problemOf(resolve(descriptor({ featureSettings: arg([...settings, null]) }))), /OpenType/);
});

test("overload selection retains the original member, diagnostic and source", () => {
  const from = { syntax: "inline" };
  const member = arg(() => "held");
  const value = { box: typed("box", { nested: member }), style: problem("unmeasured") };
  const fact = fitArguments({ from, value }, new Set(["box.nested", "style.color"]));
  assert.equal(fact.from, from);
  assert.equal(fact.value["box.nested"], member);
  assert.equal(fact.value.style, value.style);
  assert.equal(problemOf(fact.value.style.value), "unmeasured");
  assert.deepEqual(fitArguments({ path: "gap(_:)", ...dp(0) }, new Set(["length"])).value, { length: dp(0) });
});

test("a dotted argument suppresses just its own default and a zero remains explicit", () => {
  const declared = { fill: arg(2), count: arg(10), flag: arg(false) };
  const got = withDeclared({ value: { "fill.color": arg(null), count: arg(0) } }, declared);
  assert.deepEqual(got.value, { "fill.color": arg(null), count: arg(0), flag: arg(false) });
  assert.notEqual(got.value.flag, declared.flag);
});

test("a mesh requires every point and color, preserving explicit false and color tags", () => {
  const api = "SwiftUICore.MeshGradient.init(width:height:points:colors:background:smoothsColors:colorSpace:)";
  const args = { width: arg(2), height: arg(2), points: arg([[0, 0], [1, 0], [0, 1], [1, 1]]),
    colors: arg(Array.from({ length: 4 }, () => call("UIKit.UIColor.red"))), smoothsColors: arg(false) };
  const mesh = resolve(call(api, args));
  assert.equal(typeOf(mesh), "meshGradient");
  assert.equal(mesh.smoothsColors, false);
  assert.deepEqual(mesh.colors.map(typeOf), Array(4).fill("color"));
  for (const edit of [{ width: dp(2) }, { points: arg([]) }, { colors: arg([]) }, { colorSpace: arg("unknown") }]) {
    assert.match(problemOf(resolve(call(api, { ...args, ...edit }))), /Unresolved arguments/);
  }
});

test("a font modifier retains untouched members and selects the current call's objects", () => {
  for (let i = 0; i < 2; i += 1) {
    const width = arg(() => i);
    const self = typed("font", { size: dp(15), width, weight: arg("regular") });
    const changed = resolve(call("SwiftUICore.Font.italic()", { self }));
    assert.equal(changed.width, width);
    assert.equal(changed.size, self.value.size);
    const system = resolve(call("SwiftUICore.Font.system(size:weight:design:)", { size: dp(17), design: self }));
    assert.equal(system.design.value, self.value);
    const inactive = resolve(call("SwiftUICore.Font.bold(_:)", { self, isActive: arg(false) }));
    assert.equal(inactive, self.value);
  }
});

test("a missing trait is distinct from a measured zero and missing face names keep their reason", () => {
  const traits = (value) => descriptor({ traits: arg({ weight: arg(value) }) });
  for (const value of [0, null, false, []]) assert.deepEqual(resolve(traits(value)).weight, arg("regular"));
  assert.match(problemOf(resolve(traits(undefined))), /weight of the font has no name/);
  const missing = descriptor({ family: arg("Example"), face: arg(undefined) });
  assert.match(problemOf(resolve(missing)), /does not name Example undefined$/);
});

test("a malformed descriptor receiver keeps unknown attribute diagnostics before any updates", () => {
  for (const name of ["init(fontAttributes:)", "addingAttributes(_:)"]) {
    const make = (fields) => resolve(call("UIKit.UIFontDescriptor." + name, {
      self: arg(null), [name.startsWith("init") ? "fontAttributes" : "attributes"]: arg(fields),
    }));
    assert.equal(make({}), undefined);
    assert.equal(make({ size: dp(17) }), undefined);
    assert.match(problemOf(make({ unmeasured: arg(1) })), /attribute unmeasured/);
    assert.match(problemOf(make([])), /Unresolved arguments/);
  }
});

test("descriptor traits distinguish invalid numbers, arrays, explicit null and absent values", () => {
  for (const key of ["weight", "width"]) {
    const changed = (value) => resolve(descriptor({ textStyle: arg("body"), traits: arg({ [key]: arg(value) }) }), { contentSize: "large" });
    for (const value of [null, [" \ufeff0.00\ufeff"], ["0b0"], [["0o0"]], ["0x0"]]) {
      assert.equal(typeOf(changed(value)), "font");
      assert.deepEqual(changed(value), changed(0));
    }
    for (const value of [undefined, NaN, Infinity, -Infinity, ["\u00850\u0085"], [["\u0085"]]]) {
      assert.ok(problemOf(changed(value))?.includes(key + " of the font has no name"));
    }
  }
});
