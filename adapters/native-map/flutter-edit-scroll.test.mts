// Flutter 3.50.4. Verify the complete conversion, including parts and no-op inputs.
import assert from "node:assert/strict";
import test from "node:test";
import { convertCase } from "../../scripts/platforms/surroundings-proofs.mjs";
import { controlScreen } from "./controls.mjs";

const location = { file: "app.dart", line: 1, column: 1 };
const widget = (type: string, args = {}) => ({ type, arguments: args });
const field = (type: string, selection: unknown, given = {}) =>
  controlScreen(
    {
      platform: "flutter",
      location,
      ...widget(type, {
        hasFocus: true,
        controller: widget("widgets.TextEditingController.fromValue", {
          value: widget("services.TextEditingValue", { text: "A😀B", selection }),
        }),
        ...given,
      }),
    },
    () => ({ style: [], unresolvedStyle: [] }),
  );
const fields = [
  "material.TextField",
  "material.TextFormField",
  "cupertino.CupertinoTextField",
  "cupertino.CupertinoTextField.borderless",
];
const position = (offset: number) =>
  widget("services.TextSelection.fromPosition", {
    position: widget("dart:ui.TextPosition", { offset }),
  });

test("Flutter controller selections count UTF-16 offsets and follow focus", () => {
  const selection = widget("services.TextSelection", { baseOffset: 3, extentOffset: 1 });
  for (const type of [...fields, "cupertino.CupertinoSearchTextField"]) {
    const { node, textSelection } = field(type, selection);
    assert.ok(node.control?.slots?.text);
    const [id] = node.control.slots.text;
    assert.deepEqual(
      textSelection,
      { start: { node: id, offset: 1 }, end: { node: id, offset: 5 } },
      type,
    );
    assert.equal(field(type, selection, { hasFocus: false }).textSelection, undefined);
    const half = widget("services.TextSelection", { baseOffset: 2, extentOffset: 3 });
    assert.match(field(type, half).node.unresolvedStyle?.[0]?.reason ?? "", /not one of the text/);
    for (const at of [-1, 4])
      assert.equal(field(type, position(at)).node.unresolvedStyle, undefined);
    assert.match(field(type, position(1)).node.unresolvedStyle?.[0]?.reason ?? "", /cursor/);
    assert.equal(field(type, position(1), { hasFocus: false }).node.unresolvedStyle, undefined);
    const other = widget("services.TextSelection.fromPosition", {
      position: widget("app.TextPosition", { offset: 4 }),
    });
    assert.ok(field(type, other).node.unresolvedStyle?.length);
  }
});

test("a hidden cursor overrides its color but does not hide the selection", () => {
  for (const type of fields) {
    const caret = (more: object) => {
      const { node } = field(type, widget("services.TextSelection.collapsed", { offset: 4 }), more);
      assert.equal(node.unresolvedStyle, undefined, type);
      return (
        node.style
          ?.filter((item) => item.property === "caretColor")
          .map((item) => item.value.value) ?? []
      );
    };
    const cursorColor = "#336699";
    assert.deepEqual(caret({}), []);
    assert.deepEqual(caret({ cursorColor }), [cursorColor]);
    assert.deepEqual(caret({ readOnly: true, cursorColor }), ["#00000000"]);
    assert.deepEqual(caret({ showCursor: false, cursorColor }), ["#00000000"]);
    assert.deepEqual(caret({ readOnly: true, showCursor: true, cursorColor }), [cursorColor]);
    const range = widget("services.TextSelection", { baseOffset: 0, extentOffset: 1 });
    assert.equal(field(type, range, { showCursor: false }).textSelection?.end.offset, 1);
  }
});

type Fact = [string, unknown, { unit: string }?];
type Part = ReturnType<typeof convertCase>[number];
const convert = (...facts: Fact[]): Part[] => convertCase({ platform: "Flutter", facts });
const value = (parts: Part[], key: string, on?: string) =>
  parts.find((part) => part.on === on)?.style.find(([name]) => name === key)?.[1].value;
const unresolved = (parts: Part[]) => parts.some((part) => part.open?.length);

test("only standard controls on a visible handle supply its shape", () => {
  const show: Fact = ["widgets.EditableText.showSelectionHandles", true];
  const controls = (v: unknown): Fact => ["widgets.EditableText.selectionControls", v];
  for (const [library, name, expected] of [
    ["material", "Material", "drops"],
    ["cupertino", "Cupertino", "pins"],
  ]) {
    for (const variant of ["TextSelectionControls", "TextSelectionHandleControls"]) {
      for (const v of [widget(library + "." + name + variant), library + "." + library + variant]) {
        assert.equal(value(convert(show, controls(v)), "selectionHandles"), expected);
        assert.deepEqual(convert(controls(v), [show[0], false]), []);
        assert.deepEqual(convert(controls(v)), []);
      }
    }
  }
  assert.deepEqual(convert(show), []);
  for (const name of [
    "material.DesktopTextSelectionControls",
    "cupertino.CupertinoDesktopTextSelectionControls",
  ])
    assert.deepEqual(convert(show, controls(widget(name))), []);
  assert.ok(unresolved(convert(show, controls(widget("app.MaterialTextSelectionControls")))));
  const cursor = (v: unknown) =>
    convert(["rendering.RenderEditable.showCursor", widget("foundation.ValueNotifier", { _: v })]);
  assert.equal(value(cursor(false), "caretColor"), "#00000000");
  assert.deepEqual(cursor(true), []);
  assert.ok(unresolved(cursor("false")));
});

