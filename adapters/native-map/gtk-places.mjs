// Toolkit sizes, placement and model declarations are resolved by Rust.
// The host owns the source, the callbacks and any surrounding measurements.
import { place } from "./observations.mts";

export function measured(gtk, { rule, around }, input) {
  const request = { op: rule.by, rule, ...input };
  for (;;) {
    const answer = place({ gtk }, request);
    if (!answer?.need) return answer;
    request[answer.need] = around(answer.path ?? rule[answer.need], answer.what) ?? null;
  }
}

function models(tools, input, on) {
  const rows = measured("geometry", tools, input);
  return { gives: rows.map((model) => tools.like("model", undefined, { ...(on ? { on } : {}), model })) };
}

export const gtkPlaceRules = {
  pointedBox(tools) {
    return models(tools, { rect: tools.given("pointing-to") }, tools.rule.on);
  },
  partChosen({ rule, read, like }) {
    const last = read.at(-1).value;
    const on = place({ gtk: "appearance" }, { op: rule.by, rule, value: String(last?.value ?? last), path: read[0].path });
    return { gives: [like(rule.gives, false, { on })] };
  },
  tabArrows(tools) {
    const { rule, given, around, like } = tools;
    const tabs = around(rule.tabs, "the widths of the tabs");
    const shown = measured("geometry", tools, { tabs, scrollable: given("scrollable") });
    return { gives: [like(rule.gives, shown, { on: "arrow" })] };
  },
  scrollIndicators(tools) {
    return models(tools, { flags: tools.read.map(({ value }) => value?.value ?? value) });
  },
  expanderIndent(tools) {
    return models(tools, { indent: tools.given("indent-for-depth"), forIcon: tools.given("indent-for-icon") }, "child");
  },
  layerSource(tools) {
    return models(tools, { rect: tools.given("layer.sourceRect"), owner: tools.read.at(-1).owner });
  },
};
