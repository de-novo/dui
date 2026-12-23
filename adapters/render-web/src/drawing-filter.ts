// Also embedded as standalone functions in render-page's classic script.
type Json = Record<string, any>;

/// The filter primitives of one filter of a layer, over the result named `from`: each a tag
/// and its attributes, the last of which gives `to`. `scale` is the pixels of a unit.
export function drawingFilterPrimitives(
  f: Json,
  from: string,
  to: string,
  scale: number,
): [string, Json][] {
  const alpha = (values: string, input: string, result: string): [string, Json] => [
    "feComponentTransfer",
    { in: input, result, alpha: values },
  ];
  const flood = (input: string, result: string): [string, Json][] => [
    [
      "feFlood",
      {
        "flood-color": f.color.slice(0, 7),
        "flood-opacity": String(parseInt(f.color.slice(7), 16) / 255),
        result: `${result}-ink`,
      },
    ],
    ["feComposite", { in: `${result}-ink`, in2: input, operator: "in", result }],
  ];
  if (f.kind === "blur") {
    const stdDeviation = `${f.stdDeviationX * scale} ${f.stdDeviationY * scale}`;
    return [["feGaussianBlur", { in: from, stdDeviation, result: to }]];
  }
  if (f.kind === "offset")
    return [["feOffset", { in: from, dx: f.dx * scale, dy: f.dy * scale, result: to }]];
  if (f.kind === "colorMatrix")
    return [
      ["feColorMatrix", { in: from, type: "matrix", values: f.values.join(" "), result: to }],
    ];
  if (f.kind === "alphaThreshold") {
    // `discrete` with 256 values picks one for each alpha of 8 bits.
    const table = Array.from({ length: 256 }, (_, at) =>
      at / 255 >= f.min && at / 255 <= f.max ? 1 : 0,
    );
    return [alpha(`discrete ${table.join(" ")}`, from, `${to}-in`), ...flood(`${to}-in`, to)];
  }
  // A shadow.
  const shape = f.inverted ? `${to}-out` : from;
  const cast = f.inverted ? `${to}-cast` : `${to}-shadow`;
  const under = f.above ? [from, `${to}-shadow`] : [`${to}-shadow`, from];
  return [
    ...(f.inverted ? [alpha("table 1 0", from, shape)] : []),
    ["feGaussianBlur", { in: shape, stdDeviation: f.stdDeviation * scale, result: `${to}-soft` }],
    ["feOffset", { in: `${to}-soft`, dx: f.dx * scale, dy: f.dy * scale, result: `${to}-moved` }],
    ...flood(`${to}-moved`, cast),
    ...(f.inverted
      ? [
          ["feComposite", { in: cast, in2: from, operator: "in", result: `${to}-shadow` }] as [
            string,
            Json,
          ],
        ]
      : []),
    f.only
      ? ["feOffset", { in: `${to}-shadow`, dx: 0, dy: 0, result: to }]
      : ["feComposite", { in: under[1], in2: under[0], operator: "over", result: to }],
  ];
}

/// The canvas `filter` of a layer: an SVG filter in the document with the layer's filters
/// in order, over the whole bitmap, as the HTML Standard lets a canvas filter name one.
export function drawingFilter(
  doc: Document,
  layer: Json,
  bitmap: HTMLCanvasElement,
  scale: number,
): string {
  if (!layer.filters?.length) return "none";
  const ns = "http://www.w3.org/2000/svg";
  const create = (parent: Element, tag: string, attributes: Json) => {
    const out = doc.createElementNS(ns, tag);
    for (const [name, value] of Object.entries(attributes)) out.setAttribute(name, String(value));
    parent.appendChild(out);
    return out;
  };
  const svg = create(doc.body, "svg", { width: 0, height: 0, style: "position:absolute" });
  const id = `dui-layer-filter-${doc.querySelectorAll("filter").length + 1}`;
  // What a shadow of the outside of the shapes takes from beyond the bitmap.
  const reach = (layer.filters as Json[]).reduce(
    (sum, f) => sum + (f.inverted ? 3 * f.stdDeviation + Math.hypot(f.dx, f.dy) : 0) * scale,
    0,
  );
  const filter = create(svg, "filter", {
    id,
    filterUnits: "userSpaceOnUse",
    primitiveUnits: "userSpaceOnUse",
    x: -reach,
    y: -reach,
    width: bitmap.width + 2 * reach,
    height: bitmap.height + 2 * reach,
    "color-interpolation-filters": layer.filterColorSpace === "srgb-linear" ? "linearRGB" : "sRGB",
  });
  let from = "SourceGraphic";
  (layer.filters as Json[]).forEach((f, index) => {
    const to = `f${index}`;
    for (const [tag, { alpha, ...attributes }] of drawingFilterPrimitives(f, from, to, scale)) {
      const primitive = create(filter, tag, attributes);
      if (alpha) {
        const [type, ...tableValues] = alpha.split(" ");
        create(primitive, "feFuncA", { type, tableValues: tableValues.join(" ") });
      }
    }
    from = to;
  });
  return `url(#${id})`;
}
