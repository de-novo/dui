/**
 * Strokes the browser has no property for, written as the plain SVG that draws them, so
 * the reference comes from the browser's own geometry and not from dui's:
 *
 * - `strokeAlignment` `-1` (inside) and `1` (outside): the stroke twice as wide, centred on
 *   the outline, clipped to the outline for the inside and masked by it for the outside
 *   (the construction the SVG Strokes draft gives for `stroke-alignment`);
 * - `strokeWaveAmplitude` and `strokeWaveLength`: every point of the outline moved along
 *   its normal by `amplitude · sin(2π s / wavelength)`, `s` the distance along the outline
 *   the browser measures (`getTotalLength`, `getPointAtLength`), at 96 points a period.
 *   The lengths come as CSS text in any unit and are resolved on the element.
 *
 * The renderer marks the element with `data-dui-stroke-align`, `data-dui-wave-amplitude`
 * and `data-dui-wave-length`; this pass hides the element's own stroke with a page rule
 * and adds a sibling that draws it. It runs after every style pass and replaces its
 * earlier siblings.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function drawStrokesApart(root: ParentNode): void {
  const SVG = "http://www.w3.org/2000/svg";
  // A CSS length in pixels on the element: `text-indent` computes any length absolute and,
  // unlike `outline-offset`, keeps its fraction of a pixel.
  const pixels = (element: SVGElement, css: string | undefined): number => {
    if (css === undefined) return Number.NaN;
    const before = element.style.getPropertyValue("text-indent");
    element.style.setProperty("text-indent", css);
    const out = Number.parseFloat(getComputedStyle(element).textIndent);
    element.style.setProperty("text-indent", before);
    return out;
  };
  // How far the outside mask reaches past the outline, in user units.
  const REACH = 10000;
  if (!document.getElementById("dui-apart-strokes")) {
    const rule = document.createElement("style");
    rule.id = "dui-apart-strokes";
    rule.textContent = "[data-dui-stroke-hidden] { stroke: none !important; }";
    document.head.append(rule);
  }
  for (const old of root.querySelectorAll("[data-dui-apart-stroke]")) old.remove();
  const marked = root.querySelectorAll<SVGGeometryElement>(
    "[data-dui-stroke-align], [data-dui-wave-amplitude]",
  );
  let next = 0;
  for (const element of marked) {
    element.removeAttribute("data-dui-stroke-hidden");
    const computed = getComputedStyle(element);
    if (computed.stroke === "none" || typeof element.getTotalLength !== "function") continue;
    const width = Number.parseFloat(computed.strokeWidth) || 1;
    const bare = (): SVGElement => {
      const copy = element.cloneNode(false) as SVGElement;
      copy.removeAttribute("id");
      for (const key of Object.keys(copy.dataset)) delete copy.dataset[key];
      return copy;
    };
    const group = document.createElementNS(SVG, "g");
    group.setAttribute("data-dui-apart-stroke", "");
    const side = element.dataset.duiStrokeAlign;
    const amplitude = pixels(element, element.dataset.duiWaveAmplitude);
    const wavelength = pixels(element, element.dataset.duiWaveLength);
    if (side === "inside" || side === "outside") {
      const id = `dui-apart-stroke-${next++}`;
      const holder = document.createElementNS(SVG, side === "inside" ? "clipPath" : "mask");
      holder.id = id;
      const outline = bare();
      outline.removeAttribute("transform");
      outline.style.stroke = "none";
      if (side === "outside") {
        holder.setAttribute("maskUnits", "userSpaceOnUse");
        for (const [name, value] of [
          ["x", -REACH],
          ["y", -REACH],
          ["width", 2 * REACH],
          ["height", 2 * REACH],
        ] as const)
          holder.setAttribute(name, String(value));
        const all = document.createElementNS(SVG, "rect");
        for (const [name, value] of [
          ["x", -REACH],
          ["y", -REACH],
          ["width", 2 * REACH],
          ["height", 2 * REACH],
        ] as const)
          all.setAttribute(name, String(value));
        all.setAttribute("fill", "white");
        outline.style.fill = "black";
        holder.append(all, outline);
      } else {
        outline.style.clipRule = computed.fillRule;
        holder.append(outline);
      }
      const stroke = bare();
      stroke.style.fill = "none";
      stroke.style.stroke = computed.stroke;
      stroke.style.strokeWidth = String(2 * width);
      stroke.setAttribute(side === "inside" ? "clip-path" : "mask", `url(#${id})`);
      group.append(holder, stroke);
    } else if (amplitude > 0 && wavelength > 0) {
      // 96 straight segments a period: their chords stay within 0.0005 amplitudes of the
      // sine at any wavelength, and the points are where a period's 96ths fall.
      const length = element.getTotalLength();
      const step = wavelength / 96;
      const steps = Math.ceil(length / step);
      if (steps > 100000) continue;
      const points: string[] = [];
      for (let index = 0; index <= steps; index++) {
        const s = Math.min(index * step, length);
        const at = element.getPointAtLength(s);
        const before = element.getPointAtLength(Math.max(0, s - 0.01));
        const after = element.getPointAtLength(Math.min(length, s + 0.01));
        const dx = after.x - before.x;
        const dy = after.y - before.y;
        const norm = Math.hypot(dx, dy) || 1;
        // The normal turns the direction a quarter turn clockwise in y-down space.
        const offset = amplitude * Math.sin((2 * Math.PI * s) / wavelength);
        points.push(`${at.x + (-dy / norm) * offset} ${at.y + (dx / norm) * offset}`);
      }
      const wave = document.createElementNS(SVG, "path");
      wave.setAttribute("d", `M${points.join("L")}`);
      const transform = element.getAttribute("transform");
      if (transform) wave.setAttribute("transform", transform);
      for (const property of [
        "stroke",
        "stroke-width",
        "stroke-opacity",
        "stroke-linecap",
        "stroke-linejoin",
        "stroke-miterlimit",
        "stroke-dasharray",
        "stroke-dashoffset",
      ])
        wave.style.setProperty(property, computed.getPropertyValue(property));
      wave.style.fill = "none";
      group.append(wave);
    } else continue;
    // The copies took the computed values; the rule now hides only the element's own.
    element.setAttribute("data-dui-stroke-hidden", "");
    element.after(group);
  }
}
