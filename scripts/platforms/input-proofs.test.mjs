import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import { calendarFacts, dateOf } from "../../adapters/native-map/calendar-values.mjs";
import { acceleratorKeys } from "../../adapters/native-map/accelerators.mjs";
import { controlTree } from "../../adapters/native-map/controls.mjs";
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
  // The buffered part reaches the model, but Material's slider table does not draw it.
  assert.match(proof(slider({ secondaryTrackValue: 0.7 }), "arguments/secondaryTrackValue").reason, /number secondary/);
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
