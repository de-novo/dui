// The worker owns the bytes, live picture tree and realm. Rust consumes
// their values and returns an outcome plus three numbers for the host.
import { height, width } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { images, putUnits, rules } from "../worker-rules.mts";

// Capture the host operation before the client can replace element methods.
const matches = window.Element.prototype.matches;

function result() {
  return new Float64Array(rules.memory.buffer, rules.dui_image_result(), 3);
}

export function inspectImage(
  bytes: Uint8Array,
  type: string | null | undefined,
  density: number,
  local = false,
) {
  const address = rules.dui_image_bytes(bytes.length);
  if (!address) throw new RangeError("Image buffer unavailable");
  new Uint8Array(rules.memory.buffer, address, bytes.length).set(bytes);
  putUnits(type ?? "");
  const status = rules.dui_image_header(local, density);
  if (status === images.REJECTED) return { failed: true, reason: "not-an-image" };
  if (status !== images.DIMENSIONS) return { loaded: true, dimensions: null };
  const [width, height, orientation] = result();
  return {
    loaded: true,
    dimensions: { width, height, ...(orientation === 1 ? {} : { orientation }) },
  };
}

interface ImageInput {
  src: string;
  srcset: string;
  sizes: string;
  view: Window;
}

export function selectImageSource(element: HTMLImageElement, state: ImageInput) {
  const { src, srcset, sizes, view } = state;
  const precedingSource = matches.call(element, "picture > source[srcset] ~ img");
  const dpr = window.devicePixelRatio;
  const connected = element.isConnected;
  // Read all live properties before touching the shared string buffer.
  const values = src + srcset + sizes;
  putUnits(values);
  const status = rules.dui_image_select(
    src.length,
    srcset.length,
    typeof dpr === "number" ? dpr : NaN,
    width,
    height,
    connected,
    view === window,
    precedingSource,
  );
  if (status === images.MISSING) return { status: "missing" };
  if (status === images.UNKNOWN) return { status: "unknown" };
  const [density, start, end] = result();
  return { status: "selected", url: values.slice(start, end), density };
}
