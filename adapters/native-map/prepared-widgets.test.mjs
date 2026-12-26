import assert from "node:assert/strict";
import test from "node:test";
import { ACTIONS } from "./content-actions.mjs";
import { formatted, withClockText } from "./calendar-host.mjs";
import { clearOf } from "./prepared-values.mjs";
import { withLanguage } from "./local-words.mjs";

const fresh = () => ({ children: [], numbers: {}, slots: {}, unresolved: [], uncalled: [] });
const node = (type, args) => ({ type, arguments: args });

test("clock fields keep quoted letters and require the zone name only outside quotes", () => {
  const date = new Date("2024-02-29T00:09:05Z");
  assert.equal(formatted("yy 'z' HH:mm:ss '' h", date), "24 z 00:09:05 ' 12");
  assert.equal(formatted("hh:mm z", date), undefined);
  const rules = { Timer: { writes: "elapsed", elapsed: "seconds", format: "label" } };
  const timer = node("Timer", { seconds: -3601.25, label: "At %s %s", keep: true });
  assert.deepEqual(withClockText(rules, timer).arguments, { keep: true, text: "At −1:00:01 %s" });
});

test("output pieces retain inline widget identity and fail before a partial write", () => {
  const view = node("Image", { callback: () => "unread" });
  const found = fresh();
  found.children.push("a");
  ACTIONS.pieces(found, ["b", node("Writer", { output: "c" }), view, "d"]);
  assert.equal(found.children[1], view);
  assert.equal(ACTIONS.pieces(found, ["x", node("Writer", { output: null })]), false);
  assert.deepEqual(found.children, ["abc", view, "d"]);
});

test("a step without callback results keeps both reasons and its original content", () => {
  const found = fresh();
  const content = node("View", { text: "a" });
  const step = node("Step", { content });
  const given = { stepIconBuilder: "icon", controlsBuilder: "controls" };
  ACTIONS.steps(found, [step], { given });
  assert.deepEqual(found.unresolved, ["stepIconBuilder", "controlsBuilder"]);
  assert.deepEqual(found.uncalled, found.unresolved);
  assert.equal(found.slots.content[0].arguments.content, content);
});

test("uneven ticks and incomplete corner sizes remain unresolved", () => {
  const found = fresh();
  const rule = { at: "n", evenTicks: "marks", within: "range" };
  const ticks = [0, 0.4, 1].map((n) => node("Tick", { n }));
  assert.equal(ACTIONS.evenTicks(found, ticks, { rule, given: {} }), false);
  assert.deepEqual(found.numbers, {});
  const corners = { topLeading: { width: 3 }, bottomLeading: { width: 7 } };
  assert.equal(clearOf(corners), undefined);
  assert.deepEqual(clearOf(corners, "horizontal"), { top: 0, leading: 7, bottom: 0, trailing: 0 });
});

test("supported script precedes a region match and invalid locales remain arguments", () => {
  const rules = { holders: { App: { locale: "locale", supported: "supported" } } };
  const app = (locale) => node("App", { locale, supported: ["zh_CN", "zh_Hant_TW"] });
  assert.equal(withLanguage(app("zh_Hant_CN"), {}, rules).environment.locale, "zh_Hant_TW");
  assert.equal(withLanguage(app("invalid"), {}, rules).arguments.locale, "invalid");
});

test("only an explicit null descriptor leaves the formatting buttons alone", () => {
  const found = fresh();
  assert.equal(ACTIONS.formatFacts(found, null), undefined);
  for (const value of [undefined, NaN, Infinity, -Infinity]) {
    assert.equal(ACTIONS.formatFacts(found, value), false);
  }
  assert.deepEqual(found, fresh());
});
