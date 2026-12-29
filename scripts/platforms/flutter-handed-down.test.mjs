// What a widget of Flutter hands down to those in it, the page of the tab on show, the counter of
// a field, and what the app's own code returns for a state.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertWidget } from "../../adapters/native-map/proof-host.mts";
import { convertCase } from "../../adapters/native-map/context-proof.mts";

const converted = (type, args) => convertWidget("flutter", { type, arguments: args });
const text = (data) => ({ type: "widgets.Text", arguments: { data } });
const tabs = ["One", "Two"].map((name) => ({ type: "material.Tab", arguments: { text: name } }));
const all = (node) => [node, ...(node.content ?? []).filter((one) => typeof one === "object").flatMap(all), ...Object.values(node.slots ?? {}).flat().filter((one) => typeof one === "object").flatMap(all)];
const chosen = (node, tag) => all(node).filter((one) => one.tag === tag).map(({ control }) => control.state?.includes("selected") ?? false);

test("the clock setting of the device decides over the language, and off leaves it to the language", () => {
  const picker = { type: "material.TimePickerDialog", arguments: { initialTime: { type: "TimeOfDay", arguments: { hour: 15, minute: 30 } } } };
  const clock = (locale, given) => {
    const inside = given === undefined ? picker : { type: "widgets.MediaQuery", arguments: { data: { type: "widgets.MediaQueryData", arguments: { alwaysUse24HourFormat: given } }, child: picker } };
    const node = convertWidget("flutter", { type: "widgets.Localizations", arguments: { locale: { type: "Locale", arguments: { languageCode: locale } }, child: inside } });
    assert.ok(!all(node).some(({ open }) => open), JSON.stringify(node));
    return all(node).find(({ control }) => control?.kind === "time-picker").control.variant;
  };
  assert.deepEqual([undefined, false, true].map((given) => clock("en", given)), ["pm", "pm", "twenty-four"]);
  assert.deepEqual([undefined, false, true].map((given) => clock("de", given)), Array(3).fill("twenty-four"));
});

test("tabs without a controller take the one above them, and the page of the tab shows", () => {
  const bar = (controller) => ({ type: "material.TabBar", arguments: { tabs, ...(controller && { controller: { type: "material.TabController", arguments: controller } }) } });
  const view = { type: "material.TabBarView", arguments: { children: [text("a"), text("b")] } };
  const under = (args, children) => converted("material.DefaultTabController", { length: 2, ...args, child: { type: "widgets.Column", arguments: { children } } });
  const second = under({ initialIndex: 1 }, [bar(), view]);
  assert.deepEqual(chosen(second, "material.Tab"), [false, true]);
  assert.deepEqual(chosen(second, "tab"), [], "a tab stands in no other tab");
  assert.deepEqual(all(second).find(({ tag }) => tag === "material.TabBarView").content.map(({ content }) => content[0]), ["b"]);
  assert.deepEqual(chosen(under({ initialIndex: 1 }, [bar({ index: 0 })]), "material.Tab"), [true, false]);
  assert.deepEqual(all(under({}, [view])).find(({ tag }) => tag === "material.TabBarView").content.map(({ content }) => content[0]), ["a"]);
});

test("a page with a tab bar follows its controller, or where the bar starts", () => {
  const page = (controller, currentIndex) => {
    const items = ["One", "Two"].map((label) => ({ type: "widgets.BottomNavigationBarItem", arguments: { label } }));
    const node = converted("cupertino.CupertinoTabScaffold", {
      ...(controller && { controller }),
      tabBar: { type: "cupertino.CupertinoTabBar", arguments: { items, ...(currentIndex && { currentIndex }) } },
      tabBuilder: { result: [text("a"), text("b")] },
    });
    return { marked: chosen(node, "widgets.BottomNavigationBarItem"), shown: node.content.map(({ content }) => content[0]), open: node.open };
  };
  const controller = (args) => ({ type: "cupertino.CupertinoTabController", arguments: args });
  const second = { marked: [false, true], shown: ["b"], open: undefined };
  assert.deepEqual(page(controller({ initialIndex: 1 })), second);
  assert.deepEqual(page(controller({ index: undefined, initialIndex: 1 })), second);
  assert.deepEqual(page(controller({ index: null, initialIndex: 0 }), 1), second);
  assert.deepEqual(page(controller({ initialIndex: 0, index: 1 })), second);
  assert.deepEqual(page(undefined, 1), second);
  assert.deepEqual(page().shown, ["a"]);
  assert.match(page("tabs").open[0], /controller/);
});

test("a field with a greatest length counts, and the app can write the counter itself", () => {
  const field = (args) => converted("material.TextField", { controller: { type: "widgets.TextEditingController", arguments: { text: "Te\u{1F469}\u200D\u{1F373}" } }, ...args });
  const counter = (args) => field(args).slots.counter;
  assert.deepEqual(counter({ maxLength: 10 }), ["3/10"]);
  assert.deepEqual([-1, "TextField.noMaxLength"].map((maxLength) => counter({ maxLength })[0]), ["3", "3"]);
  assert.equal(counter({}), undefined);
  assert.deepEqual(field({ maxLength: 2 }).control.state, ["error"]);
  assert.equal(counter({ maxLength: 10, buildCounter: { result: text("3 of 10") } })[0].content[0], "3 of 10");
  assert.equal(counter({ maxLength: 10, buildCounter: { result: null } }), undefined);
  assert.match(field({ maxLength: 10, buildCounter: "count" }).open[0], /buildCounter/);
  assert.deepEqual(counter({ maxLength: 10, decoration: { type: "material.InputDecoration", arguments: { counterText: "own" } } }), ["own"]);
  assert.deepEqual(converted("material.TextFormField", { initialValue: "Tea", maxLength: 5 }).slots.counter, ["3/5"]);
});

test("what the app's own code made for a state stands in the place of its widget", () => {
  // `MaterialStateMixin` gives the state to the app's own `build`, and `ControlsDetails` the step
  // to a builder: only the result of that code shows.
  const chip = (state) => convertWidget("flutter", { type: "Chip", result: { type: "widgets.Text", arguments: { data: state } } });
  assert.deepEqual(["isPressed", "isSelected"].map((state) => chip(state).content[0]), ["isPressed", "isSelected"]);
  assert.deepEqual(convertWidget("flutter", { type: "StateChip" }).open, ["What StateChip of the app builds is not known"]);
  const stepper = (controlsBuilder) => converted("material.Stepper", { currentStep: 1, controlsBuilder, steps: ["One", "Two"].map((title) => ({ type: "material.Step", arguments: { title, content: title, isActive: true } })) });
  const controls = (node) => node.content.map(({ slots }) => slots.controls?.[0].content[0]);
  assert.deepEqual(controls(stepper({ result: text("Step 2 of 2") })), [undefined, "Step 2 of 2"]);
  assert.match(all(stepper("controls")).flatMap(({ open = [] }) => open)[0] ?? "", /controlsBuilder/);
});

test("a value for every state is the value", () => {
  const button = (value) => convertCase({ platform: "Flutter", facts: [["material.ButtonStyle.backgroundColor", value]], around: [] })[0].style;
  assert.deepEqual(button({ type: "widgets.WidgetStatePropertyAll", arguments: { value: "#336699" } }), button("#336699"));
});
