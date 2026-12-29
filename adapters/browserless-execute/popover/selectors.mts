// `:popover-open` in selectors. jsdom's own matcher does all that contains no such condition.
import { isElement } from "../host/node-type.mts";
import { rules, putUnits, popover as p, popoverSubjects } from "../worker-rules.mts";
// @ts-expect-error jsdom does not publish its selector matcher.
import cssSelectorMatcher from "jsdom/lib/jsdom/living/css/match/selector.js";
import { asWrapper, popoverOpen } from "./state.mts";
import { descendantElements, elementChildren } from "./tree.mts";

// jsdom hands the callbacks parsed selector units and live implementation
// nodes. Keep these references in the realm, including shadow hosts and slots.
type Candidate = Element & {
  _ownerDocument?: Document;
  _shadowRoot?: ShadowRoot;
  _assignedSlot?: Candidate;
  element?: Candidate;
};
type Root = Node & { _host?: Candidate; host?: Candidate };
interface Options {
  inclusive?: boolean;
  limits?: Node[];
  all?: boolean;
  first?: boolean;
  includeSubtrees?: boolean;
  ignoreDefaultNamespace?: boolean;
}
interface Context {
  root?: Root;
  namespaces?: Map<string, string>;
  quirksMode?: boolean;
  scopes?: Options & { roots?: Root[] };
  parts?: { host: Candidate; names: Set<string> }[];
}
interface Selector {
  kind: string;
  units: Compound[];
  relative?: boolean;
}
interface Compound {
  combinator?: unknown;
  subclasses?: Pseudo[];
  pseudos?: Pseudo[] | null;
}
interface Pseudo {
  kind: string;
  name?: string;
  value: unknown;
  classes?: Pseudo[];
}
type Match = (
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
) => Selector | Selector[] | null;
type Trees = (
  trees: Root[],
  selectors: Selector[],
  context: Context,
  options: Options,
) => Candidate | Candidate[] | null;
const originalMatchElementAgainstSelectors: Match = cssSelectorMatcher.matchElementAgainstSelectors;
const originalMatchTreesAgainstSelectors: Trees = cssSelectorMatcher.matchTreesAgainstSelectors;
const originalMatchPseudoElementAgainstSelectors: Match =
  cssSelectorMatcher.matchPseudoElementAgainstSelectors;
const originalMatchPartElementAgainstSelectors: Match =
  cssSelectorMatcher.matchPartElementAgainstSelectors;
const originalMatchSlottedElementAgainstSelectors: Match =
  cssSelectorMatcher.matchSlottedElementAgainstSelectors;

