// Pass only the duration tree. The element itself can own source handles.
import { motion } from "./motion-table.mjs";

function durations({ type, arguments: given, children }) {
  return { type, arguments: { duration: given?.duration }, children: children?.map(durations) };
}

export function layoutDelay(platform, controller, place, animation) {
  return motion({ assemble: "delay" }, { platform, controller, place, animation: durations(animation) });
}
