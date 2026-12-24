// The quarter turns and mirroring of `imageOrientation` (CSS Images 3 `image-orientation`:
// an angle, then `flip`), which Chrome no longer parses. The page draws a turned copy of the
// image and shows it in place of the original, so layout sizes the image as turned.

/** Turn clockwise `quarters` times, then mirror left to right. */
type ImageTurn = { quarters: number; flip: boolean };

/** The model words of a turn, and what each does to the stored pixels. */
export const IMAGE_TURNS: Record<string, ImageTurn> = {
  "rotate-90": { quarters: 1, flip: false },
  "rotate-180": { quarters: 2, flip: false },
  "rotate-270": { quarters: 3, flip: false },
  flip: { quarters: 0, flip: true },
  "flip-rotate-90": { quarters: 1, flip: true },
  "flip-rotate-180": { quarters: 2, flip: true },
  "flip-rotate-270": { quarters: 3, flip: true },
};

/**
 * The turn each Exif orientation (TIFF 6.0 tag 274) applies to the stored pixels to show the
 * image upright: 2 mirrors, 5 is the transpose and 7 the transverse.
 */
const EXIF_TURNS: Record<number, ImageTurn> = {
  1: { quarters: 0, flip: false },
  2: { quarters: 0, flip: true },
  3: { quarters: 2, flip: false },
  4: { quarters: 2, flip: true },
  5: { quarters: 1, flip: true },
  6: { quarters: 1, flip: false },
  7: { quarters: 3, flip: true },
  8: { quarters: 3, flip: false },
};

/** A linear map of the page plane, `[a, b, c, d]`: x' = a x + c y, y' = b x + d y. */
type TurnMap = [number, number, number, number];

function composeTurnMaps(one: TurnMap, other: TurnMap): TurnMap {
  const [a, b, c, d] = one;
  const [e, f, g, h] = other;
  return [a * e + c * f, b * e + d * f, a * g + c * h, b * g + d * h];
}

/** The map of a turn; y grows downwards, so a clockwise quarter takes x to y. */
function turnMap({ quarters, flip }: ImageTurn): TurnMap {
  let map: TurnMap = [1, 0, 0, 1];
  for (let quarter = 0; quarter < quarters; quarter += 1) map = composeTurnMaps([0, 1, -1, 0], map);
  return flip ? composeTurnMaps([-1, 0, 0, 1], map) : map;
}

/**
 * Shows `image` turned by the model word `turn`, applied to its stored pixels. Chrome hands
 * a canvas the image already upright by its Exif orientation, so the copy first undoes
 * `orientation`, the image's own (the model's `intrinsicOrientation` fact, 1 when absent).
 * The original source is kept, so a later turn starts from it again.
 */
export async function turnImage(
  image: HTMLImageElement,
  turn: string,
  orientation: number,
): Promise<void> {
  const wanted = IMAGE_TURNS[turn];
  const own = EXIF_TURNS[orientation] ?? EXIF_TURNS[1];
  if (!wanted || image.dataset.duiTurned === turn) return;
  if (image.dataset.duiSource === undefined) image.dataset.duiSource = image.src;
  else image.src = image.dataset.duiSource;
  await image.decode().catch(() => undefined);
  const width = image.naturalWidth;
  const height = image.naturalHeight;
  // The inverse of a turn's map is its transpose: the maps are orthogonal.
  const [a, b, c, d] = turnMap(own);
  const [e, f, g, h] = composeTurnMaps(turnMap(wanted), [a, c, b, d]);
  const canvas = document.createElement("canvas");
  canvas.width = e === 0 ? height : width;
  canvas.height = e === 0 ? width : height;
  const context = canvas.getContext("2d");
  if (!context || width === 0 || height === 0) return;
  context.setTransform(e, f, g, h, canvas.width / 2, canvas.height / 2);
  context.drawImage(image, -width / 2, -height / 2);
  image.src = canvas.toDataURL("image/png");
  image.dataset.duiTurned = turn;
  await image.decode().catch(() => undefined);
}

/**
 * Turns every image whose `data-dui-turn` asks for it, and shows the original again where
 * the turn went away. `orientation` reads an element's Exif orientation fact.
 */
export async function turnImages<Node, Scope>(
  entries: { element: Element; node: Node; scope: Scope }[],
  orientation: (node: Node, scope: Scope) => number,
): Promise<void> {
  for (const { element, node, scope } of entries) {
    if (!(element instanceof HTMLImageElement)) continue;
    const turn = element.dataset.duiTurn;
    if (turn) await turnImage(element, turn, orientation(node, scope));
    else if (element.dataset.duiSource !== undefined) {
      element.src = element.dataset.duiSource;
      delete element.dataset.duiSource;
      delete element.dataset.duiTurned;
    }
  }
}
