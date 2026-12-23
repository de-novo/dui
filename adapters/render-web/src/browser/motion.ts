import {
  Json,
  LENGTH_PROPERTIES,
  MotionRecord,
  RenderInput,
  RenderScope,
  scalarCss,
} from "./values.js";
import { conditionActive } from "./expressions.js";
import { transformCss } from "./transforms-clips.js";

export function easingCss(easing: Json): string {
  if (easing.kind === "cubicBezier") return `cubic-bezier(${easing.points.join(",")})`;
  return String(easing.kind);
}

export function motionCssValue(
  property: string,
  value: Json,
  input: Required<RenderInput>,
): [string, string] | undefined {
  if (property === "transform") {
    const css = transformCss(value, input);
    return css ? ["transform", css] : undefined;
  }
  if (["background", "borderColor", "color", "dotColor", "shadowColor"].includes(property)) {
    const css = scalarCss(value, input);
    const cssProperty = property === "background" ? "backgroundColor" : property;
    return css ? [cssProperty, css] : undefined;
  }
  if (["opacity", "grow", "shrink", "order", "fontWeight", "zIndex"].includes(property)) {
    const cssProperty =
      property === "grow"
        ? "flexGrow"
        : property === "shrink"
          ? "flexShrink"
          : property === "zIndex"
            ? "zIndex"
            : property;
    const css = scalarCss(value, input);
    return css ? [cssProperty, css] : undefined;
  }
  if (LENGTH_PROPERTIES.has(property)) {
    const css = scalarCss(value, input);
    if (!css) return undefined;
    const camel = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
    return [camel.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase()), css];
  }
  const keyword = scalarCss(value, input);
  return keyword ? [property, keyword] : undefined;
}

export function createMotion(
  motion: Json,
  element: HTMLElement,
  scope: RenderScope,
  update: () => void,
): MotionRecord | undefined {
  const from = motionCssValue(motion.property, motion.from, scope.input);
  const to = motionCssValue(motion.property, motion.to, scope.input);
  if (!from || !to) return undefined;
  const animation = element.animate([{ [from[0]]: from[1] }, { [to[0]]: to[1] }], {
    duration: Number(motion.durationMs ?? 0),
    delay: Number(motion.delayMs ?? 0),
    easing: easingCss(motion.easing),
    iterations: Number(motion.iterations ?? 1),
    fill: "both",
  });
  animation.pause();
  const record: MotionRecord = {
    motion,
    element,
    animation,
    started: false,
    scope,
  };
  const start = () => {
    if (!record.started) {
      record.started = true;
      animation.play();
    }
  };
  const trigger = motion.trigger;
  if (trigger.kind === "gesture") {
    element.addEventListener("pointerdown", start);
    element.addEventListener("mousedown", start);
  } else if (trigger.kind === "scroll") {
    const onScroll = (event: Event) => {
      if (
        event.target === element ||
        event.target === document ||
        element.contains(event.target as Node)
      )
        start();
    };
    document.addEventListener("scroll", onScroll, true);
    element.addEventListener("scroll", start);
  } else if (trigger.kind === "presence") {
    if (
      trigger.phase === "enter" ||
      (trigger.phase === "exit" && scope.input.presence === "exit")
    ) {
      queueMicrotask(start);
    }
  } else if (trigger.kind === "state") {
    const check = () => {
      if (conditionActive(trigger.condition, element, scope)) start();
    };
    const originalUpdate = update;
    void originalUpdate;
    queueMicrotask(check);
    recordStartedStateUpdater(record, check);
  }
  return record;
}

export const stateMotionUpdaters = new WeakMap<MotionRecord, () => void>();
export function recordStartedStateUpdater(record: MotionRecord, update: () => void): void {
  stateMotionUpdaters.set(record, update);
}
