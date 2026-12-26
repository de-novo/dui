// The media features that the state of this execution selects.
import { state } from "../../host/artifacts.mjs";
import type { SelectedMedia } from "./media-answers.mts";

// A direct worker invocation has only the old, possibly partial keyword map.
// Keep that input compatible without re-evaluating the host's answers.
function standalone(): SelectedMedia {
  const { media } = state;
  const hover = media?.hover ?? "hover";
  const pointer = media?.pointer ?? "fine";
  const answer = (keyword: string) => ({
    keyword,
    bare: keyword !== "none" && keyword !== "no-preference",
  });
  return {
    "prefers-color-scheme": answer(media?.["prefers-color-scheme"] === "dark" ? "dark" : "light"),
    "forced-colors": answer(media?.["forced-colors"] ?? "none"),
    "prefers-contrast": answer(media?.["prefers-contrast"] ?? "no-preference"),
    "prefers-reduced-motion": answer(media?.["prefers-reduced-motion"] ?? "no-preference"),
    hover: answer(hover),
    pointer: answer(pointer),
    "any-hover": answer(hover),
    "any-pointer": answer(pointer),
  };
}

// Keep the fixed answers private even if a bootstrap later changes its copy of state.media.
export const selectedMedia: SelectedMedia = Object.hasOwn(state, "_duiMediaAnswers")
  ? ((state._duiMediaAnswers ?? {}) as SelectedMedia)
  : standalone();
delete state._duiMediaAnswers;
export const preferredColorScheme =
  selectedMedia["prefers-color-scheme"]?.keyword === "dark" ? "dark" : "light";
