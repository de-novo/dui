// Shared identity alignment for Chrome oracle measurements.
// The aligner uses ordered tree traversals and element identity evidence (tag, id,
// classes, attributes, text, depth, and static-document xpath) instead of assuming
// that the model and Chrome enumerations start at the same element.
import {
  isUnverifiedExecution,
  UNVERIFIED_EXECUTIONS,
  type UnverifiedExecution,
} from "../adapters/render-web/src/browser/unverified-executions.ts";

export type Json = Record<string, any>;

export type AlignmentElement = {
  ordinal: number;
  tag: string;
  depth: number;
  idAttribute?: string;
  testId?: string;
  classes: string[];
  attributes: Record<string, string>;
  ownText: string;
  innerText: string;
  xpath?: string;
  sourceKey?: string;
  model?: Json;
  chrome?: Json;
};

export type AlignmentPair = {
  modelIndex: number;
  chromeIndex: number;
  score: number;
  confidence: number;
  tagMatch: boolean;
  reasons: string[];
};

export type AlignmentResult = {
  mode: "identity" | "order";
  modelElements: number;
  chromeElements: number;
  paired: number;
  unpairedModel: number;
  unpairedChrome: number;
  tagMismatches: AlignmentPair[];
  lowConfidence: AlignmentPair[];
  meanConfidence: number;
  pairs: AlignmentPair[];
};

function normalizeText(text: unknown): string {
  return String(text ?? "")
    .replace(/\s+/g, " ")
    .trim();
}

export function literalValue(value: unknown): unknown {
  if (!value || typeof value !== "object" || Array.isArray(value)) return value;
  const expr = value as Json;
  if (expr.kind === "literal") return expr.value;
  return undefined;
}

/** How the rows of an unverified screen are told and counted. */
type UnverifiedRows = { rowReason: string; countKey: `unverified${string}` };

export const UNVERIFIED_ROWS = {
  // Application code received a layout answer nothing proves before settle (#922).
  "layout-read-unknown": {
    rowReason: "layout read unknown",
    countKey: "unverifiedLayoutReadUnknown",
  },
  // The document never became quiet (#1001).
  "never-settled-time-dependent": {
    rowReason: "never-settled time-dependent",
    countKey: "unverifiedNeverSettledTimeDependent",
  },
  // Work due inside the time states never ran (#1479).
  "timer-drain-incomplete": {
    rowReason: "timer drain incomplete",
    countKey: "unverifiedTimerDrainIncomplete",
  },
  "script-animation-unverified": {
    rowReason: "script animation not interpolated",
    countKey: "unverifiedScriptAnimation",
  },
  // The execution used random values no seed reaches.
  "random-values-unseeded": {
    rowReason: "random values without a seed",
    countKey: "unverifiedRandomValues",
  },
  "shadow-root-unresolved": {
    rowReason: "shadow root unresolved",
    countKey: "unverifiedShadowRoot",
  },
  "runtime-only-document-elements": {
    rowReason: "runtime-only document elements",
    countKey: "unverifiedRuntimeOnlyElements",
  },
  "dialog-presentation-unverified": {
    rowReason: "dialog presentation unverified",
    countKey: "unverifiedDialogPresentation",
  },
} as const satisfies Record<UnverifiedExecution, UnverifiedRows>;

export type UnverifiedCountKey = (typeof UNVERIFIED_ROWS)[UnverifiedExecution]["countKey"];

export type UnverifiedExecutionScreen = {
  reason: UnverifiedExecution;
  rowReason: string;
  countKey: UnverifiedCountKey;
};

/** `count` of each reason a screen can be unverified for, by its count key. */
export function unverifiedCounts(
  count: (rowReason: string) => number,
): Record<UnverifiedCountKey, number> {
  return Object.fromEntries(
    UNVERIFIED_EXECUTIONS.map((code) => {
      const { countKey, rowReason } = UNVERIFIED_ROWS[code];
      return [countKey, count(rowReason)];
    }),
  ) as Record<UnverifiedCountKey, number>;
}

/** The counts as the summary line of a comparison prints them. */
export function unverifiedCountsText(counts: Record<UnverifiedCountKey, number>): string {
  return UNVERIFIED_EXECUTIONS.map((code) => {
    const { countKey, rowReason } = UNVERIFIED_ROWS[code];
    return `unverified (${rowReason}) ${counts[countKey]}`;
  }).join("; ");
}

