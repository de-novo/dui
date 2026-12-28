// Only live handles cross this boundary. Rust validates and bounds the
// commands, chooses the operation and joins observations to their case.
import { state } from "../host/artifacts.mjs";
import { memoryCheckpoint } from "../host/memory.mjs";
import { window } from "../host/sandbox.mjs";
import { network } from "../network/ledger.mjs";
import { beginReplayStep, observeReplayTime } from "../report/replay-time.mts";
import { noteStyleInputChange } from "../time/clock.mjs";
import { settleAgain } from "../time/time-states.mjs";
import { dom, putUnits, rules } from "../worker-rules.mts";
import { bindKeyboard, type Stroke } from "./replay-keyboard.mts";
import { choiceReader, optionDisabled, pageReader } from "./replay-observations.mts";
import { settleDocument } from "./settle.mjs";

type Command = { targetId: string } & (
  | { kind: "key"; stroke: Stroke }
  | { kind: "input"; value: string }
  | { kind: "focus" | "click" }
  | { kind: "select" | "deselect"; optionId: string }
);
type Plan = { plan?: { steps: Command[] }; observe?: boolean };
const operations = {
  key: dom.REPLAY_KEY,
  focus: dom.REPLAY_FOCUS,
  input: dom.REPLAY_INPUT,
  click: dom.REPLAY_CLICK,
  select: dom.REPLAY_SELECT,
  deselect: dom.REPLAY_DESELECT,
};
const blocked = new Map([
  [dom.REPLAY_NOT_FOCUSED, "notFocused"],
  [dom.REPLAY_DISABLED, "disabled"],
  [dom.REPLAY_READ_ONLY, "readOnly"],
  [dom.REPLAY_MISSING, "missing"],
  [dom.REPLAY_AMBIGUOUS, "ambiguous"],
  [dom.REPLAY_UNSUPPORTED, "unsupported"],
]);

// Form properties are live even when outerHTML is unchanged. A click may
// change a different control. Read the platform accessors, not getters a
// framework installs on individual nodes. Only a boolean leaves this host.
function controlReader() {
  const input = window.HTMLInputElement.prototype;
  const textarea = window.HTMLTextAreaElement.prototype;
  const option = window.HTMLOptionElement.prototype;
  const getter = (prototype: object, key: string) => {
    const read = Object.getOwnPropertyDescriptor(prototype, key)?.get;
    if (!read) throw new Error("replay control accessor unavailable");
    return read;
  };
  const inputValue = getter(input, "value");
  const checked = getter(input, "checked");
  const mixed = getter(input, "indeterminate");
  const text = getter(textarea, "value");
  const selected = getter(option, "selected");
  return () => {
    const values: (string | boolean)[] = [];
    for (const el of window.document.querySelectorAll("input,textarea,option")) {
      if (el instanceof window.HTMLInputElement) {
        values.push(inputValue.call(el), checked.call(el), mixed.call(el));
      } else if (el instanceof window.HTMLTextAreaElement) {
        values.push(text.call(el));
      } else if (el instanceof window.HTMLOptionElement) {
        values.push(selected.call(el));
      }
    }
    return values;
  };
}

function snapshot(controls: ReturnType<typeof controlReader>) {
  const doc = window.document;
  return {
    markup: doc.documentElement?.outerHTML,
    focus: doc.activeElement,
    control: controls(),
    requests: [...network.answered, ...network.failed, ...network.pending],
  };
}

function textField(target: Element | undefined) {
  if (!(target instanceof window.HTMLInputElement || target instanceof window.HTMLTextAreaElement))
    return;
  putUnits(target.type);
  return rules.dui_replay_text_control() ? target : undefined;
}

function targets(id: string) {
  return [...window.document.querySelectorAll("[id]")].filter((el) => el.id === id);
}

function resolve(command: Command, choice: ReturnType<typeof choiceReader>) {
  // Avoid interpolating an id in a selector. Query afresh after every
  // settlement because a framework may replace the original control.
  const matches = targets(command.targetId);
  const target = matches[0];
  const field = textField(target);
  const action = rules.dui_replay_action(
    operations[command.kind],
    matches.length,
    target instanceof window.HTMLElement &&
      target.isConnected &&
      !target.closest("[inert],[hidden]"),
    target?.matches(":disabled") ?? false,
    !!field,
    field?.readOnly ?? false,
  );
  if (action === dom.REPLAY_KEY)
    return {
      action: rules.dui_replay_keyboard_target(window.document.activeElement === target),
      target,
      field,
    };
  if ((action !== dom.REPLAY_SELECT && action !== dom.REPLAY_DESELECT) || !("optionId" in command))
    return { action, target, field };
  const options = targets(command.optionId);
  const option = options[0] instanceof window.HTMLOptionElement ? options[0] : undefined;
  const select = target instanceof window.HTMLSelectElement ? target : undefined;
  const state = choice(select);
  const observed = state?.options?.find((o) => o.targetId === command.optionId);
  return {
    action: rules.dui_replay_select(
      action,
      !!select,
      options.length,
      !!option && option.closest("select") === select,
      !!observed,
      !!option && optionDisabled(option),
      select?.multiple ?? false,
      observed?.selected ?? false,
    ),
    target,
    field,
    option,
  };
}

