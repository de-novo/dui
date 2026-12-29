// Document facts for bounded exploration. Never record form values, labels,
// text, response bodies or live handles. Rust decides what to attempt next.
import { movedIntersections } from "../layout/past-reads.mts";
import { sha256Hex } from "../host/digest.mjs";
import { recordUncaughtError } from "../host/error-handles.mts";
import { height, liveResizeEnabled, probeGlobalName } from "../host/options.mts";
import { xpath } from "../host/paths.mts";
import { window } from "../host/sandbox.mjs";
import { hostTaskBoundary } from "../time/instant-host.mts";
import { trackRequests } from "../network/replay-requests.mts";
import { currentRectangle } from "../report/replay-time.mts";
import { drainVirtualTimers } from "../report/time-snapshot.mjs";
import { nextDeliveries, readDeliveries } from "../time/delivery-host.mts";
import { virtualNow } from "../time/instant-host.mts";
import { dom, putUnits, replay, rules, settling, sweep } from "../worker-rules.mts";

import {
  gestureListener,
  pageScrollExtent,
  sweepViewportTo,
  type bindGestures,
} from "./replay-gesture.mts";
import { accessReader } from "./replay-access.mts";
import { historyBinding } from "./replay-history.mts";
import {
  activeElement,
  identifier,
  realm,
  treeMarkup,
  type bindTargets,
} from "./replay-targets.mts";

function repeatedIds(tree: Document | ShadowRoot = window.document) {
  const ids = new Set<string>();
  const repeated = new Set<string>();
  for (const node of tree.querySelectorAll("[id]")) {
    if (ids.has(node.id)) repeated.add(node.id);
    ids.add(node.id);
  }
  return repeated;
}

function addressable(id: string, repeated: Set<string>) {
  return !repeated.has(id) && identifier(id) !== undefined;
}

export function optionDisabled(option: HTMLOptionElement) {
  return option.disabled || !!option.closest("optgroup[disabled]");
}

// The native getters are captured before an application installs value trackers.
// Only selection bits and references leave this boundary.
export function choiceReader() {
  const input = window.HTMLInputElement.prototype;
  const checked = Object.getOwnPropertyDescriptor(input, "checked")!.get!;
  const indeterminate = Object.getOwnPropertyDescriptor(input, "indeterminate")!.get!;
  const selected = Object.getOwnPropertyDescriptor(
    window.HTMLOptionElement.prototype,
    "selected",
  )!.get!;
  return (node: Element | undefined, repeated?: Set<string>, limit = dom.REPLAY_MAX_OPTIONS) => {
    if (!node) return;
    const view = realm(node);
    if (node instanceof view.HTMLInputElement) {
      if (node.type === "checkbox")
        return {
          kind: "checkbox",
          checked: checked.call(node),
          indeterminate: indeterminate.call(node),
        };
      if (node.type === "radio") return { kind: "radio", checked: checked.call(node) };
    }
    if (!(node instanceof view.HTMLSelectElement)) return;
    const duplicates =
      node.getRootNode() === window.document
        ? (repeated ?? repeatedIds())
        : repeatedIds(node.getRootNode() as Document | ShadowRoot);
    const options = [];
    let omitted = 0;
    for (const option of node.options) {
      if (
        options.length >= limit ||
        !addressable(option.id, duplicates) ||
        option.closest("[hidden],[inert]")
      ) {
        omitted++;
        continue;
      }
      options.push({
        targetId: option.id,
        selected: selected.call(option) as boolean,
        disabled: optionDisabled(option),
      });
    }
    return { kind: "select", multiple: node.multiple, options, omitted };
  };
}

function kindOf(node: Element) {
  const view = realm(node);
  const field = node instanceof view.HTMLInputElement || node instanceof view.HTMLTextAreaElement;
  const role = field
    ? dom.CONTROL_FIELD
    : node instanceof view.HTMLButtonElement
      ? dom.CONTROL_BUTTON
      : node instanceof view.HTMLAnchorElement && node.hasAttribute("href")
        ? dom.CONTROL_LINK
        : 0;
  putUnits(field ? node.type : "");
  return replay.controls[rules.dui_replay_control(role)] || undefined;
}