export type MeasurementColorScheme = "light" | "dark";

export type ReferenceColorScheme = {
  scheme: MeasurementColorScheme;
  source: "command-line" | "reference-record" | "reference-capture-default";
  detail: string;
};

export function measurementColorScheme(value: unknown): MeasurementColorScheme | undefined {
  return value === "light" || value === "dark" ? value : undefined;
}

function mediaFeatureColorScheme(value: unknown): MeasurementColorScheme | undefined {
  if (!Array.isArray(value)) return undefined;
  for (const feature of value) {
    if (!feature || typeof feature !== "object") continue;
    const record = feature as Json;
    if (record.name !== "prefers-color-scheme") continue;
    const scheme = measurementColorScheme(record.value);
    if (scheme) return scheme;
  }
  return undefined;
}

function recordedChromeColorScheme(chrome: Json): MeasurementColorScheme | undefined {
  return (
    measurementColorScheme(chrome.colorScheme) ??
    measurementColorScheme(chrome.capture?.colorScheme) ??
    mediaFeatureColorScheme(chrome.emulatedMediaFeatures) ??
    mediaFeatureColorScheme(chrome.capture?.emulatedMediaFeatures)
  );
}

/**
 * The colour scheme in which a Chrome reference was captured. Current measurement references do
 * not serialize the emulation input, but the capture harness always passes light; state that
 * known harness default instead of inferring anything from the project or host OS.
 */
export function chromeReferenceColorScheme(chrome: Json, override?: unknown): ReferenceColorScheme {
  const explicit = measurementColorScheme(override);
  if (explicit) {
    return {
      scheme: explicit,
      source: "command-line",
      detail: `--color-scheme ${explicit}`,
    };
  }
  const recorded = recordedChromeColorScheme(chrome);
  if (recorded) {
    return {
      scheme: recorded,
      source: "reference-record",
      detail: `the Chrome reference records prefers-color-scheme ${recorded}`,
    };
  }
  return {
    scheme: "light",
    source: "reference-capture-default",
    detail:
      "the Chrome reference does not record its emulated color scheme; measurement references are captured with prefers-color-scheme light",
  };
}

function stampedLayoutReadUnknown(node: Json): boolean {
  if (!node || typeof node !== "object") return false;
  if (node.kind === "element" && literalValue(node.props?.["data-dui-layout-read"]) === "unknown")
    return true;
  return (node.children ?? []).some((child: Json) => stampedLayoutReadUnknown(child));
}

/** Screen-level execution evidence that makes every oracle row unverified. A layout-read-tainted
 * document may put any node on a branch Chrome never takes; a never-settled combined document
 * keeps values that depend on where the drain bound fell. Missing animation samples can also affect later reads. Oracle comparisons
 * exclude every row: none is compared, within 4px, wrong or unresolved. */
export function unverifiedExecutionScreen(
  model: Json,
  component?: Json,
): UnverifiedExecutionScreen | undefined {
  const screen = (reason: UnverifiedExecution): UnverifiedExecutionScreen => ({
    reason,
    ...UNVERIFIED_ROWS[reason],
  });
  for (const diagnostic of model?.diagnostics ?? []) {
    if (isUnverifiedExecution(diagnostic?.code)) return screen(diagnostic.code);
  }
  if (stampedLayoutReadUnknown(component?.root)) return screen("layout-read-unknown");
  return undefined;
}

function textPart(part: Json): string {
  if (!part || typeof part !== "object") return "";
  if (part.kind === "literal") return String(part.value ?? "");
  if (part.kind === "text") return String(part.value ?? "");
  return "";
}

function directText(node: Json): string {
  return normalizeText(
    (node.children ?? [])
      .filter((child: Json) => child.kind === "text")
      .map((child: Json) => (child.parts ?? []).map(textPart).join(""))
      .join(" "),
  );
}

function allText(node: Json): string {
  const pieces: string[] = [];
  const visit = (current: Json) => {
    if (current.kind === "text") pieces.push((current.parts ?? []).map(textPart).join(""));
    for (const child of current.children ?? []) visit(child);
  };
  visit(node);
  return normalizeText(pieces.join(" "));
}

function stringAttribute(node: Json, name: string): string | undefined {
  const value = literalValue(node.props?.[name]);
  return typeof value === "string" && value ? value : undefined;
}

