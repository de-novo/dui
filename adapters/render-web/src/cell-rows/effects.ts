// Paint effects and images: blending, filters, masks, foreground layers, image sampling,
// orientation, cropping and slicing, control accents, and the native compositing rules
// the adapter writes as plain CSS (CSS Compositing 1, Filter Effects 1, CSS Masking 1,
// CSS Images 3/4, CSS UI 4).
import type { Json } from "../cells.js";
import { clipShapeCss, type View } from "../fixturelib.js";
import { CHECKER, FRAMED, TURNED } from "./images.js";
import { div, el, row, simple, stage, target, type CellRow, type Style } from "./kit.js";

const px = (amount: number): Json => ({ value: amount, unit: "px" });
const gradient = (angle: number, ...colors: string[]): Json => ({
  kind: "linearGradient",
  angle,
  stops: colors.map((color) => ({ color })),
});
const layers = (...paints: Json[]): Json => ({
  kind: "fillLayers",
  layers: paints.map((paint) => ({ paint })),
});

/** CSS Images 3 §3.1: a linear gradient of evenly spread stops. */
function paintCss(paint: Json): string | undefined {
  if (paint.kind === "linearGradient")
    return `linear-gradient(${paint.angle}deg, ${(paint.stops as Json[]).map((stop) => stop.color).join(", ")})`;
  if (paint.kind === "solid") return `linear-gradient(${paint.color}, ${paint.color})`;
  if (paint.kind === "image" && paint.reference?.kind === "external")
    return `url("${paint.reference.url}")`;
  return undefined;
}

/** The images of fill layers, front first as CSS lists them. */
function layerImages(input: Json): string | undefined {
  if (input.kind !== "fillLayers")
    return input.kind === "keyword" ? String(input.value) : undefined;
  const images = [...(input.layers as Json[])].reverse().map((layer) => paintCss(layer.paint));
  return images.every(Boolean) ? images.join(", ") || "none" : undefined;
}

/** Filter Effects 1 §6: the functions in the order they apply. */
function filterCss(input: Json, view: View): string[] {
  if (input.kind !== "filters") return [];
  const functions = (input.operations as Json[]).map((operation) => {
    if (operation.kind === "hueRotate") return `hue-rotate(${operation.degrees}deg)`;
    if (operation.kind === "blur") return `blur(${operation.radius.value}${operation.radius.unit})`;
    return `${operation.kind}(${operation.amount})`;
  });
  void view;
  return [`filter: ${functions.join(" ") || "none"}`];
}

/** A row of stripes with a box over them, for blending. */
const stripes = (over: Style) => () =>
  stage([
    ...["#ff8000", "#4080c0", "#808080", "#000000"].map((background, index) =>
      div({
        position: "absolute",
        left: `${index * 40}px`,
        top: "0px",
        width: "40px",
        height: "100px",
        background,
      }),
    ),
    target(
      div(
        {
          position: "absolute",
          left: "10px",
          top: "20px",
          width: "140px",
          height: "60px",
          background: "#40c080",
          ...over,
        },
        "Ag Moon",
      ),
    ),
  ]);

// The adapter loads an img's asset only against a base URL; a data URL resolves to itself.
const IMAGE_INPUT: Json = { assetBaseUrl: "https://fixture.invalid/" };

const image = (src: string, style: Style = {}, extra: Record<string, unknown> = {}) =>
  el("img", { display: "block", ...style }, [], { src, assetSrc: src, alt: "", ...extra });

/**
 * The reference of `imageOrientation`: a quarter turn or a mirror (CSS Images 3: the angle
 * clockwise, then `flip` left to right) of the stored pixels of the scene's `TURNED`, 8 by 4
 * pixels, as a transform of the image shown with `image-orientation: none`. Its margins give
 * the box the turned size, as the turn comes before layout.
 */
