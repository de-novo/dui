import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "main.dart", line: 1, column: 1 };
const widget = (type, args = {}) => ({ type, arguments: args });
const button = widget("material.FilledButton", { child: "Save" });
const all = (one) => [one, ...(one.children ?? []).flatMap(all)];

/** The kinds of the controls that a widget draws, what it leaves open and where a tooltip stands. */
function drawn(root) {
  const nodes = all(controlTree({ platform: "flutter", location, ...root }, () => ({ style: [], unresolvedStyle: [] })));
  const valueOf = (node, name) => node.style?.find(({ property }) => property === name)?.value;
  const place = nodes.find((node) => valueOf(node, "position")?.value === "absolute");
  return {
    kinds: nodes.filter((node) => node.control).map((node) => node.control.kind),
    numbers: nodes.find((node) => node.control?.kind === "tooltip")?.control.numbers,
    open: nodes.flatMap((node) => node.unresolvedStyle ?? []).map(({ reason }) => reason),
    gaps: place && ["marginTop", "marginBottom"].map((name) => valueOf(place, name)?.value),
  };
}

test("a tooltip that does not show leaves the widget alone", () => {
  assert.deepEqual(drawn(widget("material.Tooltip", { message: "Save the page", child: button })), drawn(button));
  assert.deepEqual(drawn(widget("material.IconButton", { icon: "+", tooltip: "Add" })).kinds, ["icon-button"]);
  assert.deepEqual(drawn(widget("material.IconButton", { icon: "+", tooltip: "Add", isTooltipVisible: false })), drawn(widget("material.IconButton", { icon: "+" })));
});

test("a tooltip that shows stands 24 below the middle of its widget, or where the application says", () => {
  const shown = (more) => drawn(widget("material.Tooltip", { message: "Save the page", child: button, isTooltipVisible: true, ...more }));
  assert.deepEqual([shown().kinds, shown().gaps, shown().open], [["button", "tooltip"], [24, undefined], []]);
  assert.deepEqual(shown({ verticalOffset: 30, preferBelow: false }).gaps, [undefined, 30]);
});

test("a tooltip follows the themes around it, and the platform that the theme names", () => {
  const themes = { platform: "TargetPlatform.windows", tooltipTheme: widget("material.TooltipThemeData", { verticalOffset: 12 }) };
  const { gaps, numbers, open } = drawn(widget("material.MaterialApp", { theme: widget("material.ThemeData", themes), home: widget("material.IconButton", { icon: "+", tooltip: "Add", isTooltipVisible: true }) }));
  assert.deepEqual([gaps, numbers, open], [[12, undefined], { small: 1 }, []]);
});

test("no tooltip shows where the application switches them off", () => {
  const off = widget("material.TooltipVisibility", { visible: false, child: widget("material.Tooltip", { message: "Save", child: button, isTooltipVisible: true }) });
  assert.deepEqual(drawn(off).kinds, ["button"]);
});

test("the tooltip of an entry stands in the place that its look has for it", () => {
  const segment = (more) => drawn(widget("material.SegmentedButton", { segments: [widget("material.ButtonSegment", { value: 1, label: "One", ...more })], selected: [1] }));
  assert.deepEqual([segment({ tooltip: "First", isTooltipVisible: true }).kinds.at(-1), segment({ tooltip: "First", isTooltipVisible: true }).open], ["tooltip", []]);
  assert.ok(!segment({ tooltip: "First" }).kinds.includes("tooltip"));
  // A destination says its label when it has no other words, and nothing with empty ones.
  const bar = (more) => drawn(widget("material.NavigationBar", { selectedIndex: 0, destinations: [widget("material.NavigationDestination", { icon: "+", label: "Home", isTooltipVisible: true, ...more })] }));
  assert.deepEqual(bar().gaps, [undefined, 42]);
  assert.ok(!bar({ tooltip: "" }).kinds.includes("tooltip"));
});

test("a control shows the tooltip of the button that the application names", () => {
  const chip = (more) => drawn(widget("material.InputChip", { label: "Tag", onDeleted: true, ...more }));
  assert.deepEqual([chip({ visibleTooltip: "deleteButton" }).gaps, chip({ visibleTooltip: "deleteButton" }).open], [[24, undefined], []]);
  assert.ok(!chip({ visibleTooltip: "deleteButton", deleteButtonTooltipMessage: "" }).kinds.includes("tooltip"));
  assert.ok(!chip({ deleteButtonTooltipMessage: "Remove" }).kinds.includes("tooltip"));
  // A chip has no button for the next month.
  assert.equal(chip({ visibleTooltip: "nextMonth" }).open.length, 1);
});