function classTokens(value: unknown): string[] {
  if (typeof value !== "string") return [];
  return [
    ...new Set(
      value
        .split(/\s+/)
        .map((item) => item.trim())
        .filter(Boolean),
    ),
  ];
}

function locationKey(location: Json | undefined): string | undefined {
  if (!location) return undefined;
  return [location.file, location.start, location.end].every((part) => part !== undefined)
    ? `${location.file}:${location.start}:${location.end}`
    : undefined;
}

function xpathForModelTree(root: Json): Map<Json, string> {
  const xpaths = new Map<Json, string>();
  const rootTag = String(root.tag ?? "").toLowerCase();
  if (rootTag !== "body" && rootTag !== "html") return xpaths;
  const walk = (node: Json, path: string) => {
    xpaths.set(node, path);
    const seen = new Map<string, number>();
    for (const child of node.children ?? []) {
      if (child.kind !== "element") continue;
      const tag = String(child.tag ?? "").toLowerCase();
      seen.set(tag, (seen.get(tag) ?? 0) + 1);
      walk(child, `${path}/${tag}[${seen.get(tag)}]`);
    }
  };
  if (rootTag === "body") walk(root, "/html[1]/body[1]");
  else walk(root, "/html[1]");
  return xpaths;
}

export function collectModelElements(root: Json): Json[] {
  const out: Json[] = [];
  const visit = (node: Json, parent: Json | null, depth: number) => {
    const isElement =
      node.kind === "element" || (typeof node.tag === "string" && Array.isArray(node.style));
    let nextParent = parent;
    let nextDepth = depth;
    if (isElement) {
      node.__parent = parent;
      node.__depth = depth;
      out.push(node);
      nextParent = node;
      nextDepth = depth + 1;
    }
    for (const child of node.children ?? []) visit(child, nextParent, nextDepth);
  };
  visit(root, null, 0);
  const xpaths = xpathForModelTree(root);
  for (const element of out) element.__xpath = xpaths.get(element);
  return out;
}

export function modelAlignmentElements(elements: Json[]): AlignmentElement[] {
  return elements.map((element, ordinal) => {
    const className = stringAttribute(element, "className") ?? stringAttribute(element, "class");
    const attributes: Record<string, string> = {};
    for (const [name, value] of Object.entries(element.props ?? {})) {
      const literal = literalValue(value);
      if (
        typeof literal === "string" ||
        typeof literal === "number" ||
        typeof literal === "boolean"
      )
        attributes[name] = String(literal);
    }
    return {
      ordinal,
      tag: String(element.tag ?? "").toLowerCase(),
      depth: Number(element.__depth ?? 0),
      idAttribute: stringAttribute(element, "id"),
      testId: stringAttribute(element, "data-testid"),
      classes: classTokens(className),
      attributes,
      ownText: directText(element),
      innerText: allText(element),
      xpath: element.__xpath,
      sourceKey: locationKey(element.location),
      model: element,
    };
  });
}

function chromeDepths(elements: Json[]): Map<number, number> {
  const out = new Map<number, number>();
  const stack: { depth: number; xpath: string }[] = [];
  for (const element of elements) {
    const xpath = String(element.xpath ?? "");
    const parts = xpath.split("/").filter(Boolean).length;
    const depth = Math.max(0, parts - 1);
    out.set(Number(element.index), depth);
    while (stack.length && !xpath.startsWith(`${stack.at(-1)?.xpath}/`)) stack.pop();
    stack.push({ depth, xpath });
  }
  return out;
}

export function chromeAlignmentElements(elements: Json[]): AlignmentElement[] {
  const depths = chromeDepths(elements);
  return elements.map((element, ordinal) => ({
    ordinal,
    tag: String(element.tag ?? "").toLowerCase(),
    depth: depths.get(Number(element.index)) ?? Number(element.depth ?? 0),
    idAttribute: element.id ?? element.attributes?.id ?? undefined,
    testId: element.attributes?.["data-testid"],
    classes: Array.isArray(element.classes)
      ? element.classes.map(String)
      : classTokens(element.attributes?.class),
    attributes: Object.fromEntries(
      Object.entries(element.attributes ?? {}).map(([key, value]) => [key, String(value)]),
    ),
    ownText: normalizeText(element.text?.own),
    innerText: normalizeText(element.text?.inner ?? element.text?.textContent),
    xpath: element.xpath,
    chrome: element,
  }));
}

