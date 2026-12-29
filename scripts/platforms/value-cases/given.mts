// Preserve object identity between SDK inputs and the model comparison.
import { project } from "../../../adapters/native-map/rust.mts";
export const colors = project("case_colors");
export const { BLUE, RED, GREEN, GREY, WHITE } = colors;
export const dp = (value: unknown) => project("case_dp", value);
export const rect = (x: unknown, y: unknown, width: unknown, height: unknown) =>
  project("case_rect", x, y, width, height);
export const view = (type: string, frame: unknown[], facts: unknown[] = [], more: object = {}) =>
  project("case_view", type, [...frame], facts, more);
export const layer = (type: string, frame: unknown[], facts: unknown[] = [], more: object = {}) =>
  project("case_layer", type, [...frame], facts, more);
export const matrix = (args: object) => project("case_matrix", args);