function turnedCss(word: string): string[] {
  const turn = word.match(/^(flip)?-?(?:rotate-(90|180|270))?$/);
  if (!turn || word === "" || !(turn[1] || turn[2])) return [`image-orientation: ${word}`];
  const [width, height] = [8, 4];
  const quarters = Number(turn[2] ?? 0) / 90;
  const flip = turn[1] === "flip";
  // The turned box, from the image's top left corner at the origin.
  const across = quarters % 2 ? [height, width] : [width, height];
  const left = [0, -height, -width, 0][quarters];
  const right = left + across[0];
  const top = [0, 0, -height, -width][quarters];
  const x = flip ? right : -left;
  return [
    "image-orientation: none",
    "transform-origin: 0 0",
    `transform: translate(${x}px, ${-top}px)${flip ? " scaleX(-1)" : ""} rotate(${quarters * 90}deg)`,
    `margin-right: ${across[0] - width}px`,
    `margin-bottom: ${across[1] - height}px`,
  ];
}

function paintRows(): Record<string, CellRow> {
  return {
    blendMode: simple("mix-blend-mode", {
      value: "difference",
      contrast: "normal",
      scene: stripes({}),
    }),
    filter: row(
      {
        value: { kind: "filters", operations: [{ kind: "grayscale", amount: 1 }] },
        contrast: { kind: "filters", operations: [{ kind: "hueRotate", degrees: 120 }] },
        scene: stripes({ background: "#ff4080" }),
        css: filterCss,
      },
      "filter",
    ),
    maskLayers: row(
      {
        value: layers(gradient(90, "#000000", "#00000000")),
        contrast: layers(gradient(180, "#000000", "#00000040")),
        scene: stripes({ background: "#0040ff" }),
        css: (input) => {
          const images = layerImages(input);
          return images === undefined ? [] : [`mask-image: ${images}`];
        },
      },
      "mask-image",
    ),
    // The adapter draws the layers in a box over the content; so does the reference.
    foregroundLayers: row({
      value: layers(gradient(90, "#ff000080", "#0000ff80")),
      contrast: layers(gradient(0, "#00aa0080", "#ffff0080")),
      scene: () =>
        stage([
          target(
            div({ position: "relative", width: "120px", height: "70px", background: "#dddddd" }, [
              div({ width: "60px", height: "40px", background: "#000000" }, "Ag"),
            ]),
          ),
        ]),
      css: () => [],
      appendHtml: (input) => {
        const images = layerImages(input);
        if (!images || images === "none") return "";
        return `<div style="position: absolute; inset: 0; pointer-events: none; background-image: ${images}"></div>`;
      },
      mapping:
        "reference page paints the foreground layers as background layers of a box over the content",
    }),
  };
}

