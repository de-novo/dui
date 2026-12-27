// Keep page objects and CSSOM identity in the host. The WebAssembly module
// owns the CSS grammar, eligibility, timing and replacement calculations.
import { putNumbers, putText, rules } from "../worker-rules.mts";

interface Frame {
  offset: number;
  easing?: string;
  composite?: string;
  values: [string, unknown][];
}

interface Effect {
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
const easings = ["linear"];

function primitive(value: unknown) {
  if (typeof value === "string") return rules.dui_parse(putText(value));
  return typeof value === "number" && Number.isFinite(value) ? value : NaN;
}

interface LiveAnimation {
  currentTime: number;
}

const tracks = new WeakMap<LiveAnimation, Float64Array>();

export function recordOpacity(animation: LiveAnimation, frames: Frame[], effect: Effect) {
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
export function installComputedOpacity(target: typeof window, effects: Effects, limit: number) {
  function opacity(node: Element) {
    if (!effects.size || effects.size > limit) return;
    let sample = -1;
    for (const [animation, element] of effects) {
      if (element !== node) continue;
      const track = tracks.get(animation);
      sample = track ? rules.dui_opacity(putNumbers(track), animation.currentTime, sample) : NaN;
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
