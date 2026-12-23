// Also embedded as standalone functions in render-page's classic script.
import { paintDrawing } from "./canvas-drawing.js";
import { drawingPictureKey, eachDrawingPicture, type DrawingPicture } from "./drawing-picture.js";

type Json = Record<string, any>;

/// Whether a drawing leaves the element's children in the page: it paints them, or some of
/// them, among its commands.
export function drawsChildren(drawing: Json): boolean {
  let found = false;
  eachDrawingPicture(drawing, (image) => {
    found ||= image.kind !== "asset";
  });
  return found;
}

/// The commands before and after the element's content, when nothing of the drawing applies
/// to the content itself and the page can paint it between two canvases.
export function drawingSides(drawing: Json): [Json, Json] | undefined {
  const commands = drawing.commands as Json[];
  const at = commands.findIndex((c) => c.op === "content");
  if (at < 0 || drawing.colorSpace === "srgb-linear") return;
  let layers = 0;
  let elements = false;
  eachDrawingPicture(drawing, (image) => {
    elements ||= image.kind === "element";
  });
  const moved = [false];
  for (const c of commands.slice(0, at)) {
    if (c.op === "save") moved.push(moved[moved.length - 1]!);
    else if (c.op === "restore" && moved.length > 1) moved.pop();
    else if (/^(transform|setTransform|clip)$/.test(c.op)) moved[moved.length - 1] = true;
    else if (c.op === "beginLayer") layers += 1;
    else if (c.op === "endLayer") layers -= 1;
  }
  const after = commands.slice(at + 1);
  const reads = (source: Json | undefined): boolean =>
    source?.kind === "backdrop" ||
    (source?.kind === "composite" && (reads(source.destination) || reads(source.source)));
  const plain = (c: Json) =>
    c.op !== "content" &&
    c.op !== "clear" &&
    (c.blend ?? c.paint?.blend ?? "source-over") === "source-over" &&
    !reads(c.paint?.source);
  if (elements || layers > 0 || moved[moved.length - 1] || !after.every(plain)) return;
  return [
    { ...drawing, commands: commands.slice(0, at) },
    { ...drawing, commands: after },
  ];
}

/// Loads an image from a URL; `undefined` when the browser cannot read it.
export async function loadDrawingImage(
  doc: Document,
  url: string,
): Promise<HTMLImageElement | undefined> {
  const image = doc.createElement("img");
  image.src = url;
  try {
    await image.decode();
    return image;
  } catch {
    return;
  }
}

/// A picture of an element of the page at its layout size: a copy of it inside an SVG image,
/// which a canvas can draw. `content` asks for what is inside its padding alone, without the
/// children `without`.
export async function elementPicture(
  element: HTMLElement,
  content: boolean,
  without: Element[] = [],
): Promise<DrawingPicture | undefined> {
  const doc = element.ownerDocument;
  const style = getComputedStyle(element);
  const inherited = getComputedStyle(element.parentElement ?? element);
  const side = (name: string) => parseFloat(style.getPropertyValue(name)) || 0;
  const inset = (a: string, b: string) =>
    ["padding", "border"].reduce(
      (sum, kind) =>
        sum +
        [a, b].reduce((s, at) => s + side(`${kind}-${at}${kind === "border" ? "-width" : ""}`), 0),
      0,
    );
  const width = element.offsetWidth - (content ? inset("left", "right") : 0);
  const height = element.offsetHeight - (content ? inset("top", "bottom") : 0);
  const copy = element.cloneNode(true) as HTMLElement;
  const children = [...element.children];
  [...copy.children].forEach((child, index) => {
    if (without.includes(children[index]!)) child.remove();
  });
  const set = (values: Record<string, string>) => {
    for (const [name, value] of Object.entries(values)) copy.style.setProperty(name, value);
  };
  set({
    position: "relative",
    inset: "auto",
    margin: "0",
    "box-sizing": "border-box",
    width: `${width}px`,
    height: `${height}px`,
  });
  if (content) set({ padding: "0", border: "0", background: "none", "box-shadow": "none" });
  const frame = doc.createElement("div");
  for (const name of [
    "font",
    "color",
    "line-height",
    "letter-spacing",
    "word-spacing",
    "text-align",
    "direction",
    "white-space",
  ])
    frame.style.setProperty(name, inherited.getPropertyValue(name));
  const rules = doc.createElement("style");
  rules.textContent = [...doc.styleSheets]
    .flatMap((sheet) => [...sheet.cssRules].map((rule) => rule.cssText))
    .join("\n");
  frame.append(rules, copy);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">` +
    `<foreignObject width="100%" height="100%">${new XMLSerializer().serializeToString(frame)}` +
    "</foreignObject></svg>";
  const image = await loadDrawingImage(
    doc,
    `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`,
  );
  return image && { image, width, height };
}

