// Core Animation rectangles in the unit coordinate space of a layer's contents image, from
// (0, 0) to (1, 1): `contentsRect`, "a rectangle, in the unit coordinate space, that defines
// the portion of the layer's contents that should be used", and `contentsCenter`, "the
// rectangle that defines how the layer contents are scaled if the layer's contents are
// resized" (CALayer.h). The y axis of that space follows the layer's: down on iOS, and up on
// macOS unless the layer's geometry is flipped, as the replicator step reads it.

const EPSILON = 1e-9;
const share = (n) => ({ value: Number((n * 100).toFixed(6)) + 0, unit: "percent" });
const zero = (n) => Math.abs(n) <= EPSILON;

// The rectangle with its top measured from the top of the image, or nothing when it is not a
// rectangle inside the image.
function rectangle(value, yAxis) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return;
  const keys = Object.keys(value);
  if (keys.length !== 4 || !["x", "y", "width", "height"].every((key) => Number.isFinite(value[key]))) return;
  const { x, width, height } = value;
  const y = yAxis === "down" ? value.y : 1 - value.y - height;
  const inside = [x, y, width, height, 1 - x - width, 1 - y - height].every((n) => n >= -EPSILON);
  return inside ? { x, y, width, height } : undefined;
}

const whole = ({ x, y, width, height }) => zero(x) && zero(y) && zero(width - 1) && zero(height - 1);

/** `crop` gives the `imageCrop` view box of `contentsRect`; `slice` gives the `imageSlice` of
 * `contentsCenter`, whose edges outside the rectangle keep their size while it stretches. The
 * whole image, the default of both, cuts nothing. */
export function unitRect(value, unit, { aspect, yAxis }) {
  if (unit !== undefined) return;
  const rect = rectangle(value, yAxis);
  if (!rect) return;
  if (whole(rect)) return { kind: "keyword", value: "none" };
  const { x, y, width, height } = rect;
  if (aspect === "crop") {
    if (zero(width) || zero(height)) return;
    const xywh = { x: share(x), y: share(y), width: share(width), height: share(height) };
    return { kind: "clipShape", clips: [{ shape: { xywh } }] };
  }
  if (aspect !== "slice") return;
  const slice = { top: share(y), right: share(1 - x - width), bottom: share(1 - y - height), left: share(x) };
  return { kind: "imageSlice", slice, repeat: { x: "stretch", y: "stretch" } };
}
