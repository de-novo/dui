type Json = Record<string, any>;
type Issue = { property?: string; text: string; reason: string };

/**
 * Native box properties that CSS has no property for, written as the plain CSS construction
 * that draws the same thing by the platform's documented definition. Nothing here reads a dui
 * layout result.
 *
 * - `opacityCompositing: per-draw` (Android `View.hasOverlappingRendering()` false): the
 *   opacity fades every drawing step on its own instead of the element as one image. CSS
 *   opacity always fades a group, so the element keeps no opacity and each color it and its
 *   descendants paint with is faded by it, `color-mix()` with `transparent`. The text color
 *   descendants inherit is faded once, on the element. Images, gradients and shadows have no
 *   such color and are reported.
 * - `contentMirroring: rtl` (Android `Drawable.isAutoMirrored()`): the content of an image in
 *   a right-to-left element is drawn mirrored. Without a border, padding or shadow, the image
 *   box mirrored about its center, CSS `scale: -1 1`, shows the same pixels.
 *
 * - `subtreeFit` (Flutter `FittedBox`): the one child is scaled into the box by `applyBoxFit`,
 *   both rectangles centred, without a clip. With the box and the child sized in pixels, that
 *   is a CSS transform of the child about its top left corner, from those declared sizes.
 *
 * - `scrollEdgeEffect: soft` (Android `View` fading edges): the content of a scroll container
 *   fades out linearly toward each edge it can still scroll past, over `fadingEdgeLength`
 *   (12 dp unless set, at most half the side), shortened by the part of that length left to
 *   scroll. A CSS mask of two linear gradients, intersected, from the browser's own scroll
 *   sizes. Android does not fade the box's own background or border, which a mask would, so
 *   such a box is reported; so is `hard`, which has no public definition.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments. It
 * runs on every styling pass; ancestors are read from the document on the pass after the tree
 * is built.
 */
