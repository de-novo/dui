// Properties whose cell tables are still to be written. Each has a CSS counterpart, so it
// does not belong in `without-proof.ts`; until its table exists its cells report
// `not-implemented` and get no fixture. A property leaves this list when its table lands.

const PENDING: { group: string; properties: string[] }[] = [
  {
    group: "Shadows: the light that casts an elevation",
    properties: ["elevationLight"],
  },
  {
    group: "Layout: containment, fragmentation, multi-column, margin trim, embedded content",
    properties: [
      "embeddedContentSizing",
      "marginTrim",
      "balancedLineCount",
      "wrapShapeImageThreshold",
      // CSS writes it as the margins that grow a control's frame; the adapter does not yet.
      "minInteractiveSize",
    ],
  },
  {
    // A family shows only through its line metrics, which differ too little between the
    // families every machine has; it waits for a fixture font of metrics of its own.
    group: "Line strut font family",
    properties: ["lineStrutFontFamily"],
  },
  {
    group: "Strokes and edge cutouts",
    properties: [
      "pathTrimStart",
      "pathTrimEnd",
      "pathTrimOffset",
      "strokeAlignment",
      "strokeWaveAmplitude",
      "strokeWaveLength",
      "edgeCutoutEdge",
      "edgeCutoutCenter",
      "edgeCutoutRadius",
      "edgeCutoutMargin",
      "edgeCutoutFilletRadius",
      "edgeCutoutOffset",
    ],
  },
];

const pending = new Set(PENDING.flatMap((entry) => entry.properties));

/** Whether a property's table is still to be written. */
export function isPendingRow(property: string): boolean {
  return pending.has(property);
}
