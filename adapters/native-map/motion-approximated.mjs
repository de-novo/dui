import { motion } from "./motion-table.mjs";

// Shared with the window transition proofs.
export const approximated = (value, near) => motion("approximate", { value, near });
