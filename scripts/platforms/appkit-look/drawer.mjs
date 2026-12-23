// The drawer that slides out from under an edge of a window: a band with a light from above
// around a sunken page, and a grip on the side away from the window. It has the same grays in
// both schemes, all but the grip.
const PLAIN = "drawer";
/// The band is five points wide, and the content stands apart from the edge of the page.
const BAND = 5;
const ROOM = { top: 10, bottom: 7, side: 8 };
const GRIP = { length: 12, width: 1, inset: 2 };

/// Two lines of half a point each, on every edge of a box, from the edge to the far one. `way`
/// is 1 for lines inside the box and -1 for lines around it.
function bevel(way, { above, below, side }) {
  const inset = way > 0 ? "inset " : "";
  const line = (y, color) => `${inset}0px ${y}px 0px 0px ${color}`;
  const around = (width, color) => `${inset}0px 0px 0px ${width}px ${color}`;
  return [
    line(0.5 * way, above[0]), line(-0.5 * way, below[0]), line(way, above[1]), line(-way, below[1]),
    around(0.5, side[0]), around(1, side[1]),
  ].join(", ");
}

/// The line in the middle of the band, along the edge away from the window.
function grip(background) {
  const middle = -GRIP.length / 2;
  const along = (edge) => (edge === "left" || edge === "right" ? { [edge]: GRIP.inset, top: "50%", marginTop: middle, width: GRIP.width, height: GRIP.length } : { [edge]: GRIP.inset, left: "50%", marginStart: middle, width: GRIP.length, height: GRIP.width });
  const others = ["left", "top", "bottom"].map((edge) => ({ if: [`variant:${edge}`], style: along(edge) }));
  return {
    name: "grip",
    source: "measured",
    style: { position: "absolute", background },
    when: [{ if: ["!variant:left|top|bottom"], style: along("right") }, ...others],
  };
}

export function drawer(facts) {
  const color = (name) => facts.color(`drawer${name[0].toUpperCase()}${name.slice(1)}`, PLAIN, name);
  const [lit, shade, side] = ["lit", "shade", "side"].map((name) => [color(name), color(`${name}Inner`)]);
  return {
    source: "drawer",
    open: [{ what: "Where the drawer stands beside its window, and how it slides out" }],
    root: {
      name: "drawer",
      source: "measured",
      style: {
        position: "relative", direction: "column", alignItems: "stretch", paddingX: ROOM.side, paddingTop: ROOM.top, paddingBottom: ROOM.bottom,
        borderRadius: 4, background: color("band"), boxShadow: bevel(1, { above: lit, below: shade, side }),
      },
      when: [{ if: ["has:closed"], style: { display: "none" } }],
      parts: [
        {
          name: "page",
          source: "measured",
          style: {
            position: "absolute", left: BAND, top: BAND, right: BAND, bottom: BAND, borderRadius: 3.5, background: color("page"),
            boxShadow: `inset 0px 0.5px 0px 0px ${color("pageTop")}, inset 0px -0.5px 0px 0px ${color("pageBottom")}, ${bevel(-1, { above: shade, below: lit, side })}`,
          },
        },
        grip(color("grip")),
        { name: "content", style: { position: "relative", direction: "column", alignItems: "stretch", grow: 1 }, slot: "content" },
      ],
    },
  };
}