const wheels = [
  "widgets.ListWheelScrollView",
  "widgets.ListWheelViewport",
  "rendering.RenderListWheelViewport",
];
test("dimming paints the wheel center through the magnifier even with the switch off", () => {
  for (const type of wheels) {
    const magnification: Fact = [type + ".magnification", 1.6];
    const off: Fact = [type + ".useMagnifier", false];
    const dim = (opacity: unknown): Fact => [type + ".overAndUnderCenterOpacity", opacity];
    for (const alpha of [0, 0.5, 0.999]) {
      for (const facts of [
        [off, dim(alpha), magnification],
        [magnification, dim(alpha), off],
        [dim(alpha), magnification],
      ]) {
        const parts = convert(...facts);
        assert.equal(unresolved(parts), false);
        assert.equal(value(parts, "opacity", "offCenterItem"), alpha);
        assert.deepEqual(parts[0].style, [["lensMagnification", { kind: "number", value: 1.6 }]]);
      }
    }
    assert.equal(value(convert(off, dim(1)), "lensMagnification"), 1);
    assert.ok(unresolved(convert(off, dim(1), magnification)));
    assert.ok(unresolved(convert(magnification)));
    assert.equal(value(convert(dim(0.5)), "lensMagnification"), undefined);
    assert.equal(value(convert([off[0], true], dim(1), magnification), "lensMagnification"), 1.6);
    for (const bad of [-0.1, 1.01, null, "0.5"]) {
      const parts = convert(magnification, dim(bad));
      assert.ok(unresolved(parts));
      assert.notEqual(value(parts, "lensMagnification"), 1.6);
    }
    assert.ok(unresolved(convert(dim(0.5), [magnification[0], 0])));
  }
  const scale: Fact = ["cupertino.CupertinoPicker.magnification", 1.2];
  for (const args of [[], [["cupertino.CupertinoPicker.useMagnifier", false] as Fact]])
    assert.deepEqual(convert(scale, ...args), [
      { style: [["lensMagnification", { kind: "number", value: 1.2 }]] },
    ]);
});

test("wheel bounds reject impossible geometry without discarding signed offsets", () => {
  for (const type of wheels) {
    const view = (x: number) => convert([type + ".perspective", x]);
    for (const n of [0.000001, 0.003, 0.01])
      assert.deepEqual(view(n), [{ style: [["wheelPerspective", { kind: "number", value: n }]] }]);
    for (const bad of [0, -1, 0.010001, 1.5]) {
      const parts = view(bad);
      assert.ok(unresolved(parts));
      assert.equal(value(parts, "wheelPerspective"), undefined);
    }
  }
  for (const type of [...wheels, "cupertino.CupertinoPicker"]) {
    const extent = (v: number) =>
      convert([type + ".itemExtent", v, { unit: "dp" }], [type + ".offAxisFraction", -0.3]);
    assert.equal(value(extent(32), "height", "item"), 32);
    for (const n of [0, -1]) {
      assert.ok(unresolved(extent(n)));
      assert.equal(value(extent(n), "wheelOffAxis"), -0.3);
    }
  }
});

test("the orientation of the actual scrollbar selects both thumb axes", () => {
  for (const owner of ["widgets.RawScrollbar", "material.Scrollbar", "widgets.ScrollbarPainter"]) {
    const thickness: Fact = [owner + ".thickness", 8, { unit: "dp" }];
    assert.ok(unresolved(convert(thickness)));
    for (const edge of ["left", "right", "top", "bottom"]) {
      const vertical = edge === "left" || edge === "right";
      const parts = convert(
        thickness,
        [owner + ".scrollbarOrientation", edge],
        ["widgets.RawScrollbar.minThumbLength", 22, { unit: "dp" }],
      );
      assert.equal(value(parts, "scrollbarPlacement"), edge);
      assert.equal(value(parts, vertical ? "width" : "height", "thumb"), 8);
      assert.equal(value(parts, vertical ? "minHeight" : "minWidth", "thumb"), 22);
      assert.equal(unresolved(parts), false);
    }
  }
});

test("scrollbar aliases keep their thumb, state and axis when the painter supplies the side", () => {
  for (const [name, property, state] of [
    ["widgets.ScrollbarPainter.minLength", "minWidth"],
    ["material.ScrollbarThemeData.minThumbLength", "minWidth"],
    ["material.ScrollbarThemeData.thickness", "height"],
    ["widgets.ScrollbarPainter.minOverscrollLength", "minWidth", "overscrolled"],
    ["widgets.RawScrollbar.minOverscrollLength", "minWidth", "overscrolled"],
    ["cupertino.CupertinoScrollbar.thicknessWhileDragging", "height", "dragged"],
  ]) {
    const size: Fact = [name, 8, { unit: "dp" }];
    const side: Fact = ["widgets.ScrollbarPainter.scrollbarOrientation", "top"];
    const expected = [
      { style: [["scrollbarPlacement", { kind: "keyword", value: "top" }]] },
      {
        on: "thumb",
        ...(state ? { state } : {}),
        style: [[property, { kind: "length", value: 8, unit: "dp" }]],
      },
    ];
    assert.deepEqual(convert(side, size), expected, name);
    assert.deepEqual(convert(size, side), expected, name);
    assert.ok(unresolved(convert(size)), name);
  }
});
