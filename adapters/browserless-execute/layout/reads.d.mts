// Live handles and wire records exchanged by past-reads.mts.
export type Box = {
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  hidden?: boolean;
  sizeOnly?: boolean;
  inline?: boolean;
  clientWidth?: number;
  clientHeight?: number;
  clientLeft?: number;
  clientTop?: number;
  offsetWidth?: number;
  offsetHeight?: number;
  offsetLeft?: number;
  offsetTop?: number;
  scrollWidth?: number;
  scrollHeight?: number;
  viewportScrollWidth?: number;
  viewportScrollHeight?: number;
  viewportRootClientArea?: boolean;
  viewportAnchored?: boolean;
  insideScrollport?: boolean;
  visualX?: number;
  visualY?: number;
  visualWidth?: number;
  visualHeight?: number;
  visualRectRequired?: boolean;
  visualStatus?: string;
  initialVisual?: number[];
  pageExtent?: number;
  rectSize?: { width?: number; height?: number };
  scrollFlow?: unknown;
  resize?: Partial<
    Record<
      | "contentWidth"
      | "contentHeight"
      | "paddingLeft"
      | "paddingTop"
      | "borderWidth"
      | "borderHeight",
      number
    >
  >;
};

export type PriorWrite = {
  property: string;
  afterRead: number;
  precedingNonFiniteRead: number | null;
};

export type Lookup = {
  element: Element;
  xpath: string;
  registration?: number;
  disconnected?: true;
  deliveryTime?: boolean;
  measuredAtRead?: boolean;
  metricAtRead?: unknown;
  intersection?: boolean;
  afterResize?: boolean;
  textRun?: unknown;
};

export type SettledLookup = Omit<Lookup, "element" | "afterResize"> & {
  settledXpath: string | null;
};

export type Feedback = {
  round: number;
  boxes: Record<string, Box>;
  lookups: (SettledLookup | null)[];
  readTime?: {
    index?: number;
    box?: Box;
    pair?: boolean;
    api?: string;
    xpath?: string;
    digest?: string;
    unknownPrefix?: { api?: string; xpath?: string }[];
    previousBox?: Box;
    previousXpath?: string;
    priorWrites?: PriorWrite[];
  };
  rectanglePaths?: string[];
  compactFeedback?: boolean;
  followRectangleReads?: boolean;
  asksForLayouts?: boolean;
  movedMetrics?: string[];
  movedIntersections?: string[];
  probeTexts?: string[];
  probePaths?: string[];
};

type Context = {
  pendingReason?: unknown;
  deliveryTime?: boolean;
  readTime?: boolean;
  metricUnavailable?: unknown;
};

export type Found = Context & {
  key: string;
  box?: Box | null;
  probe?: boolean;
  lookupIndex?: number;
  repeatOf?: number;
  repeatable?: boolean;
  disconnected?: boolean;
  rectSize?: Box["rectSize"];
  flowRead?: boolean;
  /** The box at the path of this read is of another moment, so it is no answer. */
  refused?: boolean;
};

export type Read = Context & {
  replayProbe?: boolean;
  api: string;
  xpath: string;
  status: string;
  answer?: unknown;
  repeatOf?: number;
  settledXpath?: string | null;
};

export type Sample = {
  read: Read;
  lookupIndex?: number;
  repeatOf?: number;
};

export type LiveGeometry = {
  currentRectangle(
    element: Element,
    key: string,
    purpose: "clientSize" | "flow" | "rectangle",
  ): Box | null | undefined;
  readonly hasElementScroll: boolean;
  readonly scrollStyleRevision: number;
  viewportScroll: { x: number; y: number };
};

export type LiveEvidence = {
  intersectionEvidence(): unknown;
  dimensionWriteEvidence(): unknown;
  hasElementScroll: boolean;
  unresolvedScrolls: number;
  deliverySnapshot: unknown;
  rectangleMisses: unknown;
};

export type MeasurementSnapshot = {
  measurementReadCount: number;
  measurementReadsTruncated: number;
  viewportScrollReads: unknown;
  intersections: unknown;
  boxLookupCount: number;
  unresolvedScrolls: number;
  elementScrollMoved: boolean;
  pendingResizes: number;
  deliverySnapshot: unknown;
  dimensionWrites: unknown;
  nonFiniteAnswers: unknown;
  rectangleMisses: unknown;
};
