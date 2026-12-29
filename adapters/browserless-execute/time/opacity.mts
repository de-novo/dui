/// <reference lib="es2024.promise" />
// Keep page objects and CSSOM identity in the host. The WebAssembly module
// owns the CSS grammar, eligibility, timing and replacement calculations.
import ElementIDL from "jsdom/lib/generated/idl/Element.js";
import { isDocument } from "../host/node-type.mts";
import { nameInterface } from "../host/platform-names.mjs";
import { window } from "../host/sandbox.mjs";
import { capturingReadTime } from "../layout/past-reads.mts";
import {
  animations as spec,
  putNumbers,
  putText,
  putUnits,
  readUnits,
  rules,
} from "../worker-rules.mts";
import { virtualNow } from "./instant-host.mts";
import { cancelVirtualTask, enqueueVirtualTask } from "./timer-arguments.mts";

interface Frame {
  offset: number;
  easing?: unknown;
  composite?: string;
  values: [string, unknown][];
}

interface OpacityEffect {
  easing: string;
  composition: string;
  timing: {
    durationMs: number;
    delayMs: number;
    endDelayMs: number;
    iterations: number | "infinite";
    iterationStart: number;
    direction: string;
    fill: string;
  };
}

const directions = ["normal", "reverse", "alternate", "alternateReverse"];
const fills = ["none", "backwards", "forwards", "both"];
const composites = ["replace", "auto", "add", "accumulate"];
const easings: readonly unknown[] = ["linear"];

function primitive(value: unknown) {
  if (typeof value === "string") return rules.dui_parse(putText(value));
  return typeof value === "number" && Number.isFinite(value) ? value : NaN;
}

interface LiveAnimation {
  currentTime: number | null;
}

const tracks = new WeakMap<LiveAnimation, Float64Array>();

function recordOpacity(animation: LiveAnimation, frames: Frame[], effect: OpacityEffect) {
  const t = effect.timing;
  const n = 9 + frames.length * 4;
  if (n > rules.dui_capacity()) return;
  const data = new Float64Array(n);
  data.set([
    t.durationMs,
    t.delayMs,
    t.iterations === "infinite" ? Infinity : t.iterations,
    directions.indexOf(t.direction),
    fills.indexOf(t.fill),
    t.endDelayMs,
    t.iterationStart,
    easings.indexOf(effect.easing),
    composites.indexOf(effect.composition),
  ]);
  for (let i = 0; i < frames.length; ++i) {
    const { values, offset, easing = "linear", composite = "auto" } = frames[i]!;
    const declaration = values.find(([name]) => name === "opacity");
    data.set(
      [
        offset,
        declaration ? primitive(declaration[1]) : -Infinity,
        easings.indexOf(easing),
        composites.indexOf(composite),
      ],
      9 + i * 4,
    );
  }
  tracks.set(animation, data);
}

type Effects = ReadonlyMap<LiveAnimation, Element>;

function important(style?: CSSStyleDeclaration) {
  return style?.getPropertyPriority("opacity") || style?.getPropertyPriority("all");
}

// Computed declarations don't expose !important. Only report a sample
// when live CSSOM reads establish that it can affect this element.
function priorityKnown(node: Element & { style?: CSSStyleDeclaration }) {
  if (!node.isConnected || node.getRootNode() !== node.ownerDocument || important(node.style)) {
    return false;
  }
  let remaining = 512;
  try {
    for (const sheet of node.ownerDocument.styleSheets) {
      if (--remaining < 0) return false;
      for (const rule of sheet.cssRules) {
        if (--remaining < 0 || "styleSheet" in rule) return false;
        if ("cssRules" in rule && (rule as CSSGroupingRule).cssRules.length) return false;
        if ("style" in rule) {
          const { style, selectorText } = rule as CSSStyleRule;
          if (important(style) && (!selectorText || node.matches(selectorText))) return false;
        }
      }
    }
  } catch {
    return false;
  }
  return true;
}