export function pageReader(
  choice: ReturnType<typeof choiceReader>,
  registry: ReturnType<typeof bindTargets>,
  gestures: ReturnType<typeof bindGestures>,
) {
  const requests = trackRequests();
  function read() {
    const survey = registry.scan();
    const { repeated, omit } = survey;
    const access = accessReader(survey);
    const active = activeElement();
    const controls = [];
    let remaining = dom.REPLAY_MAX_OPTIONS;
    for (const { node, targetId, scoped } of survey.candidates) {
      const view = realm(node);
      const selection = choice(node, repeated, remaining);
      const kind = selection
        ? "choice"
        : (kindOf(node) ?? (gestureListener(node) ? "region" : undefined));
      if (!kind || controls.length >= dom.CONTROL_LIMIT) {
        omit(!kind ? "unsupported" : "limit");
        continue;
      }
      remaining -= selection?.options?.length ?? 0;
      const field =
        node instanceof view.HTMLInputElement || node instanceof view.HTMLTextAreaElement;
      const disabled = node.matches(":disabled") || node.getAttribute("aria-disabled") === "true";
      controls.push({
        targetId,
        scoped,
        access: access(node, disabled),
        gestures: gestures.interests(node),
        kind,
        selection,
        disabled,
        focused: active === node,
        formMember: "form" in node && node.form ? true : undefined,
        readOnly: kind === "text" && field && node.readOnly,
      });
    }
    const omissions = Array.from(survey.omissions, ([reason, count]) => ({ reason, count }));
    return {
      markupSha256: sha256Hex(treeMarkup(survey.trees)),
      timeMs: Math.floor(virtualNow()),
      history: historyBinding().read(controls.some((control) => control.kind === "link")),
      controls,
      omittedControls: omissions.reduce((sum, item) => sum + item.count, 0),
      omissions: omissions.length ? omissions : undefined,
      requests: requests.snapshot(),
      deliveries: readDeliveries(),
    };
  }
  return {
    read,
    advance: () => {
      requests.advance();
      nextDeliveries();
    },
  };
}

// Capture the extent before any scroll listener can replace the document.
// Each visit resumes after the timer drain and the host's task boundary.
export async function scrollViewportThrough() {
  const op = sweep.operations;
  const observed = !!rules.dui_intersection_active();
  const root = observed ? window.document.documentElement : null;
  const source = rules.dui_sweep_source(
    observed,
    liveResizeEnabled,
    !!movedIntersections.size,
    !!root,
  );
  if (source === op.SKIP) return { scrolled: false, positions: 0, scrollHeight: 0 };
  const checkpoint =
    source === op.LIVE && root ? currentRectangle(root, xpath(root), "extent") : null;
  const scrollHeight = checkpoint ?? pageScrollExtent("y", "height");
  let positions = 0;
  let previous = -1;
  for (;;) {
    const next = rules.dui_sweep_next(height, scrollHeight, previous);
    const action = rules.dui_sweep_action(previous, next);
    if (action === op.INVALID) throw new RangeError("No finite viewport position");
    if (action === op.SKIP) break;
    sweepViewportTo(action === op.RETURN ? 0 : next);
    if (action === op.VISIT) positions++;
    await drainVirtualTimers(sweep.scrollTimers);
    await hostTaskBoundary();
    if (action === op.RETURN) break;
    previous = next;
  }
  return { scrolled: positions > 0, positions, scrollHeight };
}

// Preserve the last completed observation if a host callback throws.
export interface Progress {
  timerDrain: { fired: number; recurringFired?: number; remaining: number; virtualNow: number };
  viewportScrollThrough: Awaited<ReturnType<typeof scrollViewportThrough>>;
}

export function settlingProgress(): Progress {
  return {
    timerDrain: { fired: 0, remaining: 0, virtualNow: 0 },
    viewportScrollThrough: { scrolled: false, positions: 0, scrollHeight: 0 },
  };
}

async function drainRounds(reached: Progress, steps: number[]) {
  for (const step of steps) {
    if (step === settling.operations.BOUNDARY) await hostTaskBoundary();
    else if (step === settling.operations.DRAIN)
      reached.timerDrain = await drainVirtualTimers(settling.timers);
    else throw new Error("Unknown timer step");
  }
}

export async function settleDocument(reached: Progress) {
  try {
    for (const step of settling.first) {
      if (step === settling.operations.BOUNDARY) await hostTaskBoundary();
      else if (step === settling.operations.DRAIN)
        reached.timerDrain = await drainVirtualTimers(settling.timers);
      else if (step === settling.operations.SWEEP)
        reached.viewportScrollThrough = await scrollViewportThrough();
      else throw new Error("Unknown document step");
    }
    await drainRounds(reached, settling.afterScroll);
  } catch (error) {
    recordUncaughtError("settle-error", error);
  }
}

interface Probe {
  __duiProbeInternalDrive?: unknown;
  __duiProbeInternalFinalize?: unknown;
}

export async function driveRouteProbe(reached: Progress) {
  try {
    const target: Probe | null = probeGlobalName ? Reflect.get(window, probeGlobalName) : null;
    const drive = target?.__duiProbeInternalDrive;
    if (typeof drive === "function") {
      const op = settling.operations;
      let completed = 0;
      while (rules.dui_probe_next(completed, op.READY) === op.DRIVE) {
        let outcome: number;
        try {
          outcome = rules.dui_probe_next(completed, drive() ? op.ACTION : op.STOP);
        } catch (error) {
          outcome = rules.dui_probe_next(completed, op.THREW);
          if (outcome === op.REPORT) recordUncaughtError("route-probe-drive-error", error);
        }
        if (outcome !== op.WAIT) break;
        await drainRounds(reached, settling.afterAction);
        completed++;
      }
    }
    const finalize = target?.__duiProbeInternalFinalize;
    if (typeof finalize === "function") finalize();
  } catch (error) {
    recordUncaughtError("route-probe-finalize-error", error);
  }
}
