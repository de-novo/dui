// Public, static evidence only. No source files, application scripts or runtime state.
export type ComparisonFrame = {
  width: number;
  height: number;
  original: string;
  originalSha256: string;
  visible: number;
  nodes: number;
  buildSha256: string;
  initialHtmlSha256: string;
  reconstruction: null | {
    source: "project-map" | "served-document";
    image: string;
    imageSha256: string;
    modelSha256: string;
    rendererSha256: string;
    duiVersion: string;
    mode: "execute" | "static";
    changedPixels: number;
    unknownLayoutReads: number;
    unresolved: number;
    placeholders: number;
    sourceComponents: number;
    sourceScreens: number;
    sourceSlots: number;
  };
  reason?: string;
};

export type Comparison = {
  name: string;
  project: string;
  commit: string;
  stack: string;
  route: string;
  locale: string;
  colorScheme: string;
  reducedMotion: boolean;
  trackedChanges: number;
  trackedDiffSha256: string | null;
  frames: ComparisonFrame[];
};
