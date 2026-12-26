import { resolve } from "./style-resolution.mjs";

// Plans refer to host positions. The original nodes, callbacks and source locations
// stay with the reader that supplied them.
export const plan = (control, value) => resolve({ control }, value);
