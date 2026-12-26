// SwiftUI targets and resize anchors. Only coordinates, never the target
// widget, the timing object or the gesture callback, cross the boundary.
import { isRecord, motion } from "./motion-table.mjs";

function point(value) {
  if (!isRecord(value)) return value;
  return { x: value.x ?? value.arguments?.x, y: value.y ?? value.arguments?.y };
}

export function scrollToMotion(fact, timing) {
  const { platform, axis, offset, viewport, content, target, becomes, holds, arguments: given = {}, trigger } = fact;
  const plan = motion({ scroll: "move" }, {
    platform, axis, offset, viewport, content, becomes, holds: point(holds),
    target: target ? { start: target.start, size: target.size } : undefined,
    anchor: point(given.scrollTargetAnchor ?? undefined),
    behavior: given.scrollContentOffsetAdjustmentBehavior,
  });
  if (trigger !== undefined) plan.trigger = trigger;
  if (timing !== undefined) plan.timing = timing;
  return [plan];
}