/// The archive files a drawing paints, by their key.
export async function drawingAssets(
  doc: Document,
  drawing: Json,
  base: string,
): Promise<Map<string, DrawingPicture>> {
  const wanted: Json[] = [];
  eachDrawingPicture(drawing, (image) => {
    if (image.kind === "asset") wanted.push(image);
  });
  const pictures = new Map<string, DrawingPicture>();
  for (const data of base ? wanted : []) {
    const image = await loadDrawingImage(doc, new URL(data.asset, base).href);
    if (!image) continue;
    const { naturalWidth: width, naturalHeight: height } = image;
    if (/\.svg$/i.test(data.asset)) {
      pictures.set(drawingPictureKey(data), { image, width, height });
      continue;
    }
    // Chrome reads an image element between its pixels with at most `low` quality, and a
    // canvas with the quality it is asked for.
    const bitmap = doc.createElement("canvas");
    [bitmap.width, bitmap.height] = [width, height];
    bitmap.getContext("2d")?.drawImage(image, 0, 0);
    pictures.set(drawingPictureKey(data), { image: bitmap, width, height });
  }
  return pictures;
}

/// Paints a drawing that shares its element with the element's children: on two canvases
/// around them, or on one in their place that holds pictures of them.
export async function hostDrawing(
  element: HTMLElement,
  drawing: Json,
  targets: Map<string, Element>,
  base: string,
): Promise<void> {
  const doc = element.ownerDocument;
  const pictures = await drawingAssets(doc, drawing, base);
  const style = getComputedStyle(element);
  if (style.position === "static") element.style.position = "relative";
  const cover = (canvas: HTMLCanvasElement | undefined, depth: string) => {
    if (!canvas) return;
    const [top, right, bottom, left] = ["top", "right", "bottom", "left"].map((side) =>
      style.getPropertyValue(`padding-${side}`),
    );
    canvas.style.cssText =
      `position:absolute;left:${left};top:${top};width:calc(100% - ${left} - ${right});` +
      `height:calc(100% - ${top} - ${bottom});margin:0;z-index:${depth};pointer-events:none`;
    element.append(canvas);
  };
  const sides = drawingSides(drawing);
  if (sides) {
    element.style.isolation = "isolate";
    cover(paintDrawing(doc, sides[0], pictures), "-1");
    cover(paintDrawing(doc, sides[1], pictures), "2147483647");
    return;
  }
  const named: Json[] = [];
  eachDrawingPicture(drawing, (image) => {
    if (image.kind !== "asset") named.push(image);
  });
  const drawn = named.flatMap((image) => targets.get(image.element) ?? []);
  for (const image of named) {
    const of = image.kind === "content" ? element : targets.get(image.element);
    if (!(of instanceof HTMLElement)) continue;
    const picture = await elementPicture(of, image.kind === "content", drawn);
    if (picture) pictures.set(drawingPictureKey(image), picture);
  }
  // The list changes as text is wrapped.
  const children = Array.from(element.childNodes);
  for (const child of children) {
    if (child instanceof HTMLElement) child.style.opacity = "0";
    else if (child instanceof Text && child.data.trim()) {
      const hidden = doc.createElement("span");
      hidden.style.opacity = "0";
      child.replaceWith(hidden);
      hidden.append(child);
    }
  }
  cover(paintDrawing(doc, drawing, pictures), "2147483647");
}
