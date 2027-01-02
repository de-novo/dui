// Only live handles cross this boundary. Rust validates and bounds the
// commands, chooses the operation and joins observations to their case.
import { collectCanvases } from "../canvas/canvas-elements.mjs";
import { documentRouting } from "../document/address-handles.mts";
import { pageAddress } from "../document/address-reads.mts";
import { serializeDocumentTree } from "../document/document-tree.mjs";
import { mountEvidence } from "../document/mount-handles.mts";
import { state } from "../host/artifacts.mjs";
import { memoryCheckpoint } from "../host/memory.mts";
import { servedMode } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { network } from "../network/ledger.mts";
import { beginReplayStep, observeReplayTime } from "../report/replay-time.mts";
import { storedEntries } from "../storage/web-storage.mjs";
import { collectStylesheets } from "../style/stylesheets.mjs";
import { noteStyleInputChange } from "../time/instant-host.mts";
import { settleAgain } from "../time/time-states.mts";
import { dom, putUnits, replay, rules } from "../worker-rules.mts";
import {
  activeElement,
  bindTargets,
  hiddenReason,
  identifier,
  realm,
  treeMarkup,
} from "./replay-targets.mts";
import { invisible } from "./replay-access.mts";
import { bindGestures, gestureListener, type Gesture } from "./replay-gesture.mts";
import { historyBinding } from "./replay-history.mts";
import { bindKeyboard, type Stroke } from "./replay-keyboard.mts";
import {
  choiceReader,
  optionDisabled,
  pageReader,
  settleDocument,
  type Progress,
} from "./replay-observations.mts";

type Command = { targetId: string; scoped?: boolean } & (
  | { kind: "key"; stroke: Stroke }
  | { kind: "gesture"; gesture: Gesture }
  | { kind: "input"; value: string }
  | { kind: "focus" | "click" | "back" | "forward" }
  | { kind: "select" | "deselect"; optionId: string }
);
type Plan = { plan?: { steps: Command[] }; observe?: boolean };
const { operations } = replay;
const blocked: Readonly<Record<number, string>> = replay.results;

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
  return (trees: (Document | ShadowRoot)[]) => {
    const values: (string | boolean)[] = [];
    for (const tree of trees)
      for (const el of tree.querySelectorAll("input,textarea,option")) {
        const view = realm(el);
        if (el instanceof view.HTMLInputElement) {
          values.push(inputValue.call(el), checked.call(el), mixed.call(el));
        } else if (el instanceof view.HTMLTextAreaElement) {
          values.push(text.call(el));
        } else if (el instanceof view.HTMLOptionElement) {
          values.push(selected.call(el));
        }
      }
    return values;
  };
}

function snapshot(
  controls: ReturnType<typeof controlReader>,
  registry: ReturnType<typeof bindTargets>,
) {
  const { trees } = registry.scan();
  return {
    markup: treeMarkup(trees),
    focus: activeElement(),
    control: controls(trees),
    requests: [...network.answered, ...network.failed, ...network.pending],
  };
}

function textField(target: Element | undefined) {
  if (
    !target ||
    !(
      target instanceof realm(target).HTMLInputElement ||
      target instanceof realm(target).HTMLTextAreaElement
    )
  )
    return;
  putUnits(target.type);
  return rules.dui_replay_text_control() ? target : undefined;
}

function targets(id: string) {
  return [...window.document.querySelectorAll("[id]")].filter((el) => el.id === id);
}

