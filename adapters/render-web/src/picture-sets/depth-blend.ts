import { createHash } from "node:crypto";
import {
  Style,
  files,
  turn,
  el,
  div,
  svg,
  picture,
  pictures,
  png,
  CHECKER,
  checkerPaint,
} from "./kit.js";

export function depthBlendPictures(): void {
  {
    const card = {
      width: "90px",
      height: "60px",
      background: "#8888ff",
      borderWidth: "2px",
      borderStyle: "solid",
    };
    pictures(
      "backFaceVisibility",
      ["visible", "hidden"],
      (style) => [
        div({ ...card, transform: [turn(0, 1, 180)], ...style }, "Ag"),
        div({ ...card, transform: [turn(0, 1, 50)], ...style }, "Ag"),
        div({ ...card, height: "20px", transform: [turn(1, 0, 180)], ...style }, "Moon"),
      ],
      false,
    );
    pictures(
      "transformDepthMode",
      ["flat", "shared"],
      (style) => [
        div(
          {
            width: "120px",
            height: "70px",
            background: "#dddddd",
            transform: [turn(0, 1, 60)],
            ...style,
          },
          [
            div(
              {
                width: "80px",
                height: "50px",
                background: "#8888ff",
                transform: [turn(0, 1, -60)],
              },
              "Ag",
            ),
          ],
        ),
      ],
      false,
    );
    // Planes that cross are drawn in parts.
    picture("transformDepthMode", "shared-crossing", [
      div(
        {
          width: "120px",
          height: "90px",
          transformDepthMode: "shared",
          transform: [turn(1, 0, 20)],
        },
        [
          div({
            position: "absolute",
            top: "10px",
            left: "10px",
            width: "100px",
            height: "70px",
            background: "#ff8888",
            transform: [turn(0, 1, 45)],
          }),
          div({
            position: "absolute",
            top: "10px",
            left: "10px",
            width: "100px",
            height: "70px",
            background: "#8888ff",
            transform: [turn(0, 1, -45)],
          }),
        ],
      ),
    ]);
    const deep = (style: Style) => [
      div({ width: "160px", height: "120px", background: "#eeeeee", ...style }, [
        div({ ...card, transform: [turn(0, 1, 50)] }, "Ag"),
      ]),
    ];
    pictures("perspectiveDistance", ["none", "80px", "300px", "10em", "20vw", "0px"], deep, false);
    for (const property of ["perspectiveOriginX", "perspectiveOriginY"])
      pictures(
        property,
        ["50%", "0%", "100%", "20px", "-40px"],
        (style) => deep({ perspectiveDistance: "120px", ...style }),
        false,
      );
    pictures(
      "transformReferenceBox",
      ["contentBox", "borderBox", "fillBox", "strokeBox", "viewBox"],
      (style) => [
        svg([
          el(
            "rect",
            {
              fillPaint: "#8888ff",
              strokePaint: "#aa0000",
              strokeWidth: "10px",
              transform: [{ rotate: { degrees: 20 } }],
              transformOriginX: "0%",
              transformOriginY: "0%",
              ...style,
            },
            [],
            { x: "80", y: "30", width: "60", height: "40" },
          ),
        ]),
      ],
      false,
    );
    for (const name of ["contentBox", "borderBox"])
      picture("transformReferenceBox", `${name}-of-a-box`, [
        div({
          width: "60px",
          height: "40px",
          marginStart: "40px",
          marginTop: "20px",
          paddingStart: "30px",
          borderWidth: "8px",
          borderStyle: "solid",
          background: "#ddddff",
          transform: [{ rotate: { degrees: 20 } }],
          transformOriginX: "0%",
          transformOriginY: "0%",
          transformReferenceBox: name,
        }),
      ]);
  }

  // ---- Paint -----------------------------------------------------------------------------

  {
    const stripes = ["#ff8000", "#4080c0", "#808080", "#000000", "#ffffff"].map((color, index) =>
      div({
        position: "absolute",
        left: `${index * 40}px`,
        top: "0px",
        width: "40px",
        height: "90px",
        background: color,
      }),
    );
    const over = {
      position: "absolute",
      left: "10px",
      top: "30px",
      width: "190px",
      height: "90px",
    };
    const blend = (style: Style) => [
      ...stripes,
      div({ ...over, background: "#40c080", ...style }, "Ag Moon"),
    ];
    pictures(
      "blendMode",
      [
        "normal",
        "multiply",
        "screen",
        "overlay",
        "darken",
        "lighten",
        "color-dodge",
        "color-burn",
        "hard-light",
        "soft-light",
        "difference",
        "exclusion",
        "hue",
        "saturation",
        "color",
        "luminosity",
        "plus-lighter",
      ],
      blend,
      false,
    );
    picture(
      "blendMode",
      "multiply-transparent",
      blend({ background: "#40c08080", blendMode: "multiply" }),
    );
    picture("blendMode", "multiply-opacity", blend({ opacity: 0.5, blendMode: "multiply" }));
    picture("blendMode", "difference-text", [
      ...stripes,
      div(
        {
          ...over,
          color: "#ffffff",
          fontSize: "40px",
          lineHeight: "50px",
          blendMode: "difference",
        },
        "Ag Moon",
      ),
    ]);
    // Compositing 1 §2.1: an isolated group keeps the content behind it out of the blending.
    picture("blendMode", "multiply-isolated", [
      ...stripes,
      div({ position: "absolute", top: "0px", left: "0px", isolation: "isolate" }, [
        div({ width: "120px", height: "60px", background: "#c0c0ff" }),
        div({ ...over, background: "#40c080", blendMode: "multiply" }),
      ]),
    ]);
  }

  {
    const image = (style: Style) => [
      el("img", { width: "83px", height: "70px", ...style }, [], {
        src: CHECKER,
        assetSrc: CHECKER,
        alt: "",
        intrinsicWidth: 5,
        intrinsicHeight: 4,
      }),
      div({
        width: "83px",
        height: "60px",
        fillLayers: {
          kind: "fillLayers",
          layers: [{ paint: checkerPaint, size: { kind: "cover" } }],
        },
        ...style,
      }),
    ];
    pictures("imageSampling", ["auto", "crisp-edges", "pixelated"], image);

    // Four colors stored lying down. Exif 6 asks for a turn by 90 degrees clockwise.
    const turned = png(
      40,
      24,
      (x, y) =>
        [
          [255, 0, 0],
          [0, 160, 0],
          [0, 0, 255],
          [255, 200, 0],
        ][(y < 12 ? 0 : 2) + (x < 20 ? 0 : 1)] as number[],
      6,
    );
    const asset = `asset-${createHash("sha256").update(turned).digest("hex")}.png`;
    files.set(asset, turned);
    // Chrome has no turns and mirroring by hand.
    pictures("imageOrientation", ["from-image", "none"], (style) => [
      el("img", { display: "block", ...style }, [], {
        src: asset,
        assetSrc: asset,
        alt: "",
        intrinsicWidth: 24,
        intrinsicHeight: 40,
        intrinsicOrientation: 6,
      }),
      el("img", { display: "block", width: "60px", ...style }, [], {
        src: asset,
        assetSrc: asset,
        alt: "",
        intrinsicWidth: 24,
        intrinsicHeight: 40,
        intrinsicOrientation: 6,
      }),
    ]);
  }
  pictures("dynamicRangeLimit", ["no-limit", "constrained", "standard"], (style) => [
    div({ width: "80px", height: "40px", background: "#ff8000", ...style }, "Ag"),
  ]);
  pictures("systemColorOverride", ["auto", "none", "preserve-parent-color"], (style) => [
    div(
      {
        width: "120px",
        background: "#ffdd88",
        color: "#0000aa",
        borderWidth: "2px",
        borderStyle: "solid",
        ...style,
      },
      "Ag Moon",
    ),
  ]);
}
