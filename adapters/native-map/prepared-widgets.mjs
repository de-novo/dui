// Apply the selected writes using the caller's own widgets, callbacks and
// source objects. Only formatting attributes and scalar observations cross.
import { WEIGHTS } from "./apple-fonts.mjs";
import { returned } from "./callback-results.mjs";
import { ungrouped } from "./entry-groups.mjs";
import { prepareValue } from "./prepare-value.mjs";

const many = (value) => [value ?? []].flat();
const append = (found, key, items) => (found.slots[key] ??= []).push(...items);
const observed = (value) => value && typeof value === "object" ? {
  type: value.type, written: Object.hasOwn(value.arguments ?? {}, "output"), output: value.arguments?.output,
} : value;

function output(found, value, { rule }) {
  const text = prepareValue("output", observed(value));
  if (text === undefined) return false;
  if (rule.output === "children") found.children.push(text);
  else append(found, rule.output, [text]);
}

function inline(action, found, values) {
  const prior = action === "pieces" ? found.children.at(-1) : undefined;
  const tail = typeof prior === "string" ? prior : undefined;
  const items = prepareValue(action, { items: Array.isArray(values) && values.map(observed), prior: tail });
  if (!items) return false;
  if (tail !== undefined) found.children.pop();
  for (const item of items) {
    if (typeof item === "string") found.children.push(item);
    else {
      const run = values[item];
      found.children.push(action === "pieces" ? run : { ...run, declares: [["display", "inline"], ...(run.declares ?? [])] });
    }
  }
}

function marks(action) {
  return (found, value, { given, rule }) => {
    const range = given[rule.within] ?? [0, 1];
    const values = action === "evenTicks" ? ungrouped(value, rule.groups).map((v) => v?.arguments?.[rule.at]) : undefined;
    const step = action === "stepTicks" ? Number(rule.by ? given[rule.by] : value) : undefined;
    const count = prepareValue(action, { range, values, step });
    if (count === undefined) return false;
    found.numbers[rule[action]] = count;
    if (rule.shownAs) found.variant = rule.shownAs;
  };
}

function format(action) {
  return (found, value) => {
    // JSON would turn a nonfinite number into the explicit empty selection.
    if (typeof value === "number" && !Number.isFinite(value)) return false;
    const result = prepareValue(action, { value, weights: WEIGHTS });
    if (!result) return false;
    if (result.numbers) Object.assign(found.numbers, result.numbers);
    if (result.color !== undefined) found.style.push(["accentColor", { kind: "color", value: result.color }]);
  };
}

function formatRows(found, configuration, { rule, given }) {
  const chosen = given[rule.formatRows]?.arguments?.formattingStyleKey;
  const plan = prepareValue("formatRows", { configuration, chosen });
  if (!plan) return false;
  if (!plan.rows) return;
  const { formattingStyles, groups } = configuration.arguments;
  const styles = many(formattingStyles).map((style, at) => ({
    ...style, arguments: { ...style.arguments, isSelected: plan.selected[at] },
  }));
  const rows = groups.map((group, i) => {
    if (!plan.rows[i].some(Boolean)) return group;
    const components = many(group.arguments.components).flatMap((item, k) => plan.rows[i][k] ? styles : [item]);
    return { ...group, arguments: { ...group.arguments, components } };
  });
  append(found, "content", rows);
}

function place(found, value) {
  if (!value || Object.keys(value).length !== 2 || !Object.hasOwn(value, "numbers") || !Object.hasOwn(value, "slots")) return false;
  Object.assign(found.numbers, value.numbers);
  for (const [name, items] of Object.entries(value.slots)) append(found, name, items);
}

function steps(found, value, { given, speaker }) {
  const icons = given.stepIconBuilder == null ? [] : returned(given.stepIconBuilder);
  const custom = given.controlsBuilder != null;
  const controls = custom && returned(given.controlsBuilder);
  const plan = prepareValue("steps", {
    open: given.currentStep ?? 0, type: given.type, custom,
    continue: given.onStepContinue != null, cancel: given.onStepCancel != null,
    steps: Array.isArray(value) && value.map((step, at) => ({
      type: step?.type, active: step?.arguments?.isActive, label: step?.arguments?.label != null, icon: icons?.[at] != null,
    })),
  });
  if (!plan) return false;
  for (const [name, answer] of [["stepIconBuilder", icons], ["controlsBuilder", controls]]) {
    if (answer !== undefined) continue;
    found.unresolved.push(name);
    found.uncalled.push(name);
  }
  const buttons = custom ? { controls: many(controls) } : {
    continue: [speaker.say("material.continueButtonLabel")], cancel: [speaker.say("material.cancelButtonLabel")],
  };
  const rows = plan.places.map(({ numbers, number }, i) => {
    const { content, ...header } = value[i].arguments ?? {};
    const slots = number === undefined ? { "own-icon": [icons[i]] } : { number: [number] };
    if (numbers.open) {
      Object.assign(numbers, plan.buttons);
      Object.assign(slots, buttons);
    }
    return { ...value[i], arguments: { ...(numbers.open ? { content } : {}), ...header, place: { numbers, slots } } };
  });
  place(found, { numbers: plan.numbers, slots: { content: rows } });
  if (plan.body === undefined) return;
  const content = value[plan.body].arguments?.content;
  place(found, { numbers: plan.buttons ?? {}, slots: { ...(content == null ? {} : { body: many(content) }), ...buttons } });
}

export const preparedActions = {
  pieces: (found, value) => inline("pieces", found, [value].flat()),
  runs: (found, value) => inline("runs", found, value),
  output, steps, place, formatRows, formatFacts: format("formatFacts"), formatWord: format("formatWord"),
  evenTicks: marks("evenTicks"), stepTicks: marks("stepTicks"),
};
