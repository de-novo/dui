// Also embedded as standalone functions in render-page's classic script.
type Json = Record<string, any>;

/// A picture a drawing paints: its bitmap and the size it has of its own.
export type DrawingPicture = { image: CanvasImageSource; width: number; height: number };

/// The name of an archive file or element picture among the loaded ones.
export function drawingPictureKey(image: Json): string {
  return image.kind === "asset" ? `asset:${image.asset}` : `element:${image.element ?? ""}`;
}

/// Calls `visit` for each archive file and element a drawing paints, and for its content.
export function eachDrawingPicture(drawing: Json, visit: (image: Json) => void): void {
  const image = (data: Json | undefined) => {
    if (data?.kind === "drawing") eachDrawingPicture(data.drawing, visit);
    else if (data) visit(data);
  };
  const source = (data: Json | undefined) => {
    if (data?.kind === "image") image(data.image);
    if (data?.kind === "composite") {
      source(data.destination);
      source(data.source);
    }
  };
  for (const command of (drawing?.commands ?? []) as Json[]) {
    if (command.op === "content") visit({ kind: "content" });
    if (command.op === "image") image(command.image);
    source(command.paint?.source);
  }
}

/// The rectangle of an image command or image paint, with the picture's own size for an
/// absent side.
export function drawingPictureRect(c: Json, picture: DrawingPicture): number[] {
  const [, , w, h] = c.sourceRect ?? [0, 0, picture.width, picture.height];
  const width = c.width ?? w / (c.pixelsPerUnit ?? 1);
  const height = c.height ?? h / (c.pixelsPerUnit ?? 1);
  const [ax, ay] = c.anchor ?? [0, 0];
  return [c.x - ax * width, c.y - ay * height, width, height];
}

/// A picture as paint: every texel the bitmap of `ctx` reads, with the tiles written out.
export function drawingPattern(
  doc: Document,
  ctx: CanvasRenderingContext2D,
  c: Json,
  picture: DrawingPicture,
): CanvasPattern | undefined {
  const part = c.sourceRect ?? [0, 0, picture.width, picture.height];
  const [x, y, width, height] = drawingPictureRect(c, picture) as [number, number, number, number];
  const element = picture.image as HTMLCanvasElement & HTMLImageElement;
  const own = (element.naturalWidth || element.width) / picture.width;
  const size = [Math.round(part[2] * own), Math.round(part[3] * own)] as [number, number];
  const tile = doc.createElement("canvas");
  [tile.width, tile.height] = size;
  const into = tile.getContext("2d", { willReadFrequently: true });
  if (!into || !size[0] || !size[1]) return;
  into.drawImage(
    picture.image,
    part[0] * own,
    part[1] * own,
    part[2] * own,
    part[3] * own,
    0,
    0,
    ...size,
  );
  const texels = new DOMMatrix(c.matrix ?? [1, 0, 0, 1, 0, 0])
    .translate(x, y)
    .scale(width / size[0], height / size[1]);
  const back = ctx.getTransform().multiply(texels).inverse();
  const corners = [
    [0, 0],
    [ctx.canvas.width, 0],
    [0, ctx.canvas.height],
    [ctx.canvas.width, ctx.canvas.height],
  ].map(([px, py]) => back.transformPoint({ x: px!, y: py! }));
  const range = (values: number[]) =>
    [Math.floor(Math.min(...values)) - 2, Math.ceil(Math.max(...values)) + 2] as const;
  const [left, right] = range(corners.map((p) => p.x));
  const [top, bottom] = range(corners.map((p) => p.y));
  if ((right - left) * (bottom - top) > 1 << 24) throw new Error("too many tiles");
  const texel = (at: number, length: number, mode: string): number => {
    if (at >= 0 && at < length) return at;
    if (mode === "decal") return -1;
    if (mode === "pad") return at < 0 ? 0 : length - 1;
    const turn = Math.floor(at / length);
    const inside = at - turn * length;
    return mode === "reflect" && turn % 2 !== 0 ? length - 1 - inside : inside;
  };
  const from = new Uint32Array(into.getImageData(0, 0, ...size).data.buffer);
  const all = doc.createElement("canvas");
  [all.width, all.height] = [right - left, bottom - top];
  const pixels = new Uint32Array(all.width * all.height);
  for (let row = 0; row < all.height; row += 1) {
    const v = texel(top + row, size[1], c.tileY);
    for (let column = 0; column < all.width; column += 1) {
      const u = texel(left + column, size[0], c.tileX);
      if (u >= 0 && v >= 0) pixels[row * all.width + column] = from[v * size[0] + u]!;
    }
  }
  const bytes = new Uint8ClampedArray(pixels.buffer);
  all.getContext("2d")?.putImageData(new ImageData(bytes, all.width, all.height), 0, 0);
  const pattern = ctx.createPattern(all, "no-repeat");
  pattern?.setTransform(texels.translate(left, top));
  return pattern ?? undefined;
}

/// How a canvas reads pictures for `interpolation`.
export function drawingSmoothing(ctx: CanvasRenderingContext2D, interpolation = "low"): void {
  ctx.imageSmoothingEnabled = interpolation !== "none";
  if (interpolation !== "none") ctx.imageSmoothingQuality = interpolation as ImageSmoothingQuality;
}

/// The pixels a unit of a nested drawing takes when an image command draws it at `scale`.
export function drawnScale(c: Json, image: Json, scale: number): number {
  if (image.kind !== "drawing") return scale;
  const own = { image: undefined!, width: image.drawing.width, height: image.drawing.height };
  const [, , width, height] = drawingPictureRect(c, own) as [number, number, number, number];
  const [, , w, h] = c.sourceRect ?? [0, 0, own.width, own.height];
  return scale * Math.max(width / w, height / h);
}