function textScore(a: AlignmentElement, b: AlignmentElement): { score: number; reason?: string } {
  const pairs: [string, string, string][] = [
    [a.ownText, b.ownText, "own text"],
    [a.innerText, b.innerText, "text"],
  ];
  let best = { score: 0, reason: undefined as string | undefined };
  for (const [left, right, label] of pairs) {
    if (!left || !right) continue;
    if (left === right) {
      const score = left.length >= 3 ? 6 : 2;
      if (score > best.score) best = { score, reason: `${label} matches` };
    } else if (left.length >= 4 && right.includes(left)) {
      if (3 > best.score) best = { score: 3, reason: `${label} is contained` };
    } else if (right.length >= 4 && left.includes(right)) {
      if (3 > best.score) best = { score: 3, reason: `${label} contains` };
    }
  }
  return best;
}

function classEvidenceScore(
  a: AlignmentElement,
  b: AlignmentElement,
): { score: number; reason?: string } {
  if (!a.classes.length || !b.classes.length) return { score: 0 };
  const right = new Set(b.classes);
  const shared = a.classes.filter((item) => right.has(item));
  if (!shared.length) return { score: 0 };
  const rare = shared.filter(
    (item) =>
      !/^(flex|grid|block|inline|hidden|relative|absolute|fixed|w-full|h-full|text-sm|text-center)$/.test(
        item,
      ),
  );
  const score = Math.min(6, shared.length * 0.8 + rare.length * 1.5);
  return { score, reason: `classes ${shared.slice(0, 4).join(" ")}` };
}

const ATTRIBUTE_KEYS = [
  "role",
  "type",
  "href",
  "src",
  "alt",
  "placeholder",
  "aria-label",
  "for",
  "value",
];

export function pairEvidenceScore(
  a: AlignmentElement,
  b: AlignmentElement,
): { score: number; reasons: string[] } {
  const reasons: string[] = [];
  let score = a.tag === b.tag ? 2.5 : -9;
  if (a.tag === b.tag) reasons.push("tag");
  else reasons.push("tag mismatch");
  if (a.xpath && b.xpath && a.xpath === b.xpath) {
    score += 8;
    reasons.push("xpath");
  }
  if (a.idAttribute && b.idAttribute && a.idAttribute === b.idAttribute) {
    score += 9;
    reasons.push("id");
  }
  if (a.testId && b.testId && a.testId === b.testId) {
    score += 9;
    reasons.push("data-testid");
  }
  const classes = classEvidenceScore(a, b);
  if (classes.reason) {
    score += classes.score;
    reasons.push(classes.reason);
  }
  const text = textScore(a, b);
  if (text.reason) {
    score += text.score;
    reasons.push(text.reason);
  }
  let attributeScore = 0;
  const attributeNames: string[] = [];
  for (const key of ATTRIBUTE_KEYS) {
    if (a.attributes[key] && b.attributes[key] && a.attributes[key] === b.attributes[key]) {
      attributeScore += key === "href" || key === "src" ? 2.5 : 1.5;
      attributeNames.push(key);
    }
  }
  attributeScore = Math.min(5, attributeScore);
  if (attributeScore) {
    score += attributeScore;
    reasons.push(`attributes ${attributeNames.slice(0, 3).join(" ")}`);
  }
  const depthDelta = Math.abs(a.depth - b.depth);
  if (depthDelta) score -= Math.min(3, depthDelta) * 0.15;
  return { score, reasons };
}

function confidence(score: number, tagMatch: boolean): number {
  const raw = tagMatch ? score / 14 : score / 24;
  return Math.max(0, Math.min(1, raw));
}

