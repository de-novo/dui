import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import { calendarFacts, dateOf } from "../../adapters/native-map/calendar-values.mts";
import { acceleratorKeys } from "../../adapters/native-map/shortcut-host.mts";
import { controlTree } from "../../adapters/native-map/controls.mjs";
import { placesOfItems } from "./look-places.mjs";
import { convertWidget, proofFiles, proofOf, provenInputs, readCases } from "./input-proofs.mjs";

for (const name of proofFiles())
  test(`the widgets of ${name} give the recorded content`, () => {
    for (const { platform, widget, gives } of readCases(name).cases)
      assert.deepEqual(convertWidget(platform, widget), gives, `${platform} ${JSON.stringify(widget)}`);
  });

test("every recorded widget converts to a node of the model", () => {
  const schema = JSON.parse(readFileSync(new URL("../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"));
  const ajv = new Ajv2020({ strict: false }).addSchema(schema);
  const isNode = ajv.getSchema(schema.$id + "#/$defs/node");
  const location = { file: "app", line: 1, column: 1, start: 0, end: 1 };
  for (const { platform, widget } of proofFiles().flatMap((name) => readCases(name).cases)) {
    const node = controlTree({ platform, ...widget, location }, () => ({ style: [], unresolvedStyle: [] }));
    assert.ok(isNode(node), `${platform} ${widget.type}: ${ajv.errorsText(isNode.errors)}`);
  }
});

test("a length of a recorded widget has its unit", () => {
  // The schema has one form for the values of all properties; the core refuses a plain number here.
  const isLength = (property) => /^(top|right|bottom|left|gap|flexBasis|fontSize)$|^(margin|padding)|radius$|width$|(?<!line)height$/i.test(property);
  const location = { file: "app", line: 1, column: 1, start: 0, end: 1 };
  const bare = (node) => [...(node.style ?? []).filter(({ property, value }) => isLength(property) && value.kind === "number").map(({ property }) => property), ...(node.children ?? []).flatMap(bare)];
  for (const { platform, widget } of proofFiles().flatMap((name) => readCases(name).cases))
    assert.deepEqual(bare(controlTree({ platform, ...widget, location }, () => ({ style: [], unresolvedStyle: [] }))), [], `${platform} ${widget.type}`);
});

test("a case names the input it stands for, and the place it stands for is in the widget", () => {
  const lastName = (input) => input.replace(/-[\w-]{7}$/, "").replace(/\(.*$/, "").split(/[.:]/).at(-1);
  for (const file of proofFiles())
    for (const entry of readCases(file).cases)
      for (const [path, inputs] of Object.entries(entry.proves)) {
        const place = path.split("/").reduce((inner, key) => (key ? inner?.[key] : inner), entry.widget);
        assert.notEqual(place, undefined, `${file} ${path} of ${entry.widget.type}`);
        for (const input of inputs) assert.ok(lastName(input), `${file} ${input}`);
      }
});

test("an input counts only when the look of the control draws what it changes", () => {
  const slider = (more) => ({ platform: "flutter", widget: { type: "material.Slider", arguments: { value: 0.4, ...more } } });
  const proof = (entry, path) => proofOf({ ...entry, gives: convertWidget(entry.platform, entry.widget) }, path);
  assert.equal(proof(slider({}), "arguments/value").where, "control slider: number value");
  assert.equal(proof(slider({ secondaryTrackValue: 0.7 }), "arguments/secondaryTrackValue").where, "control slider: number secondary");
  // The same number reaches the model from a slider of iOS, whose look has no second track.
  const cupertino = slider({ secondaryTrackValue: 0.7 });
  cupertino.widget.type = "cupertino.CupertinoSlider";
  assert.match(proof(cupertino, "arguments/secondaryTrackValue").reason, /number secondary/);
  assert.match(proof(slider({ made: "up" }), "arguments/value").reason, /made/);
  assert.equal(proof(slider({}), "arguments/other").reason, "the widget has no arguments/other");
  assert.ok(provenInputs().get("Flutter\tmaterial.DatePickerDialog.initialDate").where);
});

test("a date is written as its platform writes it", () => {
  const picker = { platform: "compose", look: "compose", kind: "date-picker" };
  // 17 August 2023 was a Thursday, and that August began on a Tuesday.
  const shown = calendarFacts(picker, { selected: dateOf(1692230400000) });
  assert.deepEqual(shown.slots, { headline: ["Aug 17, 2023"], month: ["August 2023"] });
  assert.deepEqual(shown.numbers, { days: 31, firstWeekday: 2, index: 16 });
  // Another month on show than that of the chosen day.
  const turned = calendarFacts(picker, { selected: dateOf("2023-08-17"), shown: dateOf("2024-02-01") });
  assert.deepEqual(turned.numbers, { days: 29, firstWeekday: 4 });
  // An instant takes the zone of the control, a date without a zone is what it says.
  assert.equal(dateOf("2023-08-17T19:05:00Z", "Asia/Seoul").toISOString(), "2023-08-18T04:05:00.000Z");
  assert.equal(dateOf("2023-08-17T19:05:00", "Asia/Seoul").toISOString(), "2023-08-17T19:05:00.000Z");
  assert.equal(dateOf("soon"), undefined);
});

test("a clock writes noon and midnight as twelve", () => {
  const clock = (hour, is24Hour) => calendarFacts({ platform: "flutter", look: "flutter", kind: "time-picker" }, { hour, minute: 5, is24Hour });
  assert.deepEqual([0, 12, 19].map((hour) => clock(hour).slots.hour[0]), ["12", "12", "7"]);
  assert.deepEqual([0, 12].map((hour) => clock(hour).variant), [undefined, "pm"]);
  assert.deepEqual(clock(0, true), { slots: { hour: ["00"], minute: ["05"] }, numbers: { hour: 0 }, variant: "twenty-four" });
});

test("a headline joins the ends of a range and leaves out a year they share", () => {
  const headline = (mode, values) => calendarFacts({ platform: "flutter", look: "flutter", kind: "date-picker", variant: "range" }, { mode, ...values }).slots.headline?.[0];
  const [selected, end, later] = ["2025-01-10", "2025-01-16", "2026-02-01"].map((date) => dateOf(date));
  assert.equal(headline("calendar", { selected, end, today: end }), "Jan 10 – Jan 16, 2025");
  assert.equal(headline("input", { selected, end, today: end }), "Jan 10 – Jan 16");
  assert.equal(headline("input", { selected, end: later, today: later }), "Jan 10, 2025 – Feb 1, 2026");
  assert.equal(headline("input", { selected }), undefined);
});

test("a list of years fills up a short range and opens a long one at the chosen year", () => {
  const years = (first, last, chosen) =>
    calendarFacts({ platform: "flutter", look: "flutter", kind: "calendar", variant: "years" }, { first: dateOf({ year: first }), last: dateOf({ year: last }), selected: dateOf({ year: chosen }) });
  const short = years(2020, 2034, 2025);
  assert.deepEqual([short.slots.years.length, short.slots.years[0], short.slots.years.at(-1)], [18, "2019", "2036"]);
  assert.deepEqual(short.numbers, { index: 6, "first-enabled": 1, "last-enabled": 15 });
  const long = years(1990, 2060, 2025);
  assert.deepEqual([long.slots.years[0], long.slots.years.at(-1), long.numbers], ["2017", "2060", { index: 8 }]);
  assert.equal(years(1990, 2060, 1991).slots.years[0], "1990");
});

test("an entry mode is another control, and its icon shows only in the mode it leads out of", () => {
  const dialog = (mode) => convertWidget("flutter", { type: "material.TimePickerDialog", arguments: {
    initialTime: { type: "TimeOfDay", arguments: { hour: 7, minute: 5 } }, initialEntryMode: `TimePickerEntryMode.${mode}`, switchToInputEntryModeIcon: "K" } });
  assert.deepEqual(["dial", "input"].map((mode) => dialog(mode).control.kind), ["time-picker", "time-input"]);
  assert.deepEqual(["dial", "input"].map((mode) => dialog(mode).slots["mode-icon"]), [["K"], undefined]);
  assert.equal(dialog("dialOnly").control.numbers["mode-toggle"], 0);
});

test("a week that starts on Monday moves the days and the letters above them together", () => {
  const { slots, numbers } = calendarFacts({ platform: "android", look: "android-views", kind: "calendar" }, { selected: dateOf("2023-08-17"), weekStart: 1 });
  assert.deepEqual(slots.weekdays, ["M", "T", "W", "T", "F", "S", "S"]);
  assert.equal(numbers.firstWeekday, 1);
});

test("a shortcut is its keys, and one with an unknown part stays open", () => {
  assert.deepEqual(acceleratorKeys("<Control><Shift>a"), ["Ctrl", "Shift", "A"]);
  assert.deepEqual(acceleratorKeys("F5"), ["F5"]);
  for (const text of ["<Fn>a", "<Control>", "", null]) assert.equal(acceleratorKeys(text), undefined);
});

test("content over the screen or beside its widget is placed there", () => {
  const convert = () => ({ style: [], unresolvedStyle: [] });
  const location = { file: "a", line: 1, column: 1 };
  const args = { content: "Inbox", drawerContent: "Mail", drawerState: { type: "DrawerState", arguments: { currentValue: "Open" } } };
  const drawer = controlTree({ platform: "compose", type: "ModalNavigationDrawer", arguments: args, location }, convert);
  const [, box] = drawer.children;
  const styles = Object.fromEntries(box.style.map(({ property, value }) => [property, value.value]));
  assert.deepEqual([styles.position, styles.top, styles.right, styles.bottom, styles.left], ["fixed", 0, 0, 0, 0]);
  args.drawerState.arguments.currentValue = "Closed";
  assert.equal(controlTree({ platform: "compose", type: "ModalNavigationDrawer", arguments: args, location }, convert).children.length, 1);
});

test("a fact of a row counts when the list around it draws it", () => {
  const list = { root: { repeat: "slot:content", when: [{ if: ["item:has:line-start", "!next:has:hidden"], style: {} }, { if: ["item:selected", "has:own"], style: {} }] } };
  assert.deepEqual([...placesOfItems(list)], ["number line-start", "number hidden", "state selected"]);
});

test("a compact input chip keeps selection and density under a visible tooltip", () => {
  // Flutter 3.50.4 InputChip.build gates RawChip.isEnabled on all three actions.
  const chip = (args) => {
    const target = convertWidget("flutter", {
      type: "material.InputChip",
      arguments: { label: "One", tooltip: "Add a row", isTooltipVisible: true, visualDensity: "VisualDensity.compact", selected: true, ...args },
    });
    assert.equal(target.tag, "tooltip target");
    const { control } = target.content[0];
    assert.equal(control.numbers["density-horizontal"], -2);
    assert.equal(control.numbers["density-vertical"], -2);
    assert.ok(control.state.includes("selected"));
    return control;
  };
  const passive = chip({ isEnabled: true });
  assert.ok(passive.state.includes("disabled"));
  assert.equal(passive.numbers["no-action"], 1);
  for (const action of ["onPressed", "onSelected", "onDeleted"]) {
    const enabled = chip({ [action]: true });
    assert.ok(!enabled.state.includes("disabled"));
    assert.equal(enabled.numbers["no-action"], undefined);
    assert.ok(chip({ isEnabled: false, [action]: true }).state.includes("disabled"));
  }
});
