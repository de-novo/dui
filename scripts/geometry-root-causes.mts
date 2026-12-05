export type Rect = {
  x: number;
  y: number;
  width: number;
  height: number;
};

export type GeometryInput = {
  key: string;
  actual: Rect;
  expected: Rect;
  parentKey?: string;
  previousSiblingKey?: string;
  actualParent?: Rect;
  expectedParent?: Rect;
  actualPreviousSibling?: Rect;
  expectedPreviousSibling?: Rect;
  independentParentFrame?: boolean;
};

export type GeometryClassification =
  | "within-threshold"
  | "root-cause"
  | "inherited-drift"
  | "unclassified";

export type ComparedGeometry = {
  actual: Rect;
  expected: Rect;
  deltas: Rect;
  maxAbsDelta: number;
};

export type ComparedOffset = {
  actual: Record<"x" | "y" | "xFromRight" | "yFromBottom", number>;
  expected: Record<"x" | "y" | "xFromRight" | "yFromBottom", number>;
  deltas: Record<"x" | "y" | "xFromRight" | "yFromBottom", number>;
  maxAbsDelta: number;
};

export type GeometryAnalysis = {
  key: string;
  parentKey?: string;
  previousSiblingKey?: string;
  deltas: Rect;
  maxAbsDelta: number;
  sizeMaxAbsDelta: number;
  positionMaxAbsDelta: number;
  localMaxAbsDelta: number;
  relativeToParent?: ComparedGeometry;
  previousSiblingOffset?: ComparedOffset;
  classification: GeometryClassification;
  parentWithinThreshold: boolean;
  previousSiblingWithinThreshold: boolean;
  independentParentFrame?: boolean;
};

function rectDelta(actual: Rect, expected: Rect): Rect {
  return {
    x: actual.x - expected.x,
    y: actual.y - expected.y,
    width: actual.width - expected.width,
    height: actual.height - expected.height,
  };
}

function maxAbs(values: number[]): number {
  return Math.max(...values.map((value) => Math.abs(value)));
}

function compareRect(actual: Rect, expected: Rect): ComparedGeometry {
  const deltas = rectDelta(actual, expected);
  return {
    actual,
    expected,
    deltas,
    maxAbsDelta: maxAbs([deltas.x, deltas.y, deltas.width, deltas.height]),
  };
}

function relativeRect(rect: Rect, parent: Rect): Rect {
  return {
    x: rect.x - parent.x,
    y: rect.y - parent.y,
    width: rect.width,
    height: rect.height,
  };
}

function siblingOffset(rect: Rect, sibling: Rect): ComparedOffset["actual"] {
  return {
    x: rect.x - sibling.x,
    y: rect.y - sibling.y,
    xFromRight: rect.x - (sibling.x + sibling.width),
    yFromBottom: rect.y - (sibling.y + sibling.height),
  };
}

function compareSiblingOffsets(
  actual: Rect,
  actualSibling: Rect,
  expected: Rect,
  expectedSibling: Rect,
): ComparedOffset {
  const actualOffset = siblingOffset(actual, actualSibling);
  const expectedOffset = siblingOffset(expected, expectedSibling);
  const deltas = {
    x: actualOffset.x - expectedOffset.x,
    y: actualOffset.y - expectedOffset.y,
    xFromRight: actualOffset.xFromRight - expectedOffset.xFromRight,
    yFromBottom: actualOffset.yFromBottom - expectedOffset.yFromBottom,
  };
  return {
    actual: actualOffset,
    expected: expectedOffset,
    deltas,
    maxAbsDelta: maxAbs([deltas.x, deltas.y, deltas.xFromRight, deltas.yFromBottom]),
  };
}

