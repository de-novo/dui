// The page of a search and the carousel.
import { CENTRED, Window, rule } from "./dialogs.mjs";

const [QUIET, INK] = ["$onSurfaceVariant", "$onSurface"];

export function searchView({ compose, facts }) {
  const id = "search-view.full-screen-text";
  const window = new Window(facts, id);
  const bar = window.named("open_search_view_toolbar");
  const line = window.named("open_search_view_divider");
  const [back, clear] = [0, 1].map((at) => window.view("AppCompatImageButton", at));
  const text = { grow: 1, minWidth: 0 };
  const picture = (name, frame, glyph, color, more) => ({
    name,
    ...more,
    style: { ...CENTRED, width: frame.width, height: frame.height, color },
    parts: [{ name: "i", style: { square: 24 }, glyph }],
  });
  const own = {
    name: "view",
    style: {
      direction: "column",
      width: "fill",
      height: "fill",
      background: facts.paint(id, "ground", "$surfaceContainerHigh"),
      color: INK,
    },
    parts: [
      {
        name: "bar",
        style: { alignItems: "center", height: bar.height },
        parts: [
          {
            name: "leading-icon",
            only: ["slot:leading-icon"],
            style: { ...CENTRED, width: back.width, height: back.height },
            slot: "leading-icon",
          },
          picture("back", back, "materialBack", INK, { only: ["!slot:leading-icon"] }),
          { name: "text", style: { ...text, ...window.font("tea", INK) }, slot: "text" },
          {
            name: "placeholder",
            only: ["!slot:text"],
            style: {
              ...text,
              ...new Window(facts, "search-view.full-screen").font("Search", QUIET),
            },
            slot: "placeholder",
          },
          picture("clear", clear, "materialClose", QUIET, { only: ["slot:text"] }),
        ],
      },
      { name: "line", style: { width: "fill", height: line.height, background: "$outline" } },
      {
        name: "content",
        style: { direction: "column", grow: 1, ...window.font("Tea shops", QUIET) },
        slot: "content",
      },
    ],
  };
  return {
    source: "measured",
    root: own,
    ...(compose["search-view"].open && { open: compose["search-view"].open }),
  };
}

/// The items of a carousel that shows its start, in the widths that each strategy gives them.
export function carousel({ facts }) {
  const runs = (form) =>
    facts.probe(`carousel${form}`, "row").filter(([, , paint]) => paint !== "#00000000");
  const [first, second] = runs("");
  const small = runs("")[2][1];
  const gap = second[0] - first[0] - first[1];
  const hidden = { display: "none" };
  const width = (one) => ({ display: "flex", width: one });
  const rest = { display: "flex", grow: 1, shrink: 1, flexBasis: 0, minWidth: 0 };
  const plain = "!variant:hero|centered-hero|uncontained|full-screen";
  return {
    source: "measured",
    open: [{ what: "The sizes of the items follow the scroll position" }],
    root: {
      name: "row",
      style: { gap, paddingX: first[0], width: "fill", minHeight: 0, overflow: "hidden" },
      parts: [
        {
          name: "item",
          repeat: "slot:content",
          slot: "item",
          style: { borderRadius: 28, overflow: "hidden", shrink: 0, background: "$surface" },
          when: [
            rule(["!variant:uncontained"], hidden),
            rule([plain, "is:item=0"], width(first[1])),
            rule([plain, "is:item=1"], rest),
            rule([plain, "is:item=2"], width(small)),
            rule(["variant:hero|centered-hero|full-screen", "is:item=0"], rest),
            rule(["variant:hero|centered-hero", "is:item=1"], width(small)),
            rule(["variant:centered-hero", "is:item=2"], width(small)),
          ],
        },
      ],
    },
  };
}
