// The media features that the state of this execution selects.
import { state } from "../../host/artifacts.mjs";
import type { SelectedMedia } from "./media-answers.mts";

export const preferredColorScheme =
  state.media?.["prefers-color-scheme"] === "dark" ? "dark" : "light";
const hover = state.media?.hover ?? "hover";
const pointer = state.media?.pointer ?? "fine";

// Standalone probes use the same baseline as MediaEnvironment::default.
export const selectedMedia: SelectedMedia = {
  "prefers-color-scheme": preferredColorScheme,
  "forced-colors": state.media?.["forced-colors"] ?? "none",
  "prefers-contrast": state.media?.["prefers-contrast"] ?? "no-preference",
  "prefers-reduced-motion": state.media?.["prefers-reduced-motion"] ?? "no-preference",
  hover,
  pointer,
  // One pointing device: what it can do is what any of them can do.
  "any-hover": hover,
  "any-pointer": pointer,
};
