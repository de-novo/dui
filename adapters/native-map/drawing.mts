// Node callers of the Rust drawing converters. The remaining platform
// readers supply resolved brushes and drawables and own the control state.
import { readers } from "./inputs.mts";
import { call } from "./rust.mts";

const reader =
  (drawing: string) =>
  (...value: unknown[]) =>
    call({ drawing, value }) ?? undefined;
export const pathOutline = reader("pathOutline");
export const subpaths = reader("subpaths");
export const flattenSegments = reader("flattenSegments");
export const pointAt = reader("pointAt");
export const meshView = reader("meshView");
export const particles = reader("particles");

type Animation = { geometry?: object; tracks?: unknown[] };
export const withFadeCuts = (platform: string, items: Animation[]): Animation[] =>
  readers("fades", platform, items);
type Result = { index: number; input: string; style?: { property: string; value: unknown } };
export const withLayers = (items: Result[], pass?: string): Result[] =>
  readers("layers", items, pass);

type Control = { slots: Record<string, unknown>; numbers: Record<string, number> };
const update =
  (action: string) =>
  (found: Control, value: unknown, context: { rule: object }): false | undefined =>
    readers("partImage", action, found, value, context);
export const partImageActions = {
  across: update("across"),
  byState: update("byState"),
  pictureWidth: update("pictureWidth"),
};
export const notchRules = (Missing: new (message: string) => Error) => ({
  notchedBar: (context: object) =>
    readers("notch", context, (message: string) => {
      throw new Missing(message);
    }),
});