// Only the JS host can keep a live object reference and inspect the active
// animations in insertion order. Rust composes the primitive samples.
function installComputedOpacity(target: typeof window, effects: Effects, limit: number) {
  function opacity(node: Element) {
    if (!effects.size || effects.size > limit) return;
    let sample = -1;
    for (const [animation, element] of effects) {
      if (element !== node) continue;
      const track = tracks.get(animation);
      sample = track
        ? rules.dui_opacity(putNumbers(track), animation.currentTime ?? NaN, sample)
        : NaN;
    }
    return sample >= 0 && priorityKnown(node) ? String(sample) : undefined;
  }
  const read = target.getComputedStyle;
  const get = target.CSSStyleDeclaration.prototype.getPropertyValue;
  target.getComputedStyle = function getComputedStyle(node, pseudo = undefined) {
    const style = read.call(this, node, pseudo);
    if (pseudo || !node?.ownerDocument) return style;
    Object.defineProperties(style, {
      opacity: {
        configurable: true,
        get(this: CSSStyleDeclaration) {
          return opacity(node) ?? get.call(this, "opacity");
        },
        set(this: CSSStyleDeclaration, value: string) {
          this.setProperty("opacity", value);
        },
      },
      getPropertyValue: {
        configurable: true,
        writable: true,
        value(this: CSSStyleDeclaration, name: string) {
          if (this === style && typeof name === "string" && name.toLowerCase() === "opacity") {
            return opacity(node) ?? get.call(this, name);
          }
          return get.call(this, name);
        },
      },
    });
    return style;
  };
}

// Coercion and accessors may reenter the worker. Take a snapshot of each
// Wasm result before invoking another getter in the page.
type Values = Frame["values"];
type Raw = { offset?: unknown; easing?: unknown; composite?: unknown; values: Values };
type Input = Record<string, unknown>;

function invalid(message: string): never {
  throw new window.TypeError(message);
}

function inputs(values: number[]) {
  const address = rules.dui_effect_inputs(values.length);
  if (!address) throw new RangeError("Keyframe buffer unavailable");
  new Float64Array(rules.memory.buffer, address, values.length).set(values);
}

function numbers(length: number) {
  if (length < 0) throw new RangeError("Keyframe plan unavailable");
  const address = rules.dui_effect_values();
  return new Float64Array(rules.memory.buffer, address, length).slice();
}

function members(object: Input): Values {
  const values: Values = [];
  for (const name of Object.keys(object)) {
    putUnits(name);
    const size = rules.dui_effect_property();
    if (size >= 0) values.push([readUnits(rules.dui_effect_text(), size), object[name]]);
  }
  return values;
}

function listed(input: Iterable<Input | null>): Raw[] {
  return [...input].map((entry) => {
    const { offset, easing, composite } = entry ?? {};
    return { offset, easing, composite, values: members(entry ?? {}) };
  });
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [value];
}

function indexed(object: Input): Raw[] {
  // A getter in a later column can change an earlier one. Snapshot all
  // entries in declaration order before applying the offset order.
  const columns = members(object).map(([name, raw]) => ({
    name,
    values: list(raw).map((value) => ({ value })),
  }));
  inputs(columns.map((column) => column.values.length));
  const plan = numbers(rules.dui_effect_plan());
  const frames: Raw[] = [];
  for (let i = 0; i < plan.length; i += 3) {
    const offset = plan[i];
    const column = columns[plan[i + 1]];
    const { value } = column.values[plan[i + 2]];
    if (frames.at(-1)?.offset !== offset) frames.push({ offset, values: [] });
    frames[frames.length - 1].values.push([column.name, value]);
  }
  const given = object.offset == null ? [] : list(object.offset);
  const [easings, composites] = [object.easing, object.composite].map((value) =>
    value == null ? [] : list(value),
  );
  for (const [index, frame] of frames.entries()) {
    const offset = rules.dui_effect_slot(index, given.length, false);
    if (offset >= 0) frame.offset = given[offset];
    const easing = rules.dui_effect_slot(index, easings.length, true);
    if (easing >= 0) frame.easing = easings[easing];
    const composite = rules.dui_effect_slot(index, composites.length, true);
    if (composite >= 0) frame.composite = composites[composite];
  }
  return frames;
}

function composition(value: unknown, frame: boolean): string {
  const choices: readonly unknown[] = spec.composites;
  const selected = choices.indexOf(value);
  if (!rules.dui_effect_composite(selected, frame)) invalid("Invalid composite operation");
  return spec.composites[selected];
}