export function analyzeGeometry(inputs: GeometryInput[], threshold = 4): GeometryAnalysis[] {
  const analyses = inputs.map((input) => {
    const deltas = rectDelta(input.actual, input.expected);
    const relativeToParent =
      input.actualParent && input.expectedParent
        ? compareRect(
            relativeRect(input.actual, input.actualParent),
            relativeRect(input.expected, input.expectedParent),
          )
        : undefined;
    const previousSiblingOffset =
      input.actualPreviousSibling && input.expectedPreviousSibling
        ? compareSiblingOffsets(
            input.actual,
            input.actualPreviousSibling,
            input.expected,
            input.expectedPreviousSibling,
          )
        : undefined;
    const sizeMaxAbsDelta = maxAbs([deltas.width, deltas.height]);
    const xPositionDelta = relativeToParent ? relativeToParent.deltas.x : deltas.x;
    const yPositionDelta = relativeToParent ? relativeToParent.deltas.y : deltas.y;
    const xExplainedBySibling =
      previousSiblingOffset !== undefined &&
      Math.abs(previousSiblingOffset.deltas.xFromRight) <= threshold;
    const yExplainedBySibling =
      previousSiblingOffset !== undefined &&
      Math.abs(previousSiblingOffset.deltas.yFromBottom) <= threshold;
    const positionMaxAbsDelta = maxAbs([
      xExplainedBySibling ? 0 : xPositionDelta,
      yExplainedBySibling ? 0 : yPositionDelta,
    ]);
    return {
      key: input.key,
      parentKey: input.parentKey,
      previousSiblingKey: input.previousSiblingKey,
      deltas,
      maxAbsDelta: maxAbs([deltas.x, deltas.y, deltas.width, deltas.height]),
      sizeMaxAbsDelta,
      positionMaxAbsDelta,
      localMaxAbsDelta: Math.max(sizeMaxAbsDelta, positionMaxAbsDelta),
      relativeToParent,
      previousSiblingOffset,
      classification: "unclassified" as GeometryClassification,
      parentWithinThreshold: false,
      previousSiblingWithinThreshold: false,
      independentParentFrame: input.independentParentFrame,
    };
  });
  const byKey = new Map(analyses.map((analysis) => [analysis.key, analysis]));

  for (const analysis of analyses) {
    const parent = analysis.parentKey ? byKey.get(analysis.parentKey) : undefined;
    const sibling = analysis.previousSiblingKey
      ? byKey.get(analysis.previousSiblingKey)
      : undefined;
    const ownPositionOff = analysis.positionMaxAbsDelta > threshold;
    analysis.parentWithinThreshold = analysis.parentKey
      ? parent !== undefined &&
        parent.positionMaxAbsDelta <= threshold &&
        (!ownPositionOff || parent.sizeMaxAbsDelta <= threshold)
      : true;
    analysis.previousSiblingWithinThreshold = analysis.previousSiblingKey
      ? sibling !== undefined && sibling.maxAbsDelta <= threshold
      : true;

    const ownGeometryOff = analysis.localMaxAbsDelta > threshold;
    const pagePositionOff = maxAbs([analysis.deltas.x, analysis.deltas.y]) > threshold;
    const parentMoved =
      parent !== undefined &&
      (parent.positionMaxAbsDelta > threshold ||
        (ownPositionOff && parent.sizeMaxAbsDelta > threshold));
    const siblingOff = sibling !== undefined && sibling.maxAbsDelta > threshold;

    const parentReferenceUsable =
      analysis.parentWithinThreshold ||
      (analysis.independentParentFrame === true && parent?.classification === "root-cause");
    if (analysis.maxAbsDelta <= threshold && !ownGeometryOff) {
      analysis.classification = "within-threshold";
    } else if (ownGeometryOff && parentReferenceUsable && analysis.previousSiblingWithinThreshold) {
      analysis.classification = "root-cause";
    } else if (pagePositionOff && (!ownGeometryOff || parentMoved || siblingOff)) {
      analysis.classification = "inherited-drift";
    } else {
      analysis.classification = "unclassified";
    }
  }
  return analyses;
}