function imageRows(): Record<string, CellRow> {
  const sampled = () =>
    stage([
      target(
        image(
          CHECKER,
          { width: "80px", height: "60px" },
          { intrinsicWidth: 4, intrinsicHeight: 3 },
        ),
      ),
    ]);
  const turned = () =>
    stage([
      target(image(TURNED, {}, { intrinsicWidth: 4, intrinsicHeight: 8, intrinsicOrientation: 6 })),
    ]);
  // Nearest-neighbour samples: Chrome smooths a scaled view box differently at different
  // heights of the page, which would set the target apart from its reference.
  const cropped = () =>
    stage([
      target(
        image(
          FRAMED,
          { width: "60px", height: "60px", imageSampling: "pixelated" },
          { intrinsicWidth: 50, intrinsicHeight: 50 },
        ),
      ),
    ]);
  const inset = (amount: number): Json => ({
    kind: "clipShape",
    clips: [
      {
        shape: {
          inset: { top: px(amount), right: px(amount), bottom: px(amount), left: px(amount) },
        },
      },
    ],
  });
  return {
    // Chrome does not parse `smooth`; `auto` is its smoothing.
    imageSampling: {
      ...simple("image-rendering", {
        value: "pixelated",
        contrast: "auto",
        // Chrome samples crisp-edges nearest, as pixelated.
        keywordContrast: { "crisp-edges": "auto" },
        scene: sampled,
      }),
      input: IMAGE_INPUT,
    },
    imageOrientation: row(
      {
        value: "none",
        contrast: "from-image",
        scene: turned,
        input: IMAGE_INPUT,
        css: (input) => turnedCss(String(input.value)),
      },
      "image-orientation",
    ),
    imageCrop: row(
      {
        value: inset(10),
        contrast: inset(3),
        scene: cropped,
        input: IMAGE_INPUT,
        css: (input, view) => {
          if (input.kind === "keyword") return [`object-view-box: ${input.value}`];
          const shape = clipShapeCss(input, view);
          return shape ? [`object-view-box: ${shape}`] : [];
        },
      },
      "object-view-box",
    ),
    imageSlice: row({
      value: {
        kind: "imageSlice",
        slice: { top: 10, right: 10, bottom: 10, left: 10 },
        repeat: { x: "stretch", y: "stretch" },
      },
      contrast: {
        kind: "imageSlice",
        slice: { top: 3, right: 3, bottom: 3, left: 3 },
        repeat: { x: "repeat", y: "repeat" },
      },
      scene: () =>
        stage([
          target(
            image(
              FRAMED,
              { width: "120px", height: "80px" },
              { intrinsicWidth: 50, intrinsicHeight: 50 },
            ),
          ),
        ]),
      // CSS Backgrounds 3 §6: the nine parts of the image fill the border image area, which
      // is the content box when the img has no border or padding.
      // Only an image has content to slice.
      css: (input, _view, _values, tag) => {
        if (tag !== "img") return [];
        if (input.kind === "keyword" && input.value === "none")
          return ["border-image: none", "object-fit: fill", "object-position: 50% 50%"];
        if (input.kind !== "imageSlice") return [];
        const edges = ["top", "right", "bottom", "left"].map((side) => input.slice[side]).join(" ");
        return [
          `border-image: url("${FRAMED}") ${edges} fill / auto / 0 ${input.repeat.x} ${input.repeat.y}`,
          "object-fit: none",
          "object-position: 100000px 0",
        ];
      },
      mapping: "reference page draws the sliced content image as the img's own filled border image",
      input: IMAGE_INPUT,
    }),
    // The element's scheme picks the colors the browser draws its controls in.
    colorScheme: simple("color-scheme", {
      value: "dark",
      contrast: "light",
      keywordContrast: { light: "dark" },
      scene: () =>
        stage([
          target(
            div({}, [
              el("input", {}, [], { type: "checkbox", checked: true }),
              el("input", {}, [], { type: "radio", checked: true }),
            ]),
          ),
        ]),
    }),
    accentColor: simple("accent-color", {
      value: "#ff0000",
      contrast: "#00aa00",
      scene: () =>
        stage([
          target(
            div({}, [
              el("input", {}, [], { type: "checkbox", checked: true }),
              el("input", {}, [], { type: "radio", checked: true }),
            ]),
          ),
        ]),
    }),
  };
}

/** `color-mix()` that fades a color to a share of its alpha. */
const faded = (color: string, alpha: number) =>
  `color-mix(in srgb, ${color} ${(alpha * 100).toFixed(4)}%, transparent)`;

