// `:popover-open` in selectors. jsdom's own matcher does all that contains no such condition.
import { nodeTypeOf } from '../host/node-type.mts';
import cssSelectorMatcher from 'jsdom/lib/jsdom/living/css/match/selector.js';
import { asWrapper, popoverOpen } from './state.mjs';
import { elementChildren } from './tree.mjs';

const originalMatchElementAgainstSelectors = cssSelectorMatcher.matchElementAgainstSelectors;
const originalMatchTreesAgainstSelectors = cssSelectorMatcher.matchTreesAgainstSelectors;
const originalMatchPseudoElementAgainstSelectors = cssSelectorMatcher.matchPseudoElementAgainstSelectors;
const originalMatchPartElementAgainstSelectors = cssSelectorMatcher.matchPartElementAgainstSelectors;
const originalMatchSlottedElementAgainstSelectors = cssSelectorMatcher.matchSlottedElementAgainstSelectors;

function containsPopoverPseudo(value, seen = new Set()) {
  if (!value || typeof value !== 'object' || seen.has(value)) return false;
  if (value.kind === 'pseudo-class' && value.name === undefined && value.value === 'popover-open') return true;
  seen.add(value);
  return Object.values(value).some((entry) => containsPopoverPseudo(entry, seen));
}
function hostOfRoot(root) {
  return root?._host ?? root?.host ?? null;
}
function isHost(element, context) {
  return element === hostOfRoot(context.root);
}
function normalizeContext(element, context = {}) {
  if (context.root !== undefined && context.namespaces !== undefined && context.quirksMode !== undefined) return context;
  const document = element?._ownerDocument ?? element?.ownerDocument;
  return {
    namespaces: new Map(),
    root: element.getRootNode(),
    quirksMode: document?.compatMode === 'BackCompat',
    ...context,
  };
}
function normalizeOptions(context, options = {}) {
  return {
    inclusive: context.scopes?.inclusive ?? false,
    limits: context.scopes?.limits,
    ...options,
  };
}
function selectorForCompound(compound) {
  return [{ kind: 'selector', relative: false, units: [compound] }];
}
function descendantElements(node, output = []) {
  for (const child of elementChildren(node)) {
    output.push(child);
    descendantElements(child, output);
  }
  return output;
}
function anbMatches({ a, b }, index) {
  if (a === 0) return index === b;
  if (a > 0) return b <= index && (index - b) % a === 0;
  return index <= b && (b - index) % -a === 0;
}
function matchSelectorList(element, selectors, context, options) {
  return selectors.some((selector) => matchSelector(element, selector, context, options));
}
function matchNthChildWithSelector(element, pseudo, context, options, reverse) {
  const anb = pseudo.value?.[0]?.value;
  const selectorList = pseudo.value?.[1]?.[1];
  if (!anb || !Array.isArray(selectorList)) return false;
  const parent = element.parentNode;
  const siblings = parent ? elementChildren(parent) : [element];
  const matching = siblings.filter((sibling) => matchSelectorList(sibling, selectorList, context, options));
  const position = matching.indexOf(element);
  if (position < 0) return false;
  const index = reverse ? matching.length - position : position + 1;
  return anbMatches(anb, index);
}
function matchNestedPseudo(element, pseudo, context, options) {
  switch (pseudo.name) {
    case 'is':
    case 'where':
      return matchSelectorList(element, pseudo.value, context, options);
    case 'not':
      return !matchSelectorList(element, pseudo.value, context, options);
    case 'has':
      return pseudo.value.some((selector) => matchRelativeSelector(element, selector, context, options));
    case 'host': {
      if (!isHost(element, context)) return false;
      const hostContext = { ...context, root: element.getRootNode() };
      return matchCompound(element, pseudo.value, hostContext, options);
    }
    case 'host-context': {
      if (!isHost(element, context)) return false;
      const hostContext = { ...context, root: element.getRootNode() };
      for (let current = element; current; current = current.parentElement) {
        if (matchCompound(current, pseudo.value, hostContext, options)) return true;
      }
      return false;
    }
    case 'nth-child':
      return matchNthChildWithSelector(element, pseudo, context, options, false);
    case 'nth-last-child':
      return matchNthChildWithSelector(element, pseudo, context, options, true);
    default:
      return false;
  }
}
function matchCompound(element, compound, context, options, ignoreDefaultNamespace = false) {
  const delegatedSubclasses = [];
  for (const subclass of compound.subclasses ?? []) {
    if (subclass.kind === 'pseudo-class' && subclass.name === undefined && subclass.value === 'popover-open') {
      if (!popoverOpen(element)) return false;
    } else if (containsPopoverPseudo(subclass)) {
      if (!matchNestedPseudo(element, subclass, context, options)) return false;
    } else {
      delegatedSubclasses.push(subclass);
    }
  }
  const delegated = { ...compound, subclasses: delegatedSubclasses };
  return originalMatchElementAgainstSelectors(
    element,
    selectorForCompound(delegated),
    context,
    { ...options, all: false, ignoreDefaultNamespace },
  ) !== null;
}
function matchSelectorAt(element, units, index, context, options) {
  if (!matchCompound(element, units[index], context, options, index === units.length - 1)) return false;
  if (index === 0) return true;
  const compound = units[index];
  const relation = compound.combinator;
  const host = hostOfRoot(context.root);
  if (element === host || relation === '||' || (relation !== null && typeof relation !== 'string')) return false;
  if (relation === '+' || relation === '~') {
    for (let sibling = element.previousElementSibling; sibling; sibling = sibling.previousElementSibling) {
      if (matchSelectorAt(sibling, units, index - 1, context, options)) return true;
      if (relation === '+') break;
    }
    return false;
  }
  for (let parent = element.parentNode; parent; parent = parent.parentNode) {
    let candidate = parent;
    if (nodeTypeOf(asWrapper(parent)) !== 1) candidate = parent === context.root ? hostOfRoot(parent) : null;
    if (!candidate) break;
    if (matchSelectorAt(candidate, units, index - 1, context, options)) return true;
    if (relation === '>' || candidate === host) break;
  }
  return false;
}
function matchSelector(element, selector, context, options) {
  if (selector.kind === 'invalid-selector') return false;
  return matchSelectorAt(element, selector.units, selector.units.length - 1, context, options);
}
function shadowAwareTraversalRoot(element, context) {
  return element === hostOfRoot(context.root) ? context.root : element;
}
function matchRelativeAt(anchor, units, index, context, options) {
  const unit = units[index];
  const relation = unit.combinator;
  if (relation === '||' || (relation !== null && typeof relation !== 'string')) return false;
  const base = shadowAwareTraversalRoot(anchor, context);
  let candidates = [];
  if (relation === '+') {
    candidates = base.nextElementSibling ? [base.nextElementSibling] : [];
  } else if (relation === '~') {
    for (let sibling = base.nextElementSibling; sibling; sibling = sibling.nextElementSibling) candidates.push(sibling);
  } else if (relation === '>') {
    candidates = elementChildren(base);
  } else {
    candidates = descendantElements(base);
  }
  return candidates.some((candidate) =>
    matchCompound(candidate, unit, context, options) &&
    (index + 1 === units.length || matchRelativeAt(candidate, units, index + 1, context, options)));
}
function matchRelativeSelector(anchor, selector, context, options) {
  return matchRelativeAt(anchor, selector.units, 0, context, options);
}
function withoutSubjectPseudos(selector) {
  const units = [...selector.units];
  units[units.length - 1] = { ...units[units.length - 1], pseudos: null };
  return { ...selector, units };
}
function stripPopoverConditions(selector) {
  const stripPseudo = (pseudo) => {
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
      subclasses: (compound.subclasses ?? []).filter((subclass) => !containsPopoverPseudo(subclass)),
      pseudos: compound.pseudos?.map(stripPseudo) ?? compound.pseudos,
    })),
  };
}
function popoverClassMatches(element, pseudo, context, options) {
  if (pseudo.kind === 'pseudo-class' && pseudo.name === undefined && pseudo.value === 'popover-open') {
    return popoverOpen(element);
  }
  return matchNestedPseudo(element, pseudo, context, options);
}
function popoverContainingClassesMatch(element, selector, context, options) {
  const subject = selector.units[selector.units.length - 1];
  for (const pseudo of subject.pseudos ?? []) {
    for (const subclass of pseudo.classes ?? []) {
      if (containsPopoverPseudo(subclass) && !popoverClassMatches(element, subclass, context, options)) {
        return false;
      }
    }
  }
  return true;
}
function selectorMatchesOriginatingElement(element, selector, context, options) {
  return matchSelector(element, withoutSubjectPseudos(selector), context, options);
}