function framesOf(input: unknown): Frame[] {
  if (input == null) return [];
  if (typeof input !== "object") invalid("Keyframes must be an object");
  const stream = input as Iterable<Input | null>;
  const frames =
    typeof stream[Symbol.iterator] === "function" ? listed(stream) : indexed(input as Input);
  let last = 0;
  const offsets = frames.map((frame) => {
    let offset = NaN;
    if (frame.offset != null) {
      offset = Number(frame.offset);
      if (!rules.dui_effect_offset(last, offset))
        invalid("Keyframe offsets must ascend from 0 to 1");
      last = offset;
    }
    if (frame.composite !== undefined) composition(frame.composite, true);
    return offset;
  });
  inputs(offsets);
  rules.dui_effect_spread();
  const resolved = numbers(offsets.length);
  return frames.map((frame, i) => ({
    offset: resolved[i],
    values: frame.values,
    easing: frame.easing,
    composite: frame.composite as string | undefined,
  }));
}

function ruleOf(name: string, frames: Frame[]) {
  if (!frames.length) return undefined;
  const fields: number[] = [];
  const pieces: string[] = [];
  function text(value: string) {
    fields.push(value.length);
    pieces.push(value);
  }
  text(name);
  for (const { offset, values, easing = "linear", composite } of frames) {
    fields.push(offset, values.length);
    for (const [key, value] of values) {
      text(key);
      text(String(value).trim());
    }
    text(String(easing));
    text(composite ?? "");
  }
  putUnits(pieces.join(""));
  inputs(fields);
  const length = rules.dui_effect_rule();
  if (length < 0) invalid("Invalid keyframe record");
  return readUnits(rules.dui_effect_text(), length);
}

function timingOf(options: Input) {
  const {
    delay = 0,
    endDelay = 0,
    duration = "auto",
    iterations = 1,
    iterationStart = 0,
    direction = "normal",
    fill = "auto",
    easing = "linear",
    composite = "replace",
  } = options;
  const directions: readonly unknown[] = spec.directions;
  const playback = directions.indexOf(direction);
  if (playback < 0) invalid("Invalid playback direction");
  const operation = composition(composite, false);
  return {
    easing: String(easing),
    composition: operation,
    timing: {
      delayMs: Number(delay),
      endDelayMs: Number(endDelay),
      durationMs: duration === "auto" ? 0 : Number(duration),
      iterations: Number(iterations) === Infinity ? ("infinite" as const) : Number(iterations),
      iterationStart: Number(iterationStart),
      direction: spec.modelDirections[playback],
      fill: fill === "auto" ? "none" : (fill as string),
    },
  };
}

// Event listeners, promises and targets must stay in the page's realm.
const op = spec.operations;
const token = Symbol();
const taskKind = "script-animation";
const active = new Map<ScriptAnimation, Element>();
type Effect = ReturnType<typeof timingOf> & { name: string; rule?: string };
const recorded = new Map<
  ScriptAnimation,
  { target: Element; effect: Effect & { startMs: number } }
>();

export let scriptAnimationCount = 0;
export const scriptEffects = () => Array.from(recorded.values(), (entry) => entry.effect);

export function scriptEffectNames(node: Element) {
  if (capturingReadTime || !recorded.size) return undefined;
  const names = [];
  for (const { target, effect } of recorded.values()) {
    if (target === node) names.push(effect.name);
  }
  return names.length ? names : undefined;
}

export function allowAnimationsAgain() {
  rules.dui_animation_reset();
}

class ScriptAnimation extends window.EventTarget {
  #task?: number;
  #phase = op.RUNNING;
  #completion?: PromiseWithResolvers<ScriptAnimation>;
  #start = virtualNow();
  #end: number;
  #retention: number;
  id: string;
  onfinish: ((event: Event) => void) | null = null;
  oncancel: ((event: Event) => void) | null = null;

