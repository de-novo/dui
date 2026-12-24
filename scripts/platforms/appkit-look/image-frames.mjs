// The frames that an image view draws around its picture (`NSImageView.imageFrameStyle`). They
// are drawn in whole points from the edge of the view, as old bevels: black, gray and light lines.
const FRAMES = ["photo", "gray-bezel", "groove", "button"];
const id = (name) => `image-view.${name}`;

/// A rect of the frames `variant`, from its distances to the edges of the view.
const area = (name, variant, [top, right, bottom, left], background, more = {}) => ({
  name,
  source: "measured",
  only: [`variant:${variant}`],
  style: { position: "absolute", top, right, bottom, left, background, ...more },
});

/// A line one point wide along an edge. At the top and the left it ends `short` of the far corner.
const line = (name, variant, side, short, background) => {
  const across = side === "top" || side === "bottom";
  const [from, to, thick] = across ? ["left", "right", "height"] : ["top", "bottom", "width"];
  return { name, source: "measured", only: [`variant:${variant}`], style: { position: "absolute", [side]: 0, [from]: 0, [to]: short, [thick]: 1, background } };
};

/// The shade inside the bezel: half a point around it, and a soft one from above. The strengths
/// are those of the picture's rows at the upper and the left edge.
function bezelShade(facts) {
  const shade = (name, light, dark) => {
    facts.add(name, { light: `#000000${light}`, dark: `#000000${dark}`, source: "measured" });
    return `$${name}`;
  };
  return `inset 0px 0px 0px 0.5px ${shade("imageBezelLine", "0b", "26")}, inset 0px 0.75px 2.5px 0px ${shade("imageBezelShade", "1f", "26")}`;
}

/// What stands behind the picture, from the lowest up.
function behind(facts) {
  const color = (token, name, probe) => facts.color(token, id(name), probe);
  const [dark, shade] = [color("imageFrameLine", "photo", "top0"), color("imageFrameShade", "photo", "bottom1")];
  const [light, plate] = [color("imageFrameLight", "groove", "top1"), color("imageFramePlate", "groove", "fill")];
  const paper = color("imagePaper", "photo", "fill");
  return [
    area("paper", "photo", [0, 0, 0, 0], paper),
    area("shadow", "photo", [2, 0, 0, 2], shade),
    area("shadow-inner", "photo", [1, 1, 1, 1], shade),
    area("paper-inner", "photo", [1, 2, 2, 1], paper),
    line("top", "photo", "top", 1, dark),
    line("left", "photo", "left", 1, dark),
    area("light", "groove|button", [0, 0, 0, 0], light),
    line("top-shade", "groove", "top", 0, shade),
    line("left-shade", "groove", "left", 0, shade),
    line("bottom", "button", "bottom", 0, dark),
    line("right", "button", "right", 0, dark),
    area("inner-shade", "groove", [2, 1, 1, 2], shade),
    area("inner-shade-raised", "button", [1, 1, 1, 1], shade),
    area("inner-light", "button", [1, 2, 2, 1], light),
    area("plate", "groove|button", [2, 2, 2, 2], plate),
    area("rim", "gray-bezel", [0.5, 0.5, 0.5, 0.5], color("imageBezelRim", "gray-bezel", "rim"), { borderRadius: 5.5 }),
    area("ring", "gray-bezel", [1, 1, 1, 1], color("imageBezelRing", "gray-bezel", "top1"), { borderRadius: 5 }),
    area("bed", "gray-bezel", [3, 3, 3, 3], color("imageBezel", "gray-bezel", "fill"), { borderRadius: 3, boxShadow: bezelShade(facts) }),
  ];
}

/// The room of the picture, into which AppKit fits a larger one.
function room(facts, name) {
  const { x, y, width, height } = facts.probe(id(`${name}-large`), "picture");
  const view = facts.frame(id(`${name}-large`));
  const [left, top] = [Math.round(x), Math.round(y)];
  return { left, top, right: view.width - left - Math.round(width), bottom: view.height - top - Math.round(height) };
}

export function imageView(facts) {
  return {
    source: "image",
    open: [{ if: ["variant:photo"], what: "AppKit moves a picture that is smaller than the frame to whole points" }],
    root: {
      name: "image-view",
      style: { position: "relative" },
      parts: [
        ...behind(facts),
        {
          name: "picture",
          source: "measured",
          style: { position: "absolute", inset: 0, alignItems: "center", justifyContent: "center", overflowX: "hidden", overflowY: "hidden" },
          when: FRAMES.map((name) => ({ if: [`variant:${name}`], style: room(facts, name) })),
          slot: "icon",
        },
      ],
    },
  };
}
