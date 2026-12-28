// The empty state of UIContentUnavailableView: its parts stacked in the middle of the view. The
// spaces are those between the frames UIKit gives the picture, the texts and the buttons.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { label, text, type } from "./shared.mjs";

const end = ({ y, height }) => y + height;

export function emptyState(facts) {
  const [title, message] = ["Nothing", "Try again"].map((words) => label(facts, "empty-state", words));
  const [retry, close] = ["Retry", "Close"].map((words) => label(facts, "empty-state.actions", words));
  const above = label(facts, "empty-state.actions", "Try again");
  const [picture] = facts.case("empty-state").parts.pictures;
  const [ring] = facts.case("empty-state.loading").parts.pictures;
  const waiting = label(facts, "empty-state.loading", "Loading…");
  // The buttons are plain ones of the medium size: the title and the insets around it. UIKit
  // does not count the inset under the last title when it centers the whole.
  const { height: button } = facts.frame("button.plain-medium");
  const inset = (button - retry.frame.height) / 2;
  return {
    source: "empty",
    open: [
      { if: ["slot:icon"], what: "A symbol without a size of its own is as large as UIKit's preferred symbol configuration says; the app's picture keeps its size" },
    ],
    root: {
      name: "view",
      source: "measured",
      style: { direction: "column", alignItems: "center", justifyContent: "center", width: "fill", height: "fill", textAlign: "center" },
      parts: [
        { name: "icon", style: { marginBottom: round(title.frame.y - end(picture)), color: facts.color("emptyIcon", "empty-state", "icon") }, slot: "icon" },
        {
          name: "ring",
          only: ["variant:loading"],
          style: { marginBottom: round(waiting.frame.y - end(ring)) },
          use: { kind: "progress-ring", size: "loading" },
        },
        text("label", "label", { ...type(facts, "emptyTitle", title), lineHeight: title.frame.height }),
        text("content", "content", { ...type(facts, "emptyTitle", title), lineHeight: title.frame.height }),
        { name: "supporting-text", style: { marginTop: round(message.frame.y - end(title.frame)), ...type(facts, "emptyText", message), lineHeight: message.frame.height }, slot: "supporting-text", when: [{ if: ["variant:loading"], style: { marginTop: 0 } }] },
        {
          name: "actions",
          only: ["slot:actions"],
          style: { direction: "column", alignItems: "center", marginTop: round(retry.frame.y - inset - end(above.frame)), marginBottom: -inset, gap: round(close.frame.y - retry.frame.y - button) },
          slot: "actions",
        },
      ],
    },
  };
}
