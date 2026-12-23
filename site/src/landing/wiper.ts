// Turns pointer movement into wiping strokes. When nobody touches the page, it slowly wipes on
// its own so the words behind the smoke hint at themselves.
import type { Stroke } from "./smoke.ts";
import { clamp01 } from "./timeline.ts";

const IDLE_AFTER_MS = 2600;
const IDLE_WIPE = 0.075;
const MAX_WIPE = 0.34;
const MAX_SPEED = 2.2;
const PUSH_STRENGTH = 0.32;

/** `startDelay` is how many seconds the smoke stays closed at first. */
export function createWiper(surface: HTMLElement, startDelay: number, signal: AbortSignal) {
  const target: Stroke["pointer"] = [0.5, 0.6];
  let position: Stroke["pointer"] = [0.5, 0.6];
  let lastMove = -Infinity;

  function follow({ clientX, clientY }: PointerEvent) {
    const box = surface.getBoundingClientRect();
    target[0] = (clientX - box.left) / box.width;
    target[1] = 1 - (clientY - box.top) / box.height;
    lastMove = performance.now();
  }
  addEventListener("pointermove", follow, { signal });
  addEventListener("pointerdown", follow, { signal });

  /** The stroke of this frame. `seconds` is the time since the story started. */
  function next(now: number, seconds: number, dt: number, aspect: number): Stroke {
    const idle = now - lastMove > IDLE_AFTER_MS;
    const waiting = idle && seconds < startDelay;
    if (idle && !waiting) {
      target[0] = 0.5 + 0.34 * Math.sin(seconds * 0.3 + 0.6);
      target[1] = 0.63 + 0.17 * Math.sin(seconds * 0.47);
    }
    const share = 1 - Math.exp(-dt * (idle ? 1.4 : 14));
    const lastPointer = position;
    position = [
      lastPointer[0] + (target[0] - lastPointer[0]) * share,
      lastPointer[1] + (target[1] - lastPointer[1]) * share,
    ];

    const velocityX = ((position[0] - lastPointer[0]) * aspect) / dt;
    const velocityY = (position[1] - lastPointer[1]) / dt;
    const speed = Math.hypot(velocityX, velocityY);
    const scale = clamp01(MAX_SPEED / (speed || 1)) * PUSH_STRENGTH;
    const activeWipe = Math.min(MAX_WIPE, 0.05 + speed * 0.4);
    return {
      pointer: position,
      lastPointer,
      push: [velocityX * scale, velocityY * scale],
      wipe: waiting ? 0 : idle ? IDLE_WIPE : activeWipe,
    };
  }

  return { next };
}
