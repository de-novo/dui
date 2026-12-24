// The style engine answers with the window and the media of this execution.
import { preferColorScheme } from "./color-schemes.mts";
import { sizeStylesByWindow } from "./computed-styles.mts";
import { answerMediaLists } from "./media-answers.mts";
import { preferredColorScheme, selectedMedia } from "./selected-media.mts";

/** Runs before the document exists: its style sheets hold media lists. */
export function fixStyleFacts() {
  answerMediaLists(selectedMedia);
  preferColorScheme(preferredColorScheme);
  sizeStylesByWindow();
}
