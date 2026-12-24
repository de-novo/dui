// A button for a permission. It shows a lock and the word for what a press does: to give the
// permission back while the user has it, and to ask for it otherwise.
import { mark } from "./shared.mjs";

const LOCK = "variant:lock";
const HELD = [LOCK, "has:held"];
const ASKED = [LOCK, "!has:held"];

/// Both words lie on one another, so the button is as wide as the longer one.
const word = (name, fallback, others) => ({
  name,
  style: { whiteSpace: "nowrap" },
  when: [{ if: others, style: { height: 0, overflow: "hidden" } }],
  slot: name,
  text: fallback,
});

/// `entry`, a button, with the parts of its variant `lock` in front.
export function withLock(facts, entry, id = "button-lock-held") {
  const [image, label] = [facts.node(id, "image"), facts.label(id).frame];
  const { root } = entry;
  const words = {
    name: "words",
    only: [LOCK],
    style: { direction: "column" },
    parts: [word("lock", "Lock", ASKED), word("unlock", "Unlock", HELD)],
  };
  return {
    ...entry,
    root: {
      ...root,
      when: [
        ...root.when,
        {
          if: [LOCK],
          style: {
            gap: label.x - image.x - image.width,
            paddingX: image.x - (root.style.border ?? 0),
          },
        },
      ],
      parts: [
        { ...mark("locked", "locked"), only: HELD },
        { ...mark("unlocked", "unlocked"), only: ASKED },
        words,
        ...root.parts,
      ],
    },
  };
}
