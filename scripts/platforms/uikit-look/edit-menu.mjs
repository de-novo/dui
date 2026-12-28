// The menu that iOS 26 opens over a text or a selection, from the pictures of a simulated iPhone.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { apart } from "./shared.mjs";
import { floats, rim } from "./sheets.mjs";

/// The room around the words in the menu of a text: before and after each, more of it at both ends, and
/// what lifts them over the middle.
const WORDS = { size: 15, before: 15, after: 16, ends: 5, under: 1.33 };

/// The menu that opens over a text or a selection (UIEditMenuInteraction): words between thin lines.
export function editMenu(facts) {
  const id = "edit-menu";
  const { height } = facts.frame(id);
  const line = facts.probe(id, "line");
  return {
    source: "editMenu",
    open: [
      { what: "What shines through the glass; it is drawn as over a plain page" },
      { what: "A menu with more words than the screen is wide, which shows them page by page behind an arrow" },
    ],
    root: {
      name: "bar",
      source: "measured",
      style: {
        alignItems: "center", height, borderRadius: height / 2, paddingStart: WORDS.ends, paddingEnd: round(WORDS.ends + WORDS.before - WORDS.after), background: facts.color("editMenuSurface", id, "surface"),
        color: apart(facts, "editMenuInk", id, "words.label", "color"), boxShadow: `${rim(facts, "editMenuRim", id)}, ${floats("18")}`,
      },
      parts: [
        {
          name: "item",
          style: { alignItems: "center", height },
          repeat: "slot:content",
          parts: [
            { name: "line", only: ["!first"], style: { width: line.width, height: line.height, background: facts.color("editMenuLine", id, "line", "color") } },
            { name: "word", style: { alignItems: "center", paddingStart: WORDS.before, paddingEnd: WORDS.after, paddingBottom: WORDS.under, fontSize: WORDS.size, whiteSpace: "nowrap" }, slot: "item" },
          ],
        },
      ],
    },
  };
}