function nativeRows(): Record<string, CellRow> {
  return {
    // Android `View.hasOverlappingRendering()` false: every drawing step is faded on its own.
    opacityCompositing: row({
      value: "per-draw",
      contrast: "group",
      scene: () =>
        stage([
          target(
            div(
              {
                width: "120px",
                height: "60px",
                background: "#0000ff",
                borderWidth: "8px",
                borderStyle: "solid",
                borderColor: "#ff0000",
                color: "#ffffff",
                opacity: 0.5,
              },
              "Ag",
            ),
          ),
        ]),
      css: (input, view, values) => {
        const opacity = values.opacity?.kind === "number" ? Number(values.opacity.value) : 1;
        if (input.kind !== "keyword" || opacity >= 1) return [];
        const own = (property: string) => {
          const entry = values[property];
          return entry?.kind === "color" ? String(entry.value) : undefined;
        };
        // `group` writes the plain colors back over those of an earlier `per-draw`.
        const share = input.value === "per-draw" ? opacity : 1;
        return [
          `opacity: ${share === 1 ? opacity : 1}`,
          ...[
            ["background-color", own("background")],
            ["border-color", own("borderColor")],
            ["color", own("color")],
          ].flatMap(([css, color]) => (color ? [`${css}: ${faded(color, share)}`] : [])),
        ];
      },
      mapping:
        "per-draw fades each color separately. Group opacity fades the whole box. This scene has no overflow or shadow",
    }),
    // Android `Drawable.isAutoMirrored()`: an image in a right-to-left element is mirrored.
    contentMirroring: row({
      value: "rtl",
      contrast: "none",
      scene: () =>
        stage([
          div({ writingDirection: "rtl" }, [
            target(
              image(
                TURNED,
                { width: "80px", height: "40px" },
                { intrinsicWidth: 8, intrinsicHeight: 4 },
              ),
            ),
          ]),
        ]),
      css: (input, view, values, tag) =>
        tag !== "img"
          ? []
          : input.kind === "keyword" &&
              input.value === "rtl" &&
              values.writingDirection?.kind === "keyword" &&
              values.writingDirection.value === "rtl"
            ? ["scale: -1 1"]
            : ["scale: none"],
      mapping: "reference page mirrors the image box about its center in a right-to-left element",
      input: IMAGE_INPUT,
    }),
    // Flutter `FittedBox` with `applyBoxFit`: the one child is scaled into the box, centred.
    // `cover`: the child is wider than the box, so `contain` and `scale-down` shrink it alike.
    subtreeFit: row({
      value: "cover",
      contrast: "normal",
      // The child is wider than the box, so fitting its height covers the box.
      keywordContrast: { "fit-height": "normal" },
      scene: () =>
        stage([
          target(
            div({ width: "70px", height: "70px", background: "#e0e0e0" }, [
              div({ width: "112px", height: "56px", background: "#4080ff" }),
            ]),
          ),
        ]),
      css: (input) =>
        input.kind === "keyword" && input.value !== "normal" ? ["overflow: visible"] : [],
      childCss: (input, parent, child) => fittedChildCss(input, parent, child),
      mapping:
        "reference page scales the one child into the box with a transform from the declared pixel sizes",
    }),
    // `auto` first: every other value here (`opacity`, `contain`, ...) makes a stacking context.
    willChange: simple("will-change", {
      value: "auto",
      contrast: "opacity",
      // A z-index makes no stacking context on a box that is not positioned.
      keywordContrast: { "z-index": "opacity" },
      // A stacking context keeps the child with a negative z-index above the box's background.
      scene: () =>
        stage([
          target(
            div({ width: "120px", height: "70px", background: "#dddddd" }, [
              div({
                position: "relative",
                zIndex: -1,
                width: "60px",
                height: "40px",
                background: "#ff0000",
              }),
            ]),
          ),
        ]),
    }),
  };
}

/**
 * Flutter `applyBoxFit` for a child sized in pixels in a box sized in pixels: the scale of
 * each axis, the child then centred in the box, without a clip.
 */
function fittedChildCss(
  fit: Json,
  parent: Record<string, Json>,
  child: Record<string, Json>,
): string[] {
  const size = (values: Record<string, Json>, property: string) =>
    values[property]?.kind === "length" && values[property].unit === "px"
      ? Number(values[property].value)
      : undefined;
  const [ow, oh, iw, ih] = [
    size(parent, "width"),
    size(parent, "height"),
    size(child, "width"),
    size(child, "height"),
  ];
  if (fit.kind !== "keyword" || !ow || !oh || !iw || !ih) return [];
  const contain = Math.min(ow / iw, oh / ih);
  const scales: Record<string, [number, number]> = {
    fill: [ow / iw, oh / ih],
    contain: [contain, contain],
    cover: [Math.max(ow / iw, oh / ih), Math.max(ow / iw, oh / ih)],
    "fit-width": [ow / iw, ow / iw],
    "fit-height": [oh / ih, oh / ih],
    none: [1, 1],
    "scale-down": [Math.min(1, contain), Math.min(1, contain)],
  };
  const scale = scales[String(fit.value)];
  if (!scale) return [];
  const x = (ow - iw * scale[0]) / 2;
  const y = (oh - ih * scale[1]) / 2;
  return [
    "transform-origin: 0 0",
    `transform: translate(${x}px, ${y}px) scale(${scale[0]}, ${scale[1]})`,
  ];
}

export function effectRows(): Record<string, CellRow> {
  return { ...paintRows(), ...imageRows(), ...nativeRows() };
}