// Capture the installed platform setters before a framework adds a per-node
// value tracker. The replay plan must not become application boot data.
export function bindReplay() {
  const binding = state._duiReplay as Plan | undefined;
  delete state._duiReplay;
  if (!binding) return;
  const input = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value")?.set;
  const textarea = Object.getOwnPropertyDescriptor(
    window.HTMLTextAreaElement.prototype,
    "value",
  )?.set;
  const { InputEvent, Event } = window;
  const { focus, click } = window.HTMLElement.prototype;
  const controls = controlReader();
  const choice = choiceReader();
  const key = binding.plan?.steps.some((step) => step.kind === "key") ? bindKeyboard() : undefined;
  const setSelected = Object.getOwnPropertyDescriptor(
    window.HTMLOptionElement.prototype,
    "selected",
  )?.set;
  const page = binding.observe ? pageReader(choice) : undefined;
  return async (progress: object) => {
    const facts: object[] = [];
    const pages = page && [page.read()];
    let finish: (() => void) | undefined;
    for (const [index, command] of (binding.plan?.steps ?? []).entries()) {
      // This target is resolved on the fully drained page. Even a timer
      // that changed only a closure may have advanced its clock. A blocked
      // target is also a new observation of that page.
      beginReplayStep();
      finish = undefined;
      settleAgain();
      noteStyleInputChange();
      const { action, target, field, option } = resolve(command, choice);
      const result = blocked.get(action);
      if (result !== undefined) {
        facts.push({ index, result });
        await settleDocument(progress);
        await memoryCheckpoint("replay");
        if (rules.dui_replay_stops(action)) break;
        continue;
      }
      if (!(target instanceof window.HTMLElement)) throw new Error("replay target unavailable");
      page?.advance();
      const before = snapshot(controls);
      const selection = choice(target);
      let keyboard;
      if (action === dom.REPLAY_KEY && command.kind === "key" && key)
        keyboard = key(target, command.stroke);
      else if (action === dom.REPLAY_FOCUS) focus.call(target);
      else if (action === dom.REPLAY_CLICK) click.call(target);
      else if (
        (action === dom.REPLAY_SELECT || action === dom.REPLAY_DESELECT) &&
        option &&
        setSelected
      ) {
        setSelected.call(option, action === dom.REPLAY_SELECT);
        target.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
        target.dispatchEvent(new Event("change", { bubbles: true }));
      } else if (action === dom.REPLAY_INPUT && command.kind === "input" && field) {
        const set = field instanceof window.HTMLInputElement ? input : textarea;
        if (!set) throw new Error("replay setter unavailable");
        set.call(field, command.value);
        field.dispatchEvent(
          new InputEvent("input", {
            bubbles: true,
            composed: true,
            inputType: "insertReplacementText",
            data: command.value,
          }),
        );
        field.dispatchEvent(new Event("change", { bubbles: true }));
      } else if (action !== dom.REPLAY_KEEP) throw new Error("unrecognized replay operation");
      const read = () => {
        const after = snapshot(controls);
        const current = selection && targets(command.targetId);
        return {
          selection: selection && {
            before: selection,
            after: current?.length === 1 ? choice(current[0]) : undefined,
          },
          effects: {
            markup: before.markup !== after.markup,
            focus: before.focus !== after.focus,
            control:
              before.control.length !== after.control.length ||
              before.control.some((value, i) => value !== after.control[i]),
            requests:
              before.requests.length !== after.requests.length ||
              before.requests.some((entry, i) => entry !== after.requests[i]),
          },
        };
      };
      let selected: ReturnType<typeof read> | undefined;
      let selectedPage: ReturnType<ReturnType<typeof pageReader>["read"]> | undefined;
      observeReplayTime(() => {
        selected = read();
        selectedPage = page?.read();
      });
      await settleDocument(progress);
      await memoryCheckpoint("replay");
      const fact = { index, result: "dispatched", keyboard, ...read() };
      facts.push(fact);
      if (pages && page) pages.push(page.read());
      // A later attempt keeps the effects that led to that attempt.
      // The final step follows the selection made by executionResult.
      finish = () => {
        if (selected) Object.assign(fact, selected);
        if (selectedPage && pages) pages[pages.length - 1] = selectedPage;
      };
    }
    return () => {
      observeReplayTime();
      finish?.();
      return {
        replayFacts: binding.plan ? facts : undefined,
        replayPages: pages,
      };
    };
  };
}
