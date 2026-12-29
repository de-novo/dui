import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, frame, size } = android.compose;
// What divides a page in the `compose` look: the handle between two panes, and the row of
// items around a large one.

const HANDLE = "pane-divider-compose";

export function paneDivider(_, facts, tokens) {
  const of = (state, name, color) => {
    const { width, height } = facts.cases[`${HANDLE}${state}`].geometry.ownFrame;
    return { width, height, borderRadius: size(facts, HANDLE, (one) => one.corner[name]), background: tokens.of(answer(facts, HANDLE, (one) => one.colors[color])) };
  };
  return { source: "measured", root: { name: "handle", style: of("", "rest", "container"), when: [{ if: ["pressed"], style: of("-pressed", "pressed", "pressed") }] } };
}

const HERO = "variant:centered-hero";

/// Before it is scrolled, the first item has all the room the two small ones after it leave.
/// The pictures of both widths show the small ones 40 dp wide: Compose moves its items while
/// it draws, so their frames do not say it (carousel.centered-hero-compose-360-light@2x, row 176).
const SMALL = 40;
const RESTING = "is:resting=1";

export function carousel(entry, facts) {
  const [row] = [frame(facts, "carousel.centered-hero-compose-360", "item0")];
  const room = facts.cases["carousel.centered-hero-compose-360"].geometry.frame.width;
  const gap = (room - row.width) / 2 - SMALL;
  return extend(entry, ({ root }) => {
    (root.when ??= []).push({ if: [HERO], style: { paddingX: 0, gap } });
    root.parts[0].when = [
      { if: [HERO], style: { display: "none" } },
      { if: [HERO, "is:item=0"], style: { display: "flex", grow: 1, shrink: 1, minWidth: 0 } },
      ...[1, 2].map((item) => ({ if: [HERO, `is:item=${item}`], style: { display: "flex", width: SMALL } })),
    ];
    // At rest the converter gives the items on show, each in a box of its length, and Compose cuts them straight.
    root.when.push({ if: [RESTING], style: { paddingX: 0 } });
    root.parts[0].when.push({ if: [RESTING], style: { display: "flex", width: "auto", grow: 0, shrink: 0, borderRadius: 0, background: "#00000000" } });
  });
}
