// CSS animations with an end listener. Only the live handles and CSSOM reads
// stay here. The worker rules pair the lists and decide which deadlines exist.
import { animationStyle } from "../style/window-facts/computed-styles.mts";
import { window } from "../host/sandbox.mjs";
import { hostObserver } from "../host/observers.mts";
import { isElement } from "../host/node-type.mts";
import { putUnits, rules } from "../worker-rules.mts";
import { enqueueVirtualTask, removeTask } from "./timer-arguments.mts";

const watching = new WeakSet<Element>();

export function watchAnimation(target: EventTarget) {
  if (!isElement(target) || watching.has(target)) return;
  watching.add(target);
  const node = target;
  let previous: string | undefined;
  const pending = new Set<number>();
  function update() {
    let next;
    try {
      if (node.isConnected) next = animationStyle(window, node);
    } catch {
      // An unavailable computed value cannot establish an animation.
    }
    if (previous === next) return;
    previous = next;
    for (const id of pending) removeTask(id);
    pending.clear();
    if (!next) return;
    const names = next.split("\0", 1)[0].split(",");
    putUnits(next);
    const length = rules.dui_css_animation_ends();
    const entries = new Float64Array(rules.memory.buffer, rules.dui_numbers(), length).slice();
    for (let i = 0; i < length; i += 3) {
      const animationName = names[entries[i]].trim();
      const elapsedTime = entries[i + 2];
      const id = enqueueVirtualTask(
        () => {
          pending.delete(id);
          update();
          if (previous !== next) return;
          node.dispatchEvent(
            new window.AnimationEvent("animationend", {
              animationName,
              elapsedTime,
              bubbles: true,
              composed: true,
            }),
          );
        },
        { delay: entries[i + 1] },
      );
      if (id) pending.add(id);
    }
  }
  const observer = hostObserver(window, update);
  observer.observe(node, { attributes: true });
  queueMicrotask(update);
}
