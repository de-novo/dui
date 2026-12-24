// A button whose configuration has a ground of the application (`has:own-ground`). The ground stands
// in the box of the button; what the style and its states make of it lies over it as a color that is
// as thick as the pictures of a red ground show.
import { opacity, seen } from "./shared.mjs";
import type { Condition, Facts, Part, Scheme } from "./look-types.mts";

const OWN = "has:own-ground";
const STYLES = ["gray", "tinted", "filled", "bordered", "bordered-prominent"];
const STATES = ["", "disabled", "pressed"];

const caseOf = (style: string, state: string) => [`button.${style}.ground-medium`, state].filter(Boolean).join("-");
const nameOf = (style: string, state: string, last: string) => [style, state, last].filter(Boolean).join("-").replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase());
const conditions = (style: string, state: string) => [`variant:${style}`, OWN, ...(state ? [state] : [])];
const wordsOf = (facts: Facts, style: string, state: string, scheme: Scheme): string => seen(facts, caseOf(style, state), "title", scheme).color;
const byte = (share: number) => Math.round(255 * share).toString(16).padStart(2, "0");
/// Whether a color has nothing of the red ground.
const isGray = (color: string) => Math.abs(Number.parseInt(color.slice(1, 3), 16) - Number.parseInt(color.slice(3, 5), 16)) < 8;

/// The color over the ground, or nothing where the whole ground shows. A pale style and a disabled
/// button let the window through; a touched ground turns white in both schemes.
function washOf(facts: Facts, style: string, state: string, scheme: Scheme): string {
  const color: string = seen(facts, caseOf(style, state), "fill", scheme);
  if (isGray(color)) return color;
  const under = state === "pressed" && style !== "tinted" ? "#ffffff" : facts.system.window[scheme];
  return `${under}${byte(1 - opacity(facts.case(caseOf(style, state)).given.background, color, under))}`;
}

/// The part that lies over the ground, under the words.
export function groundWash(facts: Facts): Part {
  const when = STYLES.flatMap((style) =>
    STATES.flatMap((state) => {
      const [light, dark] = [washOf(facts, style, state, "light"), washOf(facts, style, state, "dark")];
      if ([light, dark].every((color) => color.length === 9 && color.endsWith("00"))) return [];
      const name = nameOf(style, state, "wash");
      facts.add(name, { light, dark, source: "measured" });
      return [{ if: conditions(style, state), style: { background: `$${name}` } }];
    }),
  );
  return { name: "wash", only: [OWN], style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }, when };
}

/// The words where they let the ground through, or where they turn pale with it.
export function groundWords(facts: Facts): Condition[] {
  const words = (style: string, state: string, value: Record<Scheme, string>) => {
    const name = nameOf(style, state, "words");
    facts.add(name, { ...value, source: "measured" });
    return { if: conditions(style, state), style: { color: `$${name}` } };
  };
  const share = (style: string, own: string, under: string, scheme: Scheme): number => opacity(own, wordsOf(facts, style, "pressed", scheme), under);
  // White words take a little of the ground when they are touched.
  facts.add("buttonGround", { light: "$tint", dark: "$tint", source: "measured", author: "background" });
  const { background: red } = facts.case(caseOf("filled", "")).given;
  const pale = (scheme: Scheme) => `$buttonGround/${share("filled", red, "#ffffff", scheme)} over #ffffff`;
  return [
    // The wash ends where the button does.
    { if: [OWN], style: { overflow: "hidden" } },
    ...["gray", "bordered"].flatMap((style) => [
      words(style, "pressed", { light: `#000000${byte(share(style, "#000000", seen(facts, caseOf(style, "pressed"), "fill"), "light"))}`, dark: wordsOf(facts, style, "pressed", "dark") }),
      { if: conditions(style, "disabled"), style: { color: "$tertiaryLabel" } },
    ]),
    ...["filled", "bordered-prominent"].map((style) => words(style, "pressed", { light: pale("light"), dark: pale("dark") })),
  ];
}