export function nativeBox(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  unresolved: Issue[],
): void {
  const style = element.style;
  const report = (property: string, reason: string) =>
    unresolved.push({
      property,
      text: `${property}: ${JSON.stringify(values[property]?.value)}`,
      reason,
    });
  const keyword = (property: string) => {
    const value = values[property];
    return value?.kind === "keyword" ? String(value.value) : undefined;
  };
  const framed = Object.keys(values).some(
    (property) =>
      /^(border|padding|outline|boxShadow)/.test(property) &&
      !(values[property]?.kind === "length" && Number(values[property]?.value) === 0),
  );

  // opacityCompositing
  const opacity = values.opacity?.kind === "number" ? Number(values.opacity.value) : 1;
  const perDraw = keyword("opacityCompositing") === "per-draw" && opacity < 1;
  element.removeAttribute("data-dui-draw-alpha");
  if (perDraw) {
    style.opacity = "";
    element.dataset.duiDrawAlpha = String(opacity);
  }
  let alpha = 1;
  for (let at: Element | null = element; at; at = at.parentElement) {
    const own = at instanceof HTMLElement ? at.dataset.duiDrawAlpha : undefined;
    if (own !== undefined) alpha *= Number(own);
  }
  if (alpha < 1) {
    const faded = (color: string) =>
      `color-mix(in srgb, ${color} ${(alpha * 100).toFixed(4)}%, transparent)`;
    for (const property of [
      "background-color",
      "border-top-color",
      "border-right-color",
      "border-bottom-color",
      "border-left-color",
      "outline-color",
      "text-decoration-color",
    ]) {
      const color = style.getPropertyValue(property);
      if (color) style.setProperty(property, faded(color));
    }
    // Inherited text color is already faded on the element that starts the fading.
    const color = style.getPropertyValue("color");
    if (perDraw) style.setProperty("color", faded(color || "currentcolor"));
    else if (color) style.setProperty("color", faded(color));
    const images =
      ["background-image", "box-shadow", "text-shadow", "filter"].some((property) => {
        const value = style.getPropertyValue(property);
        return value !== "" && value !== "none";
      }) || ["IMG", "SVG", "CANVAS", "VIDEO"].includes(element.tagName.toUpperCase());
    if (images)
      unresolved.push({
        property: "opacityCompositing",
        text: "opacityCompositing: per-draw",
        reason: "per-draw opacity of images, gradients and shadows is not written",
      });
  }

  // The shadow of a CSS box fades with the box.
  if (
    keyword("opacityCompositing") === "shadow-apart" &&
    opacity < 1 &&
    Number(values.elevation?.value ?? 0) > 0
  )
    unresolved.push({
      property: "opacityCompositing",
      text: "opacityCompositing: shadow-apart",
      reason: "the elevation shadow of a faded box is not written apart from it",
    });

  // subtreeFit
  const pixels = (property: string) => {
    const value = values[property];
    return value?.kind === "length" && value.unit === "px" ? Number(value.value) : undefined;
  };
  const fit = keyword("subtreeFit");
  if (fit !== undefined && fit !== "normal") {
    const width = pixels("width");
    const height = pixels("height");
    const children = [...element.childNodes].filter(
      (node) => node.nodeType !== Node.TEXT_NODE || (node.textContent ?? "").trim() !== "",
    );
    if (width === undefined || height === undefined || framed)
      report("subtreeFit", "only an unframed box sized in pixels is fitted");
    else if (children.length > 1 || (children[0] && !(children[0] instanceof HTMLElement)))
      report("subtreeFit", "only a box with exactly one child element is fitted");
    else {
      element.dataset.duiFit = `${fit} ${width} ${height}`;
      style.overflow = "visible";
    }
  } else element.removeAttribute("data-dui-fit");
  const parentFit = element.parentElement?.dataset.duiFit?.split(" ");
  if (parentFit) {
    const [kind, ow, oh] = [parentFit[0], Number(parentFit[1]), Number(parentFit[2])];
    const iw = pixels("width");
    const ih = pixels("height");
    const moved = ["marginTop", "marginLeft", "transform", "position"].some(
      (property) => property in values,
    );
    if (iw === undefined || ih === undefined || iw <= 0 || ih <= 0 || moved)
      report("subtreeFit", "the child needs a pixel width and height, no margin and no transform");
    else {
      const wider = ow / oh > iw / ih;
      let part: [number, number] = [iw, ih];
      let shown: [number, number] = [ow, oh];
      if (kind === "contain") shown = wider ? [(iw * oh) / ih, oh] : [ow, (ih * ow) / iw];
      else if (kind === "cover") part = wider ? [iw, (iw * oh) / ow] : [(ih * ow) / oh, ih];
      else if (kind === "fit-width") {
        if (wider) part = [iw, (iw * oh) / ow];
        else shown = [ow, (ih * ow) / iw];
      } else if (kind === "fit-height") {
        if (wider) shown = [(iw * oh) / ih, oh];
        else part = [(ih * ow) / oh, ih];
      } else if (kind === "none") {
        part = [Math.min(iw, ow), Math.min(ih, oh)];
        shown = part;
      } else if (kind === "scale-down") {
        shown = [iw, ih];
        if (shown[1] > oh) shown = [oh * (iw / ih), oh];
        if (shown[0] > ow) shown = [ow, ow / (iw / ih)];
      }
      const sx = shown[0] / part[0];
      const sy = shown[1] / part[1];
      const tx = (ow - shown[0]) / 2 - (sx * (iw - part[0])) / 2;
      const ty = (oh - shown[1]) / 2 - (sy * (ih - part[1])) / 2;
      style.transformOrigin = "0 0";
      style.transform = `matrix(${sx}, 0, 0, ${sy}, ${tx}, ${ty})`;
    }
  }

  // scrollEdgeEffect
  const edge = keyword("scrollEdgeEffect");
  const scrolls = ["overflowX", "overflowY"].some((property) =>
    ["auto", "scroll", "hidden"].includes(keyword(property) ?? ""),
  );
  if (edge === "hard") report("scrollEdgeEffect", "hard has no public definition of what it draws");
  else if (edge === "soft" && scrolls) {
    const decorated =
      framed || ["background", "fillLayers", "boxShadow"].some((property) => property in values);
    const length =
      values.scrollEdgeEffectLength?.kind === "length" ? pixels("scrollEdgeEffectLength") : 12;
    if (decorated) report("scrollEdgeEffect", "the box's own background or border would fade");
    else if (length === undefined)
      report("scrollEdgeEffectLength", "only pixel lengths are written");
    else if (element.isConnected) {
      const fade = (room: number, side: number) => {
        const full = Math.min(length, side / 2);
        const faded = full <= 0 ? 0 : full * Math.min(Math.max(room / full, 0), 1);
        return faded > 1 ? faded : 0;
      };
      const [width, height] = [element.clientWidth, element.clientHeight];
      const top = fade(element.scrollTop, height);
      const bottom = fade(element.scrollHeight - height - element.scrollTop, height);
      const left = fade(element.scrollLeft, width);
      const right = fade(element.scrollWidth - width - element.scrollLeft, width);
      if (top + bottom + left + right > 0) {
        const ramp = (to: string, start: number, end: number) =>
          `linear-gradient(to ${to}, transparent 0px, black ${start}px, black calc(100% - ${end}px), transparent 100%)`;
        style.setProperty(
          "mask-image",
          `${ramp("bottom", top, bottom)}, ${ramp("right", left, right)}`,
        );
        style.setProperty("mask-composite", "intersect");
      }
    }
  }

  // contentMirroring
  if (keyword("contentMirroring") === "rtl" && keyword("writingDirection") === "rtl") {
    // Android mirrors drawables only. A box draws none of its own unless it has fill layers
    // or a border image; its plain colors and its children look the same mirrored.
    if (element.tagName !== "IMG") {
      if (values.fillLayers || values.borderImage)
        report("contentMirroring", "only image content is mirrored");
    } else if (framed)
      report("contentMirroring", "a framed image is not mirrored inside its frame");
    else style.setProperty("scale", "-1 1");
  }
}
