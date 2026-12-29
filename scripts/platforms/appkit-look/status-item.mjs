// The button of a status item in the menu bar: a picture, a text or both, on no fill of its own.
import { text } from "../../../target/look-tools/look-facts.cjs";

export function statusItem(facts) {
  const frame = facts.frame("status-item");
  const title = facts.case("status-item").parts.labels[0].frame;
  const [{ imageRect }, both] = [facts.cell("status-item-both"), facts.case("status-item-both").parts.labels[0].frame];
  // How much of a black picture is left on a white window.
  const shade = Number.parseInt(facts.probe("status-item-black-picture-disabled", "picture", "light").slice(1, 3), 16);
  const opacity = Math.round(100 * (1 - shade / 255)) / 100;
  return {
    source: "statusItem",
    open: [{ if: ["pressed"], what: "The menu bar draws what stands behind the button while its menu is open, and no public API draws the menu bar" }],
    root: {
      name: "item",
      style: { height: frame.height, alignItems: "center", justifyContent: "center", paddingX: title.x, color: "$label", fontSize: facts.cell("status-item").font.pointSize },
      when: [
        { if: ["!slot:label"], style: { paddingX: facts.cell("status-item-picture").imageRect.x } },
        { if: ["slot:icon", "slot:label"], style: { paddingX: imageRect.x, gap: both.x - imageRect.x - imageRect.width } },
        { if: ["slot:content"], style: { paddingX: 0 } },
        { if: ["disabled"], style: { color: "$tertiaryLabel" } },
      ],
      parts: [{ name: "icon", slot: "icon", only: ["!slot:content"], when: [{ if: ["disabled"], style: { opacity } }] }, { ...text("label", "label"), only: ["!slot:content"], style: { whiteSpace: "nowrap", alignSelf: "start", marginTop: title.y } }, { name: "view", slot: "content" }],
    },
  };
}