function resolve(
  command: Command,
  choice: ReturnType<typeof choiceReader>,
  registry: ReturnType<typeof bindTargets>,
) {
  if (command.kind === "back" || command.kind === "forward") {
    return {
      action: rules.dui_history_request(operations[command.kind]),
      target: window.document.documentElement,
    };
  }
  // Avoid interpolating an id in a selector. Query afresh after every
  // settlement because a framework may replace the original control.
  const matches = command.scoped ? registry.resolve(command.targetId) : targets(command.targetId);
  const target = matches[0];
  const field = textField(target);
  const action = rules.dui_replay_action(
    operations[command.kind],
    matches.length,
    !!target &&
      target instanceof realm(target).HTMLElement &&
      target.isConnected &&
      !hiddenReason(target) &&
      !invisible(target) &&
      !(command.scoped && command.kind === "key"),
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
  const tree = target?.getRootNode() as Document | ShadowRoot | undefined;
  const options = tree
    ? [...tree.querySelectorAll("[id]")].filter((node) => node.id === command.optionId)
    : [];
  const option =
    options[0] && options[0] instanceof realm(options[0]).HTMLOptionElement
      ? options[0]
      : undefined;
  const select = target && target instanceof realm(target).HTMLSelectElement ? target : undefined;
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

// The page between two steps, under the names that the result gives the final page.
function presentPage() {
  const location = pageAddress();
  return {
    tree: serializeDocumentTree(),
    mount: mountEvidence(),
    settledUrl: location.href,
    location,
    routing: documentRouting(location),
  };
}

// The names of what the page has stored. The values stay here.
function storedNames() {
  const { storage, sessionStorage, cookies } = storedEntries();
  return {
    storage: Object.keys(storage),
    sessionStorage: Object.keys(sessionStorage),
    cookies: Object.keys(cookies),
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
  const history = historyBinding();
  const registry = bindTargets(gestureListener);
  const gestures = bindGestures(registry);
  const page = binding.observe ? pageReader(choice, registry, gestures) : undefined;
  return async (progress: Progress) => {
    history.startRoute();
    const opened = binding.plan && presentPage();
    const facts: object[] = [];
    const moves: object[] = [];
    const between: object[] = [];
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
      const resolved = resolve(command, choice, registry);
      const { target, field, option } = resolved;
      const pending =
        resolved.action === dom.REPLAY_GESTURE &&
        command.kind === "gesture" &&
        target instanceof window.HTMLElement
          ? gestures.prepare(target, command.targetId, command.gesture)
          : undefined;
      const action =
        pending?.action ??
        (resolved.action === dom.REPLAY_GESTURE ? dom.REPLAY_UNSUPPORTED : resolved.action);
      const result = blocked[action];
      if (result !== undefined) {
        facts.push({ index, result });
        await settleDocument(progress);
        await memoryCheckpoint("replay");
        if (rules.dui_replay_stops(action)) break;
        continue;
      }
      if (!target || !(target instanceof realm(target).HTMLElement))
        throw new Error("replay target unavailable");
      history.begin();
      page?.advance();
      const before = snapshot(controls, registry);
      const selection = choice(target);
      let keyboard;
      let clickTarget: string | undefined;
      const motion = pending?.dispatch?.();
      const traversal = action === dom.REPLAY_BACK || action === dom.REPLAY_FORWARD;
      if (traversal) history.dispatch(action === dom.REPLAY_BACK);
      else if (action === dom.REPLAY_GESTURE) {
        if (!motion) throw new Error("gesture dispatch unavailable");
      } else if (action === dom.REPLAY_KEY && command.kind === "key" && key)
        keyboard = key(target, command.stroke);
      else if (action === dom.REPLAY_FOCUS) focus.call(target);
      else if (action === dom.REPLAY_CLICK) {
        const doc = target.ownerDocument;
        const record = (event: Event) => {
          if (event.composedPath()[0] !== target) return;
          if (event.target === target) clickTarget = command.targetId;
          else if (event.target instanceof realm(target).Element) {
            clickTarget = identifier(event.target.id);
          }
        };
        doc.addEventListener("click", record, true);
        try {
          click.call(target);
        } finally {
          doc.removeEventListener("click", record, true);
        }
      } else if (
        (action === dom.REPLAY_SELECT || action === dom.REPLAY_DESELECT) &&
        option &&
        setSelected
      ) {
        setSelected.call(option, action === dom.REPLAY_SELECT);
        target.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
        target.dispatchEvent(new Event("change", { bubbles: true }));
      } else if (action === dom.REPLAY_INPUT && command.kind === "input" && field) {
        const set = field instanceof realm(field).HTMLInputElement ? input : textarea;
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
        const after = snapshot(controls, registry);
        const current =
          selection &&
          (command.scoped ? registry.resolve(command.targetId) : targets(command.targetId));
        return {
          navigation: history.changes(),
          motion: motion?.(),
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
      // Only the last step can use a selected instant. Earlier observations
      // follow the drained page on which the next command actually runs.
      if (index + 1 === binding.plan?.steps.length) {
        observeReplayTime(() => {
          selected = read();
          selectedPage = page?.read();
        });
      }
      await settleDocument(progress);
      await memoryCheckpoint("replay");
      const navigationGap = history.end(traversal);
      const addresses = history.addresses();
      // The result has the final page. A followed replay can also change
      // what was shown between clicks without touching the history.
      const beforeNext = index + 1 < (binding.plan?.steps.length ?? 0);
      const intermediatePage =
        beforeNext && (addresses || servedMode)
          ? {
              ...presentPage(),
              stylesheets: servedMode ? collectStylesheets() : undefined,
              canvases: servedMode ? collectCanvases() : undefined,
            }
          : undefined;
      if (addresses) {
        moves.push({ index, ...addresses, ...storedNames(), page: intermediatePage });
      } else if (intermediatePage) {
        between.push({ index, page: intermediatePage });
      }
      if (navigationGap) {
        observeReplayTime();
        facts.push({ index, result: blocked[navigationGap] });
        break;
      }
      const fact = { index, result: "dispatched", keyboard, clickTarget, ...(selected ?? read()) };
      facts.push(fact);
      if (pages && page) pages.push(selectedPage ?? page.read());
      // A later attempt keeps the effects that led to that attempt.
      // The final step follows the selection made by executionResult.
      finish = () => {
        if (selected) Object.assign(fact, selected);
        if (selectedPage && pages) pages[pages.length - 1] = selectedPage;
      };
    }
    progress.replayed = facts.length > 0;
    return () => {
      observeReplayTime();
      finish?.();
      return {
        replayFromBase: binding.plan ? history.linked() : undefined,
        replayOpened: opened,
        replayFacts: binding.plan ? facts : undefined,
        replayMoves: binding.plan ? moves : undefined,
        replayBetween: between.length ? between : undefined,
        replayPages: pages,
      };
    };
  };
}
