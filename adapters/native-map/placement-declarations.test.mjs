import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { gtkSizeRules } from "./gtk-context.mts";
import { place } from "./observations.mts";
import { siblingConstraint } from "./relative-layout.mjs";

const from = { syntax: "inline", text: "placement", location: { file: "card", line: 3, column: 2, start: 5, end: 14 } };
const margins = { top: 2, bottom: 7, left: 11, right: 13, start: 5, end: 9 };
const sibling = (rule, id, direction = "ltr") =>
  ({ platform: "Android", path: "R.attr.layout_" + rule, value: { id, margins }, from, direction });

test("every sibling rule writes its own edge, orientation and margin", () => {
  const expected = {
    above: "bottom = #heading.top - 2, left = parent.left",
    below: "top = #heading.bottom + 7, left = parent.left",
    alignBaseline: "left = parent.left, baseline = #heading.baseline",
    alignTop: "top = #heading.top, left = parent.left",
    alignBottom: "bottom = #heading.bottom, left = parent.left",
    alignLeft: "left = #heading.left, top = parent.top",
    alignRight: "right = #heading.right, top = parent.top",
    alignStart: "left = #heading.left, top = parent.top",
    alignEnd: "right = #heading.right, top = parent.top",
    toLeftOf: "right = #heading.left - 11, top = parent.top",
    toRightOf: "left = #heading.right + 13, top = parent.top",
    toStartOf: "right = #heading.left - 5, top = parent.top",
    toEndOf: "left = #heading.right + 9, top = parent.top",
  };
  for (const [name, line] of Object.entries(expected)) {
    for (const id of ["heading", "subtitle"]) {
      const text = line.replace("heading", id);
      const output = convertElement([sibling(name, id)]);
      assert.deepEqual(output.unresolvedStyle, []);
      assert.deepEqual(output.style, [{ property: "edgeConstraint", value: { kind: "keyword", value: JSON.stringify(text) }, from }]);
      const rules = [{ name: "layout_" + name, id, margins }];
      assert.equal(siblingConstraint(rules, () => undefined, "ltr"), text);
      assert.deepEqual(place("siblingEdges", { direction: "ltr", rules, facts: {} }), [
        { property: "edgeConstraint", value: { kind: "keyword", value: JSON.stringify(text) } },
      ]);
    }
  }
});

test("a missing sibling stays unresolved and relative sides follow direction", () => {
  const bad = sibling("alignLeft", "missing");
  delete bad.value.margins;
  const result = convertElement([bad]);
  assert.deepEqual(result.style, []);
  assert.match(result.unresolvedStyle[0].reason, /other child/);
  const rtl = convertElement([sibling("toEndOf", "label", "rtl")]);
  assert.equal(rtl.style[0].value.value, '"right = #label.left - 9, top = parent.top"');
});

function ratio(own, obey, size, calls) {
  return gtkSizeRules.childRatio({
    rule: { child: "measure" },
    near: () => own,
    take: (key) => calls.push(key),
    given: () => obey,
    around: (key) => { calls.push(key); return size; },
    like: (path, value, options) => ({ path, value, ...options }),
  });
}

test("an AspectFrame consumes the assigned ratio before reading an overriding child", () => {
  const calls = [];
  assert.deepEqual(ratio(undefined, false, undefined, calls), {});
  for (const [obey, expected] of [[false, 1.234568], [true, 2.333333]]) {
    const result = ratio(1.2345678, obey, { width: 7, height: 3 }, calls);
    const input = obey ? { width: 7, height: 3 } : { own: 1.2345678 };
    assert.deepEqual(place({ gtk: "childRatio" }, input), result.gives[0].model);
    assert.deepEqual(result.gives, [{
      path: "model", value: undefined, on: "child",
      model: { property: "aspectRatio", value: { kind: "number", value: expected } },
    }]);
  }
  assert.deepEqual(calls, ["ratio", "ratio", "measure"]);
  assert.throws(() => ratio(2, true, { width: 3 }, []), /height is not one number/);
  assert.equal(ratio(2, true, { width: 3, height: 0 }, []).gives[0].model.value.value, Infinity);
  assert.ok(Number.isNaN(ratio(2, true, { width: 0, height: 0 }, []).gives[0].model.value.value));
});
