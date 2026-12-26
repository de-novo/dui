// The layer's coordinates and optional rotation along its path.
import { motion } from "./motion-table.mjs";

export const alongPath = ({ segments, times, paced, rotationMode }) =>
  motion({ solve: "layer" }, { segments, times, paced: !!paced, rotationMode: rotationMode == null ? undefined : String(rotationMode) });
