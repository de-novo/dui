// The Rust plan names a phase for each frame. A phase can hold an opaque
// SDK value, including one shared between the entry and exit frames.
import { motion } from "./motion-table.mjs";

export function scrolled({ platform, configuration, size, viewport, axis, values }) {
  const plan = motion({ scroll: "transition" }, { platform, configuration, size, viewport, axis });
  plan.frames = plan.frames.map(({ phase, offset, ...rest }) => ({ offset, value: values[phase], ...rest }));
  return plan;
}