function classFrequency(elements: AlignmentElement[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const element of elements) {
    for (const name of new Set(element.classes)) counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  return counts;
}

function independentIdentityEvidence(
  a: AlignmentElement,
  b: AlignmentElement,
  modelClasses: Map<string, number>,
  chromeClasses: Map<string, number>,
): boolean {
  if (a.xpath && b.xpath && a.xpath === b.xpath) return true;
  if (a.idAttribute && b.idAttribute && a.idAttribute === b.idAttribute) return true;
  if (a.testId && b.testId && a.testId === b.testId) return true;
  if (textScore(a, b).score >= 2) return true;
  for (const key of ATTRIBUTE_KEYS) {
    if (a.attributes[key] && b.attributes[key] && a.attributes[key] === b.attributes[key])
      return true;
  }
  const right = new Set(b.classes);
  return a.classes.some(
    (name) =>
      right.has(name) && (modelClasses.get(name) ?? 0) <= 3 && (chromeClasses.get(name) ?? 0) <= 3,
  );
}

/** The nearest preceding element with a smaller depth, per element, in document order. */
function parentIndices(elements: AlignmentElement[]): (number | undefined)[] {
  const parents: (number | undefined)[] = [];
  const stack: number[] = [];
  elements.forEach((element, index) => {
    while (stack.length && elements[stack[stack.length - 1]].depth >= element.depth) stack.pop();
    parents.push(stack.length ? stack[stack.length - 1] : undefined);
    stack.push(index);
  });
  return parents;
}

function estimatedDepthOffset(model: AlignmentElement[], chrome: AlignmentElement[]): number {
  if (!model.length || !chrome.length) return 0;
  const root = { ...model[0], depth: 0 };
  let best: { score: number; offset: number } | null = null;
  for (const candidate of chrome.slice(0, 50)) {
    const evidence = pairEvidenceScore(root, { ...candidate, depth: 0 });
    if (candidate.tag !== model[0].tag || evidence.score <= 2.5) continue;
    const offset = candidate.depth - model[0].depth;
    if (!best || evidence.score > best.score) best = { score: evidence.score, offset };
  }
  return best?.offset ?? 0;
}

export function alignOrder(model: AlignmentElement[], chrome: AlignmentElement[]): AlignmentResult {
  const paired = Math.min(model.length, chrome.length);
  const pairs: AlignmentPair[] = [];
  for (let index = 0; index < paired; index += 1) {
    const evidence = pairEvidenceScore(model[index], chrome[index]);
    const tagMatch = model[index].tag === chrome[index].tag;
    pairs.push({
      modelIndex: index,
      chromeIndex: index,
      score: evidence.score,
      confidence: confidence(evidence.score, tagMatch),
      tagMatch,
      reasons: evidence.reasons,
    });
  }
  return alignmentResult("order", model.length, chrome.length, pairs);
}

export function alignIdentity(
  model: AlignmentElement[],
  chrome: AlignmentElement[],
): AlignmentResult {
  const rows = model.length;
  const columns = chrome.length;
  if (!rows || !columns) return alignmentResult("identity", rows, columns, []);
  const depthOffset = estimatedDepthOffset(model, chrome);
  const alignedChrome = chrome.map((element) => ({
    ...element,
    depth: element.depth - depthOffset,
  }));
  const gap = -2.2;
  const dp = Array.from({ length: (rows + 1) * (columns + 1) }, () => 0);
  const trace = Array.from({ length: (rows + 1) * (columns + 1) }, () => 0);
  const at = (i: number, j: number) => i * (columns + 1) + j;
  for (let i = 1; i <= rows; i += 1) {
    dp[at(i, 0)] = dp[at(i - 1, 0)] + gap;
    trace[at(i, 0)] = 1;
  }
  for (let j = 1; j <= columns; j += 1) {
    dp[at(0, j)] = dp[at(0, j - 1)] + gap;
    trace[at(0, j)] = 2;
  }
  const modelClassFrequency = classFrequency(model);
  const chromeClassFrequency = classFrequency(chrome);
  const scores = Array.from({ length: rows * columns }, () => 0);
  for (let i = 0; i < rows; i += 1)
    for (let j = 0; j < columns; j += 1)
      scores[i * columns + j] = pairEvidenceScore(model[i], alignedChrome[j]).score;
  for (let i = 1; i <= rows; i += 1) {
    for (let j = 1; j <= columns; j += 1) {
      const pair = dp[at(i - 1, j - 1)] + scores[(i - 1) * columns + j - 1];
      const skipModel = dp[at(i - 1, j)] + gap;
      const skipChrome = dp[at(i, j - 1)] + gap;
      let best = pair;
      let direction = 0;
      if (skipModel > best) {
        best = skipModel;
        direction = 1;
      }
      if (skipChrome > best) {
        best = skipChrome;
        direction = 2;
      }
      dp[at(i, j)] = best;
      trace[at(i, j)] = direction;
    }
  }
  const pairs: AlignmentPair[] = [];
  const candidates: { pair: AlignmentPair; independentIdentity: boolean }[] = [];
  let i = rows;
  let j = columns;
  while (i > 0 || j > 0) {
    const direction = trace[at(i, j)];
    if (direction === 0 && i > 0 && j > 0) {
      const a = model[i - 1];
      const b = chrome[j - 1];
      const evidence = pairEvidenceScore({ ...a, depth: a.depth + depthOffset }, b);
      const tagMatch = a.tag === b.tag;
      const value = confidence(evidence.score, tagMatch);
      // Sequence alignment may propose same-tag pairs joined only by ubiquitous utility
      // classes. Those pairs are sequence hypotheses, not oracle identities; without an
      // independent anchor they must stay unpaired instead of producing false style verdicts.
      const independentIdentity = independentIdentityEvidence(
        { ...a, depth: a.depth + depthOffset },
        b,
        modelClassFrequency,
        chromeClassFrequency,
      );
      if ((tagMatch && evidence.score > 1.2) || (!tagMatch && evidence.score > 4)) {
        candidates.push({
          pair: {
            modelIndex: i - 1,
            chromeIndex: j - 1,
            score: evidence.score,
            confidence: value,
            tagMatch,
            reasons: evidence.reasons,
          },
          independentIdentity,
        });
      }
      i -= 1;
      j -= 1;
    } else if (direction === 1 && i > 0) i -= 1;
    else if (j > 0) j -= 1;
    else break;
  }
  candidates.reverse();
  // A candidate without independent identity evidence is still a valid oracle pair when it is
  // structurally consistent: same tag, and its parent in each document is itself an accepted
  // pair. That keeps anchorless children of anchored containers comparable while rejecting
  // sequence-alignment pairs that cross unrelated subtrees (their parents are not paired).
  const modelParents = parentIndices(model);
  const chromeParents = parentIndices(chrome);
  const accepted = new Map<number, number>();
  for (const { pair, independentIdentity } of candidates) {
    const modelParent = modelParents[pair.modelIndex];
    const chromeParent = chromeParents[pair.chromeIndex];
    const structural =
      pair.tagMatch &&
      modelParent !== undefined &&
      chromeParent !== undefined &&
      accepted.get(modelParent) === chromeParent;
    if (!independentIdentity && !structural) continue;
    accepted.set(pair.modelIndex, pair.chromeIndex);
    pairs.push(
      independentIdentity
        ? pair
        : { ...pair, reasons: [...pair.reasons, "structural parent pair"] },
    );
  }
  return alignmentResult("identity", rows, columns, pairs);
}

function alignmentResult(
  mode: "identity" | "order",
  modelElements: number,
  chromeElements: number,
  pairs: AlignmentPair[],
): AlignmentResult {
  const tagMismatches = pairs.filter((pair) => !pair.tagMatch);
  const lowConfidence = pairs.filter((pair) => pair.confidence < 0.28);
  return {
    mode,
    modelElements,
    chromeElements,
    paired: pairs.length,
    unpairedModel: modelElements - pairs.length,
    unpairedChrome: chromeElements - pairs.length,
    tagMismatches,
    lowConfidence,
    meanConfidence: pairs.length
      ? pairs.reduce((sum, pair) => sum + pair.confidence, 0) / pairs.length
      : 0,
    pairs,
  };
}

export function alignElements(
  model: AlignmentElement[],
  chrome: AlignmentElement[],
  mode: "identity" | "order" = "identity",
): AlignmentResult {
  return mode === "order" ? alignOrder(model, chrome) : alignIdentity(model, chrome);
}

export function bodySubtreeElements(chrome: Json, includeBody = true): Json[] {
  const elements = chrome.elements ?? [];
  const body = elements.find((element: Json) => element.tag === "body");
  if (!body) return elements;
  const prefix = `${body.xpath}/`;
  return elements.filter(
    (element: Json) =>
      (includeBody && element.xpath === body.xpath) ||
      String(element.xpath ?? "").startsWith(prefix),
  );
}

export function chromeParentMap(chrome: Json): Map<number, Json> {
  const out = new Map<number, Json>();
  const stack: Json[] = [];
  for (const element of chrome.elements ?? []) {
    const depth =
      String(element.xpath ?? "")
        .split("/")
        .filter(Boolean).length - 1;
    while (stack.length) {
      const parentDepth =
        String(stack.at(-1)?.xpath ?? "")
          .split("/")
          .filter(Boolean).length - 1;
      if (parentDepth < depth) break;
      stack.pop();
    }
    if (stack.length) out.set(Number(element.index), stack[stack.length - 1]);
    stack.push(element);
  }
  return out;
}