function matchElementWithPopover(element, selectors, context, options) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchElementAgainstSelectors(element, selectors, context, options);
  }
  const normalizedContext = normalizeContext(element, context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const matches = (selector) => matchSelector(element, selector, normalizedContext, normalizedOptions);
  if (normalizedOptions.all) return selectors.filter(matches);
  return selectors.find(matches) ?? null;
}
function insideScopingLimit(node, limits) {
  return (limits ?? []).some((limit) => limit === node || limit.contains?.(node));
}
function collectCandidates(root, context, options, output = []) {
  if (nodeTypeOf(asWrapper(root)) === 1 && options.inclusive && !insideScopingLimit(root, options.limits)) output.push(root);
  const visitChildren = (node) => {
    for (const child of elementChildren(node)) {
      if (!insideScopingLimit(child, options.limits)) {
        output.push(child);
        visitChildren(child);
      }
      if (options.includeSubtrees) {
        const shadow = child._shadowRoot ?? child.shadowRoot;
        if (shadow) visitChildren(shadow);
      }
    }
  };
  visitChildren(root);
  return output;
}
function matchTreesWithPopover(trees, selectors, context, options) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchTreesAgainstSelectors(trees, selectors, context, options);
  }
  const normalizedContext = normalizeContext(trees[0], context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const roots = normalizedContext.scopes?.roots ?? trees;
  const matches = [];
  const seen = new Set();
  for (const root of roots) {
    for (const candidate of collectCandidates(root, normalizedContext, normalizedOptions)) {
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
function matchPseudoElementWithPopover(element, selectors, context, options) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchPseudoElementAgainstSelectors(element, selectors, context, options);
  }
  const realElement = nodeTypeOf(asWrapper(element)) === 1 ? element : element.element;
  const normalizedContext = normalizeContext(realElement, context);
  const normalizedOptions = normalizeOptions(normalizedContext, options);
  const matches = (selector) => {
    if (!containsPopoverPseudo(selector)) {
      return originalMatchPseudoElementAgainstSelectors(element, [selector], context, { ...options, all: false }) !== null;
    }
    if (!selectorMatchesOriginatingElement(realElement, selector, normalizedContext, normalizedOptions)) return false;
    if (!popoverContainingClassesMatch(realElement, selector, normalizedContext, normalizedOptions)) return false;
    return originalMatchPseudoElementAgainstSelectors(
      element,
      [stripPopoverConditions(selector)],
      context,
      { ...options, all: false },
    ) !== null;
  };
  if (normalizedOptions.all) return selectors.filter(matches);
  return selectors.find(matches) ?? null;
}
function popoverPseudoChainMatches(element, selector, context, options, original) {
  return original(
    element,
    [stripPopoverConditions(selector)],
    context,
    { ...options, all: false },
  ) !== null;
}
function matchSlottedElementWithPopover(element, selectors, context, options) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchSlottedElementAgainstSelectors(element, selectors, context, options);
  }
  const origin = nodeTypeOf(asWrapper(element)) === 1 ? element : element.element;
  const baseContext = normalizeContext(origin, context);
  const normalizedOptions = normalizeOptions(baseContext, options);
  let slot = origin._assignedSlot ?? origin.assignedSlot;
  while (slot && slot.getRootNode() !== baseContext.root) {
    slot = slot._assignedSlot ?? slot.assignedSlot;
  }
  if (!slot) return normalizedOptions.all ? [] : null;
  const elementContext = { ...baseContext, root: origin.getRootNode() };
  const matches = (selector) => {
    const subject = selector.units[selector.units.length - 1];
    const pseudo = subject.pseudos?.[0];
    if (!pseudo || pseudo.name !== 'slotted') return false;
    if (!matchCompound(origin, pseudo.value, elementContext, normalizedOptions)) return false;
    if (!popoverContainingClassesMatch(origin, selector, elementContext, normalizedOptions)) return false;
    if (!selectorMatchesOriginatingElement(slot, selector, baseContext, normalizedOptions)) return false;
    return popoverPseudoChainMatches(
      element,
      selector,
      context,
      options,
      originalMatchSlottedElementAgainstSelectors,
    );
  };
  if (normalizedOptions.all) return selectors.filter(matches);
  return selectors.find(matches) ?? null;
}
function matchPartElementWithPopover(element, selectors, context, options) {
  if (!selectors.some((selector) => containsPopoverPseudo(selector))) {
    return originalMatchPartElementAgainstSelectors(element, selectors, context, options);
  }
  const origin = nodeTypeOf(asWrapper(element)) === 1 ? element : element.element;
  const baseContext = normalizeContext(origin, context);
  const normalizedOptions = normalizeOptions(baseContext, options);
  const elementContext = { ...baseContext, root: origin.getRootNode(), elementBacked: true };
  const matches = (selector) => {
    const subject = selector.units[selector.units.length - 1];
    const pseudo = subject.pseudos?.[0];
    if (!pseudo || pseudo.name !== 'part') return false;
    if (!popoverContainingClassesMatch(origin, selector, elementContext, normalizedOptions)) return false;
    const hostSelector = withoutSubjectPseudos(selector);
    const hostMatches = (baseContext.parts ?? []).some(({ host, names }) =>
      pseudo.value.every((part) => names.has(part.value)) &&
      matchSelector(host, hostSelector, baseContext, normalizedOptions));
    if (!hostMatches) return false;
    return popoverPseudoChainMatches(
      element,
      selector,
      context,
      options,
      originalMatchPartElementAgainstSelectors,
    );
  };
  if (normalizedOptions.all) return selectors.filter(matches);
  return selectors.find(matches) ?? null;
}

/** Makes jsdom match `:popover-open`, which it does not know. All windows share its matcher. */
export function installPopoverSelectors() {
  if (cssSelectorMatcher.__duiPopoverMatcherPatched) return;
  cssSelectorMatcher.matchElementAgainstSelectors = matchElementWithPopover;
  cssSelectorMatcher.matchTreesAgainstSelectors = matchTreesWithPopover;
  cssSelectorMatcher.matchPseudoElementAgainstSelectors = matchPseudoElementWithPopover;
  cssSelectorMatcher.matchPartElementAgainstSelectors = matchPartElementWithPopover;
  cssSelectorMatcher.matchSlottedElementAgainstSelectors = matchSlottedElementWithPopover;
  Object.defineProperty(cssSelectorMatcher, '__duiPopoverMatcherPatched', { value: true });
}