function isPopoverOpen({ kind, name, value }: Pseudo): boolean {
  if (typeof kind !== "string" || typeof value !== "string" || name !== undefined) return false;
  // A value of any length can stand in an attribute selector.
  if (kind.length + value.length >= p.TOKEN_UNITS) return false;
  putUnits(`${kind}\0${value}`);
  return !!rules.dui_popover_condition();
}
// jsdom does not change a parsed selector, so each part is searched once.
const searched = new WeakMap<object, boolean>();
function containsPopoverPseudo(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  let found = searched.get(value);
  if (found === undefined) searched.set(value, (found = search(value, new Set())));
  return found;
}
function search(value: unknown, seen: Set<unknown>): boolean {
  if (!value || typeof value !== "object" || seen.has(value)) return false;
  if (isPopoverOpen(value as Pseudo)) return true;
  seen.add(value);
  return Object.values(value).some((entry) => search(entry, seen));
}
function hostOfRoot(root: Root | undefined) {
  return root?._host ?? root?.host ?? null;
}
function isHost(element: Candidate, context: Context) {
  return element === hostOfRoot(context.root);
}
function normalizeContext(element: Candidate, context: Context = {}) {
  if (
    context.root !== undefined &&
    context.namespaces !== undefined &&
    context.quirksMode !== undefined
  )
    return context;
  const document = element?._ownerDocument ?? element?.ownerDocument;
  return {
    namespaces: new Map(),
    root: element.getRootNode(),
    quirksMode: document?.compatMode === "BackCompat",
    ...context,
  };
}
function normalizeOptions(context: Context, options: Options = {}) {
  return {
    inclusive: context.scopes?.inclusive ?? false,
    limits: context.scopes?.limits,
    ...options,
  };
}
function selectorForCompound(compound: Compound) {
  return [{ kind: "selector", relative: false, units: [compound] }];
}
function matchSelectorList(
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
): boolean {
  return selectors.some((selector) => matchSelector(element, selector, context, options));
}
function matchNthChildWithSelector(
  element: Candidate,
  pseudo: Pseudo,
  context: Context,
  options: Options,
  reverse: boolean,
): boolean {
  const parts = pseudo.value as [{ value: { a: number; b: number } }, [unknown, Selector[]]];
  const anb = parts?.[0]?.value;
  const selectorList = parts?.[1]?.[1];
  if (!anb || !Array.isArray(selectorList)) return false;
  const parent = element.parentNode;
  const siblings = parent ? elementChildren(parent) : [element];
  const matching = siblings.filter((sibling) =>
    matchSelectorList(sibling, selectorList, context, options),
  );
  const position = matching.indexOf(element);
  return !!rules.dui_popover_position(anb.a, anb.b, position, matching.length, reverse);
}
function matchNestedPseudo(
  element: Candidate,
  pseudo: Pseudo,
  context: Context,
  options: Options,
): boolean {
  putUnits(pseudo.name ?? "");
  switch (rules.dui_popover_pseudo()) {
    case p.ANY_OF:
      return matchSelectorList(element, pseudo.value as Selector[], context, options);
    case p.NEGATE:
      return !matchSelectorList(element, pseudo.value as Selector[], context, options);
    case p.HAS:
      return (pseudo.value as Selector[]).some((selector) =>
        follow(element, selector.units, context, options, true),
      );
    case p.HOST: {
      if (!isHost(element, context)) return false;
      const hostContext = { ...context, root: element.getRootNode() };
      return matchCompound(element, pseudo.value as Compound, hostContext, options);
    }
    case p.HOST_CONTEXT: {
      if (!isHost(element, context)) return false;
      const hostContext = { ...context, root: element.getRootNode() };
      for (let current: Candidate | null = element; current; current = current.parentElement) {
        if (matchCompound(current, pseudo.value as Compound, hostContext, options)) return true;
      }
      return false;
    }
    case p.NTH:
      return matchNthChildWithSelector(element, pseudo, context, options, false);
    case p.NTH_LAST:
      return matchNthChildWithSelector(element, pseudo, context, options, true);
    default:
      return false;
  }
}
function matchCompound(
  element: Candidate,
  compound: Compound,
  context: Context,
  options: Options,
  ignoreDefaultNamespace = false,
): boolean {
  const delegatedSubclasses = [];
  for (const subclass of compound.subclasses ?? []) {
    if (isPopoverOpen(subclass)) {
      if (!popoverOpen(element)) return false;
    } else if (containsPopoverPseudo(subclass)) {
      if (!matchNestedPseudo(element, subclass, context, options)) return false;
    } else {
      delegatedSubclasses.push(subclass);
    }
  }
  const delegated = { ...compound, subclasses: delegatedSubclasses };
  return (
    originalMatchElementAgainstSelectors(element, selectorForCompound(delegated), context, {
      ...options,
      all: false,
      ignoreDefaultNamespace,
    }) !== null
  );
}
// The realm supplies the actual relatives. Take the direction from Rust
// before matching a candidate, since a nested pseudo can reenter this hook.
function* relatives(
  element: Candidate,
  relation: unknown,
  context: Context,
  relative: boolean,
): Generator<Candidate> {
  if (relation !== null && typeof relation !== "string") return;
  const host = hostOfRoot(context.root);
  putUnits(relation ?? "");
  const axis = rules.dui_popover_axis(relative, element === host);
  if (axis === p.NONE) return;
  const base = relative && element === host ? (context.root as Candidate) : element;
  if (axis === p.CHILDREN) {
    yield* elementChildren(base);
    return;
  }
  if (axis === p.DESCENDANTS) {
    yield* descendantElements(base);
    return;
  }
  if (axis === p.PARENT || axis === p.ANCESTORS) {
    for (let parent = base.parentNode; parent; parent = parent.parentNode) {
      const candidate = isElement(asWrapper(parent))
        ? (parent as Candidate)
        : parent === context.root
          ? host
          : null;
      if (!candidate) return;
      yield candidate;
      if (axis === p.PARENT || candidate === host) return;
    }
    return;
  }
  const next =
    axis === p.NEXT || axis === p.AFTER ? "nextElementSibling" : "previousElementSibling";
  for (let sibling = base[next]; sibling; sibling = sibling[next]) {
    yield sibling;
    if (axis === p.NEXT || axis === p.PREVIOUS) return;
  }
}
function follow(
  element: Candidate,
  units: Compound[],
  context: Context,
  options: Options,
  relative: boolean,
): boolean {
  const paths: Generator<Candidate>[] = [];
  let anchor = element;
  let depth = 0;
  while (depth >= 0) {
    const index = rules.dui_popover_unit(units.length, depth, relative);
    if (index < 0 || index >= units.length) return true;
    if (!paths[depth]) {
      const relation = units[relative ? index : index + 1].combinator;
      paths[depth] = relatives(anchor, relation, context, relative);
    }
    const candidate = paths[depth].next();
    const matched =
      !candidate.done && matchCompound(candidate.value, units[index], context, options);
    if (candidate.done) paths.pop();
    else if (matched) anchor = candidate.value;
    depth = rules.dui_popover_follow(depth, !candidate.done, matched);
  }
  return false;
}
function matchSelector(
  element: Candidate,
  selector: Selector,
  context: Context,
  options: Options,
): boolean {
  if (selector.kind === "invalid-selector") return false;
  const { units } = selector;
  const last = units.length - 1;
  return (
    matchCompound(element, units[last], context, options, true) &&
    (last === 0 || follow(element, units, context, options, false))
  );
}
function withoutSubjectPseudos(selector: Selector) {
  const units = [...selector.units];
  units[units.length - 1] = { ...units[units.length - 1], pseudos: null };
  return { ...selector, units };
}
function stripPopoverConditions(selector: Selector) {
  const stripPseudo = (pseudo: Pseudo) => {
    if (!pseudo.classes?.some((entry) => containsPopoverPseudo(entry))) return pseudo;
    return {
      ...pseudo,
      classes: pseudo.classes.filter((entry) => !containsPopoverPseudo(entry)),
    };
  };
  return {
    ...selector,
    units: selector.units.map((compound) => ({
      ...compound,
      subclasses: (compound.subclasses ?? []).filter(
        (subclass) => !containsPopoverPseudo(subclass),
      ),
      pseudos: compound.pseudos?.map(stripPseudo) ?? compound.pseudos,
    })),
  };
}
function popoverClassMatches(
  element: Candidate,
  pseudo: Pseudo,
  context: Context,
  options: Options,
) {
  if (isPopoverOpen(pseudo)) return popoverOpen(element);
  return matchNestedPseudo(element, pseudo, context, options);
}
function popoverContainingClassesMatch(
  element: Candidate,
  selector: Selector,
  context: Context,
  options: Options,
) {
  const subject = selector.units[selector.units.length - 1];
  for (const pseudo of subject.pseudos ?? []) {
    for (const subclass of pseudo.classes ?? []) {
      if (
        containsPopoverPseudo(subclass) &&
        !popoverClassMatches(element, subclass, context, options)
      ) {
        return false;
      }
    }
  }
  return true;
}
function selectorMatchesOriginatingElement(
  element: Candidate,
  selector: Selector,
  context: Context,
  options: Options,
) {
  return matchSelector(element, withoutSubjectPseudos(selector), context, options);
}

