// The dialog that tells about an app: its logo and name over a page, which the buttons in the
// header change.
import { look, text } from "./shared.mjs";
import { gtkFrame as framed, gtkFrameWidth } from "../../../target/look-tools/look-facts.cjs";

const FIRST = "about-dialog-first";
const CREDITS = "about-dialog-credits";
const PLAIN = "about-dialog-type-gpl-3-0";
const low = ({ y, height }) => y + height;
const right = ({ x, width }) => x + width;

/// The distances of the dialog, from the frames of its first page and of its credits.
function places(facts) {
  const labels = (id) => facts.case(id).parts.labels.map(({ frame }) => frame);
  const [name, version, comments] = labels(FIRST);
  const [, created, ada, bo, documented] = labels(CREDITS);
  const [logo, stack] = [facts.node(FIRST, "image"), facts.node(FIRST, "stack")];
  const view = facts.node(CREDITS, "viewport");
  return {
    logo: logo.height,
    above: logo.y - low(facts.node(FIRST, "headerbar")),
    side: stack.x,
    belowLogo: name.y - low(logo),
    belowName: stack.y - low(name),
    page: stack.height,
    narrowest: facts.node(PLAIN, "stack").width,
    between: comments.y - low(version),
    foot: facts.size(FIRST).height - low(stack),
    room: created.y - view.y,
    besideRole: ada.x - right(created),
    betweenNames: bo.y - low(ada),
    betweenGroups: documented.y - low(bo),
  };
}

/// One kind of work and who did it, as a row of the table that all of them make.
export function aboutCredit(facts, link) {
  const { besideRole, betweenNames, betweenGroups } = places(facts);
  const cell = { display: "table-cell", verticalAlign: "top", paddingBottom: betweenGroups };
  return look({
    name: "row",
    type: "small",
    style: { display: "table-row" },
    parts: [
      {
        name: "work",
        style: { ...cell, textAlign: "end", whiteSpace: "nowrap", paddingEnd: besideRole },
        slot: "role",
      },
      {
        name: "people",
        style: cell,
        parts: [
          {
            name: "lines",
            style: { direction: "column", alignItems: "start", gap: betweenNames },
            parts: [
              {
                name: "name",
                style: { whiteSpace: "nowrap" },
                when: [
                  { if: ["current:link"], style: { color: link, textDecorationLine: "underline" } },
                ],
                repeat: "slot:names",
                slot: "item",
              },
            ],
          },
        ],
      },
    ],
  });
}

/// What GTK writes around the name of a license that it knows.
function license(link) {
  const words = (name, says) => ({ name, style: { whiteSpace: "pre" }, text: says });
  return {
    name: "license",
    type: "small",
    only: ["slot:license"],
    style: { direction: "column", alignItems: "center" },
    parts: [
      words("warranty", "This program comes with absolutely no warranty."),
      {
        name: "line",
        parts: [
          words("see", "See the "),
          {
            name: "name",
            style: { whiteSpace: "nowrap", color: link, textDecorationLine: "underline" },
            slot: "license",
          },
          words("details", " for details."),
        ],
      },
    ],
  };
}

/// `bar`, `controls`, `line` and `inside` are those of the theme's windows, `edge` the color of the
/// line around a page that scrolls, `ink` that of its text and `link` that of a link.
export function aboutDialog(facts, { bar, controls, line, inside, edge, ink, link }) {
  const at = places(facts);
  const above = facts.node(FIRST, "headerbar");
  const frame = framed(facts, FIRST, { above, line, inside });
  facts.paint(CREDITS, "edge", edge);
  facts.paint(CREDITS, "view", "$view");
  facts.paint(PLAIN, "selected", "$nameSelected over $window");
  const parts = bar.parts.map((part) => {
    if (part.name === "end")
      return {
        ...part,
        parts: [
          {
            ...controls,
            name: "buttons",
            parts: controls.parts.filter(({ name }) => name !== "maximize"),
          },
        ],
      };
    return { ...part, parts: part.name === "start" ? [] : [{ name: "pages", slot: "pages" }] };
  });
  const centered = { direction: "column", alignItems: "center" };
  const scrolled = {
    height: at.page,
    minWidth: at.narrowest,
    alignSelf: "stretch",
    marginTop: at.belowName,
    border: 1,
    borderColor: edge,
    background: "$view",
    color: ink,
    overflow: "hidden",
    padding: at.room,
  };
  const besides = at.side - gtkFrameWidth();
  return look(
    {
      name: "window",
      type: "body",
      ...frame,
      parts: [
        ...frame.parts,
        {
          ...bar,
          name: "header",
          style: { ...bar.style, position: "relative" },
          when: [...(bar.when ?? []), { if: ["has:solid"], style: { height: above.height } }],
          parts,
        },
        {
          name: "body",
          style: { ...centered, paddingX: besides, paddingTop: at.above, paddingBottom: besides },
          when: [
            {
              if: ["has:solid"],
              style: { paddingX: at.side - above.x, paddingBottom: at.foot - gtkFrameWidth() },
            },
          ],
          parts: [
            // Its place stays when the app gives no logo.
            {
              name: "place",
              style: { square: at.logo },
              parts: [
                {
                  name: "logo",
                  style: { alignItems: "center", justifyContent: "center", square: at.logo },
                  slot: "icon",
                },
              ],
            },
            // A dialog without buttons for pages gives the name the focus, which selects it.
            {
              name: "name",
              type: "bold",
              style: { position: "relative", whiteSpace: "nowrap", marginTop: at.belowLogo },
              parts: [
                text("words", "title"),
                {
                  name: "selection",
                  only: ["!slot:pages"],
                  style: { position: "absolute", inset: 0, background: "$nameSelected" },
                },
              ],
            },
            {
              name: "page",
              only: ["!has:page"],
              style: {
                ...centered,
                minWidth: at.narrowest,
                minHeight: at.page,
                marginTop: at.belowName,
                gap: at.between,
                textAlign: "center",
              },
              parts: [
                { name: "version", slot: "version" },
                {
                  name: "content",
                  style: { direction: "column", alignItems: "center", gap: at.between },
                  slot: "content",
                },
                {
                  name: "website",
                  style: { color: link, textDecorationLine: "underline" },
                  slot: "website",
                },
                { name: "legal", type: "small", slot: "legal" },
                license(link),
              ],
            },
            {
              name: "credits",
              only: ["slot:credits"],
              style: { ...scrolled, justifyContent: "center" },
              parts: [{ name: "table", style: { display: "table" }, slot: "credits" }],
            },
            {
              name: "document",
              type: "small",
              only: ["slot:document"],
              style: { ...scrolled, direction: "column" },
              parts: [
                {
                  name: "words",
                  style: { whiteSpace: "pre" },
                  when: [{ if: ["has:wrapped"], style: { whiteSpace: "pre-wrap" } }],
                  slot: "document",
                },
              ],
            },
          ],
        },
      ],
    },
    ["The exact shadow of a window", { if: ["!slot:icon"], what: "The logo of the app" }],
  );
}