  constructor(
    key: symbol,
    target: Element,
    end: number,
    id: string,
    retention: number,
    effect: Effect,
  ) {
    super();
    if (key !== token) invalid("Illegal constructor");
    this.id = id;
    this.#end = end;
    this.#retention = retention;
    active.set(this, target);
    if (effect.rule && target.ownerDocument === window.document) {
      recorded.set(this, { target, effect: { ...effect, startMs: virtualNow() } });
    }
    if (Number.isFinite(end))
      this.#task = enqueueVirtualTask(() => this.#advance(op.ELAPSED), {
        delay: end,
        kind: taskKind,
      });
  }
  get playState() {
    return spec.states[this.#phase];
  }
  get playbackRate() {
    return 1;
  }
  get currentTime() {
    const time = rules.dui_animation_time(this.#phase, virtualNow(), this.#start, this.#end);
    return Number.isNaN(time) ? null : time;
  }
  get finished() {
    if (!this.#completion) {
      this.#completion = window.Promise.withResolvers<ScriptAnimation>();
      if (this.#phase === op.FINISHED) this.#completion.resolve(this);
    }
    return this.#completion.promise;
  }

  #advance(action: number) {
    const outcome = rules.dui_animation_step(this.#phase, action, this.#retention, this.#end);
    if (outcome === op.IGNORE) return;
    if (outcome === op.NO_END)
      throw new window.DOMException("An endless effect has no end", "InvalidStateError");
    if (action === op.FINISH) {
      const entry = recorded.get(this);
      // Earlier snapshots may still reference the original object.
      if (entry) entry.effect = { ...entry.effect, startMs: virtualNow() - this.#end };
    }
    if (this.#task !== undefined) cancelVirtualTask(this.#task, [taskKind]);
    if (outcome !== op.RETAIN) active.delete(this);
    if (outcome === op.DISCARD) {
      recorded.delete(this);
      this.#phase = op.IDLE;
      this.#completion?.reject(new window.DOMException("Animation cancelled", "AbortError"));
      this.#completion = undefined;
    } else {
      this.#phase = op.FINISHED;
      this.#completion?.resolve(this);
    }
    const type = outcome === op.DISCARD ? "cancel" : "finish";
    enqueueVirtualTask(
      () => {
        const event = new window.Event(type);
        this.dispatchEvent(event);
        // A page listener can replace this property with an accessor. Keep
        // the check and the method invocation as separate live reads.
        const member = type === "cancel" ? "oncancel" : "onfinish";
        if (typeof this[member] === "function") this[member](event);
      },
      { kind: taskKind },
    );
  }
  finish() {
    this.#advance(op.FINISH);
  }
  cancel() {
    this.#advance(op.CANCEL);
  }
}

export function installScriptAnimations(page = window) {
  nameInterface(ScriptAnimation, "Animation");
  installComputedOpacity(page, active, spec.limit);
  Object.defineProperty(page.Element.prototype, "animate", {
    configurable: true,
    writable: true,
    value: function animate(
      this: Element,
      keyframes: unknown,
      options: Record<string, unknown> | number | null = {},
    ) {
      if (!ElementIDL.is(this)) invalid("Illegal invocation");
      const timing: Record<string, unknown> =
        typeof options === "number" ? { duration: options } : (options ?? {});
      const duration = timing.duration === "auto" ? 0 : Number(timing.duration ?? 0);
      const end = rules.dui_animation_end(
        duration,
        Number(timing.iterations ?? 1),
        Number(timing.delay ?? 0),
        Number(timing.endDelay ?? 0),
      );
      if (end < 0) invalid("Invalid animation duration or iteration count");
      const fills: readonly unknown[] = spec.fills;
      const retention = rules.dui_animation_retention(end, fills.indexOf(timing.fill ?? "auto"));
      if (
        retention === op.UNSUPPORTED ||
        timing.timeline !== undefined ||
        timing.pseudoElement != null ||
        !rules.dui_animation_allowed()
      ) {
        throw new window.DOMException(
          "Unsupported script animation timing or budget",
          "NotSupportedError",
        );
      }
      const name = "dui-script-" + scriptAnimationCount;
      const frames = framesOf(keyframes);
      const effect = { name, ...timingOf(timing), rule: ruleOf(name, frames) };
      scriptAnimationCount = rules.dui_animation_started();
      const animation = new ScriptAnimation(
        token,
        this,
        end,
        String(timing.id ?? ""),
        retention,
        effect,
      );
      recordOpacity(animation, frames, effect);
      return animation;
    },
  });
  for (const prototype of [page.Element.prototype, page.Document.prototype]) {
    Object.defineProperty(prototype, "getAnimations", {
      configurable: true,
      writable: true,
      value: function getAnimations(this: Node, options?: GetAnimationsOptions) {
        const result = [];
        for (const [animation, target] of active) {
          if (target === this || ((isDocument(this) || options?.subtree) && this.contains(target)))
            result.push(animation);
        }
        return result;
      },
    });
  }
}
