// The space between the sections of a list of iOS: what the platform leaves by itself is in the look
// of a section, half of it under one and half over the next, so a section says only the space that
// an application changes (`listSectionSpacing`, `listSectionMargins`). The UIKit reference host
// measured the places.
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/// `compact` between two sections without titles, a half on each side. A title has a height of its
/// own over which no space stands.
const COMPACT = 6;
const EDGES = { top: ["top"], bottom: ["bottom"], leading: ["start"], trailing: ["end"], horizontal: ["start", "end"], vertical: ["top", "bottom"], all: ["top", "bottom", "start", "end"] };
const PADDINGS = { top: "paddingTop", bottom: "paddingBottom", start: "paddingStart", end: "paddingEnd" };

/** The space over and under the line between two sections, or nothing for that of the platform. */
function between(spacing) {
  const said = lastName(spacing);
  if (said === "compact") return [COMPACT, COMPACT];
  return Number.isFinite(said) ? [said, 0] : [];
}

/** The margins an application gives a section, by edge. */
function marginsOf({ arguments: { edges = "all", length } = {} } = {}) {
  if (!Number.isFinite(length)) return {};
  return Object.fromEntries([edges].flat().flatMap((edge) => EDGES[lastName(edge)] ?? []).map((edge) => [edge, length]));
}

/** The sections of a list with the space that the list and each of them asks for. */
export function spaced(sections, listSpacing) {
  const own = sections.map(({ arguments: given = {} }) => given.listSectionSpacing);
  const spacing = (at) => own[at] ?? own[at - 1] ?? listSpacing;
  return sections.map((section, at) => {
    const { listSectionSpacing: _spacing, listSectionMargins: margins, ...given } = section.arguments ?? {};
    const isTitled = Boolean(section.slots?.title);
    const top = at > 0 ? between(spacing(at))[1] : undefined;
    const bottom = at < sections.length - 1 ? between(spacing(at + 1))[0] : undefined;
    const sides = Object.entries({ top: isTitled ? undefined : top, bottom, ...marginsOf(margins) }).filter(([, length]) => length !== undefined);
    if (!sides.length) return { ...section, arguments: given };
    return { ...section, arguments: given, declares: [...(section.declares ?? []), ...sides.map(([edge, length]) => [PADDINGS[edge], length])] };
  });
}