function chosen(selectors: Selector[], matches: (selector: Selector) => boolean, { all }: Options) {
  return all ? selectors.filter(matches) : (selectors.find(matches) ?? null);
}
// Rust orders the checks and ends at the first that fails.
function subjectMatches(subject: number, checks: Partial<Record<number, () => boolean>>) {
  let check = rules.dui_popover_subject(subject, 0, true);
  while (check !== p.MATCHED && check !== p.UNMATCHED)
    check = rules.dui_popover_subject(subject, check, checks[check]!());
  return check === p.MATCHED;
}

function matchElementWithPopover(
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchElementAgainstSelectors(element, selectors, context, options);
  }
  const normalizedContext = normalizeContext(element, context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const matches = (selector: Selector) =>
    matchSelector(element, selector, normalizedContext, normalizedOptions);
  return chosen(selectors, matches, normalizedOptions);
}
function insideScopingLimit(node: Root, limits: Node[] | undefined) {
  return (limits ?? []).some((limit) => limit === node || limit.contains?.(node));
}
function collectCandidates(root: Root, options: Options) {
  const limited = (node: Node) => insideScopingLimit(node, options.limits);
  const include = isElement(asWrapper(root)) && options.inclusive && !limited(root);
  const output = descendantElements(root, limited, options.includeSubtrees);
  if (include) output.unshift(root as Candidate);
  return output;
}
function matchTreesWithPopover(
  trees: Root[],
  selectors: Selector[],
  context: Context,
  options: Options,
) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchTreesAgainstSelectors(trees, selectors, context, options);
  }
  const normalizedContext = normalizeContext(trees[0] as Candidate, context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const roots = normalizedContext.scopes?.roots ?? trees;
  const matches: Candidate[] = [];
  const seen = new Set();
  for (const root of roots) {
    for (const candidate of collectCandidates(root, normalizedOptions)) {
      if (seen.has(candidate)) continue;
      if (matchSelectorList(candidate, selectors, normalizedContext, normalizedOptions)) {
        if (normalizedOptions.first) return candidate;
        seen.add(candidate);
        matches.push(candidate);
      }
    }
  }
  return normalizedOptions.first ? null : matches;
}
function matchPseudoElementWithPopover(
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchPseudoElementAgainstSelectors(element, selectors, context, options);
  }
  const realElement = isElement(asWrapper(element)) ? element : element.element!;
  const normalizedContext = normalizeContext(realElement, context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const matches = (selector: Selector) => {
    if (!containsPopoverPseudo(selector)) {
      return (
        originalMatchPseudoElementAgainstSelectors(element, [selector], context, {
          ...options,
          all: false,
        }) !== null
      );
    }
    return subjectMatches(p.SUBJECT_PSEUDO, {
      [p.CHECK_ORIGIN]: () =>
        selectorMatchesOriginatingElement(
          realElement,
          selector,
          normalizedContext,
          normalizedOptions,
        ),
      [p.CHECK_CLASSES]: () =>
        popoverContainingClassesMatch(realElement, selector, normalizedContext, normalizedOptions),
      [p.CHECK_CHAIN]: () =>
        popoverPseudoChainMatches(
          element,
          selector,
          context,
          options,
          originalMatchPseudoElementAgainstSelectors,
        ),
    });
  };
  return chosen(selectors, matches, normalizedOptions);
}
function popoverPseudoChainMatches(
  element: Candidate,
  selector: Selector,
  context: Context,
  options: Options,
  original: Match,
) {
  return (
    original(element, [stripPopoverConditions(selector)], context, { ...options, all: false }) !==
    null
  );
}
function matchSlottedElementWithPopover(
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchSlottedElementAgainstSelectors(element, selectors, context, options);
  }
  const origin = isElement(asWrapper(element)) ? element : element.element!;
  const baseContext = normalizeContext(origin, context);
  const normalizedOptions = normalizeOptions(baseContext, options);
  let slot: Candidate | null = origin._assignedSlot ?? origin.assignedSlot;
  while (slot && slot.getRootNode() !== baseContext.root) {
    slot = slot._assignedSlot ?? slot.assignedSlot;
  }
  if (!slot) return normalizedOptions.all ? [] : null;
  const elementContext = { ...baseContext, root: origin.getRootNode() };
  const matches = (selector: Selector) => {
    const subject = selector.units[selector.units.length - 1];
    const pseudo = subject.pseudos?.[0];
    return subjectMatches(p.SUBJECT_SLOTTED, {
      [p.CHECK_NAME]: () => pseudo?.name === popoverSubjects[p.SUBJECT_SLOTTED],
      [p.CHECK_COMPOUND]: () =>
        matchCompound(origin, pseudo!.value as Compound, elementContext, normalizedOptions),
      [p.CHECK_CLASSES]: () =>
        popoverContainingClassesMatch(origin, selector, elementContext, normalizedOptions),
      [p.CHECK_ORIGIN]: () =>
        selectorMatchesOriginatingElement(slot, selector, baseContext, normalizedOptions),
      [p.CHECK_CHAIN]: () =>
        popoverPseudoChainMatches(
          element,
          selector,
          context,
          options,
          originalMatchSlottedElementAgainstSelectors,
        ),
    });
  };
  return chosen(selectors, matches, normalizedOptions);
}
function matchPartElementWithPopover(
  element: Candidate,
  selectors: Selector[],
  context: Context,
  options: Options,
) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchPartElementAgainstSelectors(element, selectors, context, options);
  }
  const origin = isElement(asWrapper(element)) ? element : element.element!;
  const baseContext = normalizeContext(origin, context);
  const normalizedOptions = normalizeOptions(baseContext, options);
  const elementContext = { ...baseContext, root: origin.getRootNode(), elementBacked: true };
  const matches = (selector: Selector) => {
    const subject = selector.units[selector.units.length - 1];
    const pseudo = subject.pseudos?.[0];
    return subjectMatches(p.SUBJECT_PART, {
      [p.CHECK_NAME]: () => pseudo?.name === popoverSubjects[p.SUBJECT_PART],
      [p.CHECK_CLASSES]: () =>
        popoverContainingClassesMatch(origin, selector, elementContext, normalizedOptions),
      [p.CHECK_HOSTS]: () => {
        const hostSelector = withoutSubjectPseudos(selector);
        return (baseContext.parts ?? []).some(
          ({ host, names }) =>
            (pseudo!.value as { value: string }[]).every((part) => names.has(part.value)) &&
            matchSelector(host, hostSelector, baseContext, normalizedOptions),
        );
      },
      [p.CHECK_CHAIN]: () =>
        popoverPseudoChainMatches(
          element,
          selector,
          context,
          options,
          originalMatchPartElementAgainstSelectors,
        ),
    });
  };
  return chosen(selectors, matches, normalizedOptions);
}

/** Makes jsdom match `:popover-open`, which it does not know. All windows share its matcher. */
export function installPopoverSelectors() {
  if (cssSelectorMatcher.__duiPopoverMatcherPatched) return;
  cssSelectorMatcher.matchElementAgainstSelectors = matchElementWithPopover;
  cssSelectorMatcher.matchTreesAgainstSelectors = matchTreesWithPopover;
  cssSelectorMatcher.matchPseudoElementAgainstSelectors = matchPseudoElementWithPopover;
  cssSelectorMatcher.matchPartElementAgainstSelectors = matchPartElementWithPopover;
  cssSelectorMatcher.matchSlottedElementAgainstSelectors = matchSlottedElementWithPopover;
  Object.defineProperty(cssSelectorMatcher, "__duiPopoverMatcherPatched", { value: true });
}
