// The picture of a Core Animation particle: which part of it is drawn and how it is read.

// CALayerContentsFilter.
const READS = { linear: "low", nearest: "none", trilinear: "medium" };

const isRect = (rect) => Array.isArray(rect) && rect.length === 4 && rect.every(Number.isFinite) && rect[2] > 0 && rect[3] > 0;

/** The model's picture, or undefined when its file or a part of its description is not known. */
export function imageSource({ asset }, { contentsRect = [0, 0, 1, 1], magnificationFilter = "linear", minificationFilter = "linear", pixels }) {
  const [enlarged, reduced] = [READS[magnificationFilter], READS[minificationFilter]];
  if (typeof asset !== "string" || !isRect(contentsRect) || !enlarged || !reduced) return;
  // Enlarged, a picture with smaller copies is read as one without.
  const larger = enlarged === "medium" ? "low" : enlarged;
  const isWhole = contentsRect.every((part, at) => part === [0, 0, 1, 1][at]);
  return {
    image: { kind: "asset", asset },
    ...(!isWhole && { part: contentsRect }),
    ...(larger !== reduced && { pixels }),
    ...(larger !== "low" && { enlarged: larger }),
    ...(reduced !== "low" && { reduced }),
  };
}
