import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import cssSelectorMatcher from 'jsdom/lib/jsdom/living/css/match/selector.js';
import formControlHelpers from 'jsdom/lib/jsdom/living/helpers/form-controls.js';

const HTML_NS = 'http://www.w3.org/1999/xhtml';
const elementStates = new WeakMap();
const documentStates = new WeakMap();
const explicitPopoverTargets = new WeakMap();
const toggleEventData = new WeakMap();

function asWrapper(node) {
  return node ? (idlUtils.tryWrapperForImpl(node) ?? node) : null;
}
function isHtmlElement(node) {
  return node?.nodeType === 1 && node.namespaceURI === HTML_NS;
}
function elementState(element) {
  element = asWrapper(element);
  let state = elementStates.get(element);
  if (!state) {
    state = {
      visibility: 'hidden',
      trigger: null,
      hiding: false,
      toggleTaskTracker: null,
      closeWatcher: null,
      openedInPopoverMode: null,
      previouslyFocusedElement: null,
      implicitAnchorElement: null,
    };
    elementStates.set(element, state);
  }
  return state;
}
function documentState(document) {
  document = asWrapper(document);
  let state = documentStates.get(document);
  if (!state) {
    state = {
      topLayer: [],
      pendingTopLayerRemoval: [],
      showingPopover: false,
      hidingPopoverNestingCount: 0,
      hintStackParent: null,
    };
    documentStates.set(document, state);
  }
  return state;
}
function popoverAttributeState(element) {
  element = asWrapper(element);
  if (!isHtmlElement(element) || !element.hasAttribute('popover')) return null;
  const value = element.getAttribute('popover').toLowerCase();
  if (value === '' || value === 'auto') return 'auto';
  if (value === 'hint') return 'hint';
  return 'manual';
}
function popoverOpen(element) {
  element = asWrapper(element);
  return popoverAttributeState(element) !== null && elementState(element).visibility === 'showing';
}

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
function childNodesOf(node) {
  if (!node) return [];
  if (typeof node._children === 'function') return [...node._children()];
  return [...(node.childNodes ?? [])];
}
function elementChildren(node) {
  return childNodesOf(node).filter((child) => child.nodeType === 1);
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
    if (parent.nodeType !== 1) candidate = parent === context.root ? hostOfRoot(parent) : null;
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

const originalMatchElementAgainstSelectors = cssSelectorMatcher.matchElementAgainstSelectors;
const originalMatchTreesAgainstSelectors = cssSelectorMatcher.matchTreesAgainstSelectors;
const originalMatchPseudoElementAgainstSelectors = cssSelectorMatcher.matchPseudoElementAgainstSelectors;
const originalMatchPartElementAgainstSelectors = cssSelectorMatcher.matchPartElementAgainstSelectors;
const originalMatchSlottedElementAgainstSelectors = cssSelectorMatcher.matchSlottedElementAgainstSelectors;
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
  if (root.nodeType === 1 && options.inclusive && !insideScopingLimit(root, options.limits)) output.push(root);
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
  const realElement = element.nodeType === 1 ? element : element.element;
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
  const origin = element.nodeType === 1 ? element : element.element;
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
  const origin = element.nodeType === 1 ? element : element.element;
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
if (!cssSelectorMatcher.__duiPopoverMatcherPatched) {
  cssSelectorMatcher.matchElementAgainstSelectors = matchElementWithPopover;
  cssSelectorMatcher.matchTreesAgainstSelectors = matchTreesWithPopover;
  cssSelectorMatcher.matchPseudoElementAgainstSelectors = matchPseudoElementWithPopover;
  cssSelectorMatcher.matchPartElementAgainstSelectors = matchPartElementWithPopover;
  cssSelectorMatcher.matchSlottedElementAgainstSelectors = matchSlottedElementWithPopover;
  Object.defineProperty(cssSelectorMatcher, '__duiPopoverMatcherPatched', { value: true });
}

function shadowIncludingParent(node) {
  const parent = node?.parentNode ?? null;
  if (parent) return parent;
  return node?.nodeType === 11 ? (node.host ?? null) : null;
}
function isShadowIncludingInclusiveAncestor(ancestor, node) {
  for (let current = node; current; current = shadowIncludingParent(current)) {
    if (current === ancestor) return true;
  }
  return false;
}
function isShadowIncludingInclusiveDescendant(node, ancestor) {
  return isShadowIncludingInclusiveAncestor(ancestor, node);
}
function isShadowIncludingDescendant(node, ancestor) {
  return node !== ancestor && isShadowIncludingInclusiveDescendant(node, ancestor);
}
function retarget(target, against) {
  let result = asWrapper(target);
  const other = asWrapper(against);
  while (result?.nodeType) {
    const root = result.getRootNode();
    const rootIsShadow = root?.nodeType === 11 && root.host;
    if (!rootIsShadow || (other?.nodeType && isShadowIncludingInclusiveAncestor(root, other))) return result;
    result = root.host;
  }
  return result;
}
function installToggleEvent(window, defineGlobal) {
  if (typeof window.ToggleEvent === 'function') return;
  class SandboxToggleEvent extends window.Event {
    constructor(type, init = {}) {
      super(type, init);
      const source = init.source ?? null;
      if (source !== null && !(source instanceof window.Element)) {
        throw new TypeError("Failed to construct 'ToggleEvent': source is not an Element or null");
      }
      toggleEventData.set(this, {
        oldState: String(init.oldState ?? ''),
        newState: String(init.newState ?? ''),
        source,
      });
    }
    get oldState() {
      return toggleEventData.get(this)?.oldState ?? '';
    }
    get newState() {
      return toggleEventData.get(this)?.newState ?? '';
    }
    get source() {
      const data = toggleEventData.get(this);
      if (!data) return null;
      return retarget(data.source, this.currentTarget);
    }
  }
  Object.defineProperty(SandboxToggleEvent.prototype, Symbol.toStringTag, { value: 'ToggleEvent' });
  defineGlobal('ToggleEvent', SandboxToggleEvent);
}
function createToggleEvent(window, type, init) {
  return new window.ToggleEvent(type, init);
}
function validityException(window, name, message) {
  return new window.DOMException(message, name);
}
function documentFullyActive() {
  return true;
}
function checkPopoverValidity(window, element, expectedToBeShowing, expectedDocument) {
  if (popoverAttributeState(element) === null) {
    throw validityException(window, 'NotSupportedError', 'The element does not have a popover attribute.');
  }
  const showing = elementState(element).visibility === 'showing';
  if ((expectedToBeShowing && !showing) || (!expectedToBeShowing && showing)) return false;
  if (!expectedToBeShowing && !element.isConnected) {
    throw validityException(window, 'InvalidStateError', 'The popover element is not connected.');
  }
  if (!expectedToBeShowing && !documentFullyActive(element.ownerDocument)) {
    throw validityException(window, 'InvalidStateError', 'The popover document is not fully active.');
  }
  if (expectedDocument !== null && element.ownerDocument !== expectedDocument) {
    throw validityException(window, 'InvalidStateError', 'The popover document changed.');
  }
  const impl = idlUtils.tryImplForWrapper(element);
  if (element.localName === 'dialog' && impl?._isModal === true) {
    throw validityException(window, 'InvalidStateError', 'A modal dialog cannot be shown as a popover.');
  }
  if (element.ownerDocument.fullscreenElement === element) {
    throw validityException(window, 'InvalidStateError', 'A fullscreen element cannot be shown as a popover.');
  }
  return true;
}
function validityResult(window, element, expectedToBeShowing, expectedDocument) {
  try {
    return checkPopoverValidity(window, element, expectedToBeShowing, expectedDocument);
  } catch (error) {
    return error;
  }
}
function isDomException(window, value) {
  return value instanceof window.DOMException;
}
function showingPopoverList(document, mode) {
  return documentState(document).topLayer.filter((element) => {
    const state = elementState(element);
    return isHtmlElement(element) && state.openedInPopoverMode === mode && state.visibility === 'showing';
  });
}
function topmostAutoOrHintPopover(document) {
  const hint = showingPopoverList(document, 'hint');
  if (hint.length) return hint.at(-1);
  const auto = showingPopoverList(document, 'auto');
  return auto.length ? auto.at(-1) : null;
}
function removeImmediately(document, element) {
  const state = documentState(document);
  state.topLayer = state.topLayer.filter((entry) => entry !== element);
  state.pendingTopLayerRemoval = state.pendingTopLayerRemoval.filter((entry) => entry !== element);
}
function addToTopLayer(document, element) {
  const state = documentState(document);
  if (state.topLayer.includes(element)) removeImmediately(document, element);
  state.topLayer.push(element);
}
function requestTopLayerRemoval(document, element) {
  const state = documentState(document);
  if (!state.topLayer.includes(element) || state.pendingTopLayerRemoval.includes(element)) return;
  state.pendingTopLayerRemoval.push(element);
}
function processTopLayerRemovals(document) {
  const state = documentState(document);
  for (const element of state.pendingTopLayerRemoval) removeImmediately(document, element);
}
function flatTreeParent(node) {
  if (node?.assignedSlot) return node.assignedSlot;
  const parent = node?.parentNode ?? null;
  if (parent?.nodeType === 11 && parent.host) return parent.host;
  return parent;
}
function isFlatTreeDescendant(node, ancestor) {
  for (let current = flatTreeParent(node); current; current = flatTreeParent(current)) {
    if (current === ancestor) return true;
  }
  return false;
}
function topmostPopoverAncestor(newPopover, source, _isPopover) {
  const document = newPopover.ownerDocument;
  const combined = [
    ...showingPopoverList(document, 'auto'),
    ...showingPopoverList(document, 'hint'),
  ];
  let popoverAncestorIndex = -1;
  let sourceAncestorIndex = -1;
  combined.forEach((popover, index) => {
    if (isFlatTreeDescendant(newPopover, popover)) popoverAncestorIndex = index;
    if (source && isFlatTreeDescendant(source, popover)) sourceAncestorIndex = index;
  });
  const ancestorIndex = Math.max(popoverAncestorIndex, sourceAncestorIndex);
  return ancestorIndex === -1 ? null : combined[ancestorIndex];
}
function focusableCandidate(element) {
  if (!isHtmlElement(element)) return false;
  if (['input', 'select', 'textarea', 'button'].includes(element.localName)) return !isDisabledElement(element);
  if (element.localName === 'a' && element.hasAttribute('href')) return true;
  if (element.localName === 'summary') return true;
  if (element.hasAttribute('contenteditable')) return true;
  const tabIndex = Number.parseInt(element.getAttribute('tabindex') ?? '', 10);
  return Number.isFinite(tabIndex);
}
function firstFlatTreeDescendant(element, predicate) {
  for (const child of elementChildren(element)) {
    if (predicate(child)) return child;
    const found = firstFlatTreeDescendant(child, predicate);
    if (found) return found;
  }
  return null;
}
function dialogFocus(element) {
  const control = firstFlatTreeDescendant(element, focusableCandidate) ?? element;
  control.focus?.();
}
function popoverFocusingSteps(element) {
  if (element.localName === 'dialog') {
    dialogFocus(element);
    return;
  }
  if (element.hasAttribute('autofocus')) {
    element.focus?.();
    return;
  }
  const control = firstFlatTreeDescendant(element, (candidate) => candidate.hasAttribute('autofocus'));
  control?.focus?.();
}
function queuePopoverToggleEventTask(window, element, oldState, newState, source, enqueueTask, cancelTask) {
  const state = elementState(element);
  if (state.toggleTaskTracker) {
    oldState = state.toggleTaskTracker.oldState;
    cancelTask(state.toggleTaskTracker.task);
    state.toggleTaskTracker = null;
  }
  let task = 0;
  task = enqueueTask(() => {
    if (state.toggleTaskTracker?.task === task) state.toggleTaskTracker = null;
    element.dispatchEvent(createToggleEvent(window, 'toggle', { oldState, newState, source }));
  });
  state.toggleTaskTracker = { task, oldState };
}
function setVisibility(element, visibility, markVisibilityChanged) {
  const state = elementState(element);
  if (state.visibility === visibility) return;
  state.visibility = visibility;
  idlUtils.tryImplForWrapper(element)?._invalidateSelectorState?.();
  markVisibilityChanged();
}
function hidePopoverStackUntil(window, document, endpoint, stackType, focusPreviousElement, fireEvents, enqueueTask, cancelTask, markVisibilityChanged) {
  const list = showingPopoverList(document, stackType);
  const endpointIndex = endpoint ? list.indexOf(endpoint) : -1;
  const lastHideIndex = endpointIndex === -1 ? 0 : endpointIndex + 1;
  const toHide = list.slice(lastHideIndex).reverse();
  const toRemain = list.slice(0, lastHideIndex);
  for (const popover of toHide) {
    hidePopover(window, popover, focusPreviousElement, fireEvents, false, null, enqueueTask, cancelTask, markVisibilityChanged);
  }
  const remaining = showingPopoverList(document, stackType);
  for (const popover of [...remaining].reverse()) {
    if (toRemain.includes(popover)) continue;
    hidePopover(window, popover, focusPreviousElement, false, false, null, enqueueTask, cancelTask, markVisibilityChanged);
  }
}
function focusedDomAnchor(document) {
  return document.activeElement ?? document;
}
function destroyCloseWatcher(state) {
  if (!state.closeWatcher) return;
  state.closeWatcher.destroyed = true;
  state.closeWatcher = null;
}
function hidePopover(window, element, focusPreviousElement, fireEvents, throwExceptions, source, enqueueTask, cancelTask, markVisibilityChanged) {
  element = asWrapper(element);
  let validity = validityResult(window, element, true, null);
  if (validity !== true) {
    if (throwExceptions && isDomException(window, validity)) throw validity;
    return;
  }
  const document = element.ownerDocument;
  const docState = documentState(document);
  const state = elementState(element);
  const nestedHide = state.hiding;
  state.hiding = true;
  if (nestedHide) fireEvents = false;
  docState.hidingPopoverNestingCount += 1;
  const cleanup = () => {
    if (!nestedHide) state.hiding = false;
    docState.hidingPopoverNestingCount -= 1;
  };
  const invalidExit = () => {
    cleanup();
    processTopLayerRemovals(document);
    if (throwExceptions && isDomException(window, validity)) throw validity;
  };
  const autoContains = showingPopoverList(document, 'auto').includes(element);
  const hintContains = showingPopoverList(document, 'hint').includes(element);
  if (state.openedInPopoverMode === 'auto' || state.openedInPopoverMode === 'hint') {
    if (hintContains) {
      hidePopoverStackUntil(window, document, element, 'hint', focusPreviousElement, fireEvents, enqueueTask, cancelTask, markVisibilityChanged);
    }
    if (element === docState.hintStackParent) {
      hidePopoverStackUntil(window, document, null, 'hint', focusPreviousElement, fireEvents, enqueueTask, cancelTask, markVisibilityChanged);
    }
    if (autoContains) {
      hidePopoverStackUntil(window, document, element, 'auto', focusPreviousElement, fireEvents, enqueueTask, cancelTask, markVisibilityChanged);
    }
  }
  validity = validityResult(window, element, true, document);
  if (validity !== true) return invalidExit();
  if (fireEvents) {
    element.dispatchEvent(createToggleEvent(window, 'beforetoggle', {
      oldState: 'open', newState: 'closed', source,
    }));
    validity = validityResult(window, element, true, document);
    if (validity !== true) return invalidExit();
    requestTopLayerRemoval(document, element);
    state.implicitAnchorElement = null;
  } else {
    removeImmediately(document, element);
  }
  state.trigger = null;
  state.openedInPopoverMode = null;
  setVisibility(element, 'hidden', markVisibilityChanged);
  if (element === docState.hintStackParent || showingPopoverList(document, 'hint').length === 0) {
    docState.hintStackParent = null;
  }
  if (fireEvents) queuePopoverToggleEventTask(window, element, 'open', 'closed', source, enqueueTask, cancelTask);
  const previouslyFocused = state.previouslyFocusedElement;
  if (previouslyFocused) {
    state.previouslyFocusedElement = null;
    if (focusPreviousElement && isShadowIncludingInclusiveDescendant(focusedDomAnchor(document), element)) {
      previouslyFocused.focus?.();
    }
  }
  destroyCloseWatcher(state);
  cleanup();
  processTopLayerRemovals(document);
}
function showPopover(window, element, throwExceptions, source, enqueueTask, cancelTask, markVisibilityChanged) {
  element = asWrapper(element);
  source = asWrapper(source);
  const document = element.ownerDocument;
  const docState = documentState(document);
  if (docState.showingPopover || docState.hidingPopoverNestingCount !== 0) {
    if (throwExceptions) {
      throw validityException(window, 'InvalidStateError', 'A popover is already being shown or hidden.');
    }
    return;
  }
  let validity = validityResult(window, element, false, null);
  if (validity !== true) {
    if (throwExceptions && isDomException(window, validity)) throw validity;
    return;
  }
  docState.showingPopover = true;
  const cleanupShowing = () => {
    docState.showingPopover = false;
  };
  const invalidExit = () => {
    cleanupShowing();
    if (throwExceptions && isDomException(window, validity)) throw validity;
  };
  const proceed = element.dispatchEvent(createToggleEvent(window, 'beforetoggle', {
    cancelable: true, oldState: 'closed', newState: 'open', source,
  }));
  if (!proceed) {
    cleanupShowing();
    return;
  }
  validity = validityResult(window, element, false, document);
  if (validity !== true) return invalidExit();
  let shouldRestoreFocus = false;
  const originalType = popoverAttributeState(element);
  let effectiveType = originalType;
  let ancestor = null;
  if (originalType === 'auto' || originalType === 'hint') {
    ancestor = topmostPopoverAncestor(element, source, true);
    if (ancestor && elementState(ancestor).openedInPopoverMode === 'hint' && effectiveType === 'auto') {
      effectiveType = 'hint';
    }
    hidePopoverStackUntil(window, document, ancestor, 'hint', shouldRestoreFocus, true, enqueueTask, cancelTask, markVisibilityChanged);
    if (effectiveType === 'auto') {
      hidePopoverStackUntil(window, document, ancestor, 'auto', shouldRestoreFocus, true, enqueueTask, cancelTask, markVisibilityChanged);
    }
    if (originalType !== popoverAttributeState(element)) {
      cleanupShowing();
      if (throwExceptions) {
        throw validityException(window, 'InvalidStateError', 'The popover attribute changed while the popover was being shown.');
      }
      return;
    }
    validity = validityResult(window, element, false, document);
    if (validity !== true) return invalidExit();
    if (topmostAutoOrHintPopover(document) === null) shouldRestoreFocus = true;
    const state = elementState(element);
    state.openedInPopoverMode = effectiveType;
    state.closeWatcher = { destroyed: false };
  }
  const state = elementState(element);
  state.previouslyFocusedElement = null;
  const originallyFocused = focusedDomAnchor(document);
  addToTopLayer(document, element);
  if (effectiveType === 'hint' && ancestor && elementState(ancestor).openedInPopoverMode === 'auto') {
    docState.hintStackParent = ancestor;
  }
  setVisibility(element, 'showing', markVisibilityChanged);
  state.trigger = source;
  state.implicitAnchorElement = source;
  popoverFocusingSteps(element);
  if (shouldRestoreFocus && popoverAttributeState(element) !== null) {
    state.previouslyFocusedElement = originallyFocused;
  }
  cleanupShowing();
  queuePopoverToggleEventTask(window, element, 'closed', 'open', source, enqueueTask, cancelTask);
}
function firstElementWithId(root, id) {
  const visit = (node) => {
    for (const child of elementChildren(node)) {
      if (child.id === id) return child;
      const found = visit(child);
      if (found) return found;
    }
    return null;
  };
  return visit(root);
}
function shadowIncludingAncestors(node) {
  const ancestors = [];
  for (let current = shadowIncludingParent(node); current; current = shadowIncludingParent(current)) {
    ancestors.push(current);
  }
  return ancestors;
}
function getPopovertargetAssociatedElement(element) {
  element = asWrapper(element);
  const explicit = explicitPopoverTargets.get(element) ?? null;
  if (explicit) {
    return shadowIncludingAncestors(element).some((ancestor) => isShadowIncludingDescendant(explicit, ancestor))
      ? explicit
      : null;
  }
  const content = element.getAttribute('popovertarget');
  if (content === null) return null;
  return firstElementWithId(element.getRootNode(), content);
}
function isDisabledElement(element) {
  return formControlHelpers.isDisabled(element);
}
function buttonTypeState(button) {
  const value = (button.getAttribute('type') ?? '').toLowerCase();
  return ['submit', 'reset', 'button'].includes(value) ? value : 'auto';
}
function isSubmitButtonElement(element) {
  if (!isHtmlElement(element)) return false;
  if (element.localName === 'input') return element.type === 'submit' || element.type === 'image';
  if (element.localName !== 'button') return false;
  const state = buttonTypeState(element);
  return state === 'submit' ||
    (state === 'auto' && !element.hasAttribute('command') && !element.hasAttribute('commandfor') &&
      element.parentElement?.localName !== 'select');
}
function isButtonElement(element) {
  if (!isHtmlElement(element)) return false;
  if (element.localName === 'button') return true;
  return element.localName === 'input' && ['submit', 'image', 'reset', 'button'].includes(element.type);
}
function popoverTargetElement(node) {
  node = asWrapper(node);
  if (!isButtonElement(node) || isDisabledElement(node)) return null;
  if (node.form && isSubmitButtonElement(node)) return null;
  const target = getPopovertargetAssociatedElement(node);
  if (!target || popoverAttributeState(target) === null) return null;
  return target;
}
function popoverTargetActionState(node) {
  const value = (node.getAttribute('popovertargetaction') ?? '').toLowerCase();
  return value === 'show' || value === 'hide' ? value : 'toggle';
}
function runPopoverTargetActivation(window, node, eventTarget, enqueueTask, cancelTask, markVisibilityChanged) {
  node = asWrapper(node);
  eventTarget = asWrapper(eventTarget);
  const popover = popoverTargetElement(node);
  if (!popover) return;
  if (isShadowIncludingInclusiveDescendant(eventTarget, popover) && isShadowIncludingDescendant(popover, node)) return;
  const action = popoverTargetActionState(node);
  const showing = elementState(popover).visibility === 'showing';
  if ((action === 'show' && showing) || (action === 'hide' && !showing)) return;
  if (showing) {
    hidePopover(window, popover, true, true, false, node, enqueueTask, cancelTask, markVisibilityChanged);
    return;
  }
  let validity = false;
  try {
    validity = checkPopoverValidity(window, popover, false, null);
  } catch {
    validity = false;
  }
  if (validity === true) showPopover(window, popover, false, node, enqueueTask, cancelTask, markVisibilityChanged);
}
function requireHTMLElement(window, receiver, method) {
  const element = asWrapper(receiver);
  if (!(element instanceof window.HTMLElement)) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': illegal invocation`);
  }
  return element;
}
function dictionaryObject(value, method) {
  if (value === undefined) return {};
  if (value === null || (typeof value !== 'object' && typeof value !== 'function')) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': the provided value is not an object`);
  }
  return value;
}
function popoverSource(window, options, method) {
  const object = dictionaryObject(options, method);
  if (!('source' in object)) return null;
  const source = object.source;
  if (source === undefined) return null;
  if (!(source instanceof window.HTMLElement)) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': source is not an HTMLElement`);
  }
  return source;
}
function installMethods(window, enqueueTask, cancelTask, markVisibilityChanged) {
  const prototype = window.HTMLElement.prototype;
  if (typeof prototype.showPopover !== 'function') {
    Object.defineProperty(prototype, 'showPopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function showPopoverMethod(options = undefined) {
        const element = requireHTMLElement(window, this, 'showPopover');
        showPopover(window, element, true, popoverSource(window, options, 'showPopover'), enqueueTask, cancelTask, markVisibilityChanged);
      },
    });
  }
  if (typeof prototype.hidePopover !== 'function') {
    Object.defineProperty(prototype, 'hidePopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function hidePopoverMethod() {
        const element = requireHTMLElement(window, this, 'hidePopover');
        hidePopover(window, element, true, true, true, null, enqueueTask, cancelTask, markVisibilityChanged);
      },
    });
  }
  if (typeof prototype.togglePopover !== 'function') {
    Object.defineProperty(prototype, 'togglePopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function togglePopoverMethod(options = undefined) {
        const element = requireHTMLElement(window, this, 'togglePopover');
        let force = null;
        let source = null;
        if (typeof options === 'boolean') {
          force = options;
        } else {
          const object = dictionaryObject(options, 'togglePopover');
          if ('force' in object && object.force !== undefined) force = Boolean(object.force);
          source = popoverSource(window, object, 'togglePopover');
        }
        const showing = elementState(element).visibility === 'showing';
        if (showing && (force === null || force === false)) {
          hidePopover(window, element, true, true, true, null, enqueueTask, cancelTask, markVisibilityChanged);
        } else if (force === null || force === true) {
          showPopover(window, element, true, source, enqueueTask, cancelTask, markVisibilityChanged);
        } else {
          checkPopoverValidity(window, element, showing, null);
        }
        return elementState(element).visibility === 'showing';
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, 'popover')) {
    Object.defineProperty(prototype, 'popover', {
      configurable: true,
      enumerable: true,
      get() {
        requireHTMLElement(window, this, 'popover');
        if (!this.hasAttribute('popover')) return null;
        const value = this.getAttribute('popover').toLowerCase();
        if (value === '' || value === 'auto') return 'auto';
        if (value === 'hint') return 'hint';
        return 'manual';
      },
      set(value) {
        requireHTMLElement(window, this, 'popover');
        if (value === null) this.removeAttribute('popover');
        else this.setAttribute('popover', String(value));
      },
    });
  }
}
function installTargetProperties(window, prototype) {
  if (!Object.getOwnPropertyDescriptor(prototype, 'popoverTargetElement')) {
    Object.defineProperty(prototype, 'popoverTargetElement', {
      configurable: true,
      enumerable: true,
      get() {
        return getPopovertargetAssociatedElement(this);
      },
      set(value) {
        if (value === null) {
          explicitPopoverTargets.delete(this);
          this.removeAttribute('popovertarget');
          return;
        }
        if (!(value instanceof window.Element)) {
          throw new TypeError('popoverTargetElement can only be set to an Element or null');
        }
        this.setAttribute('popovertarget', '');
        explicitPopoverTargets.set(this, value);
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, 'popoverTargetAction')) {
    Object.defineProperty(prototype, 'popoverTargetAction', {
      configurable: true,
      enumerable: true,
      get() {
        return popoverTargetActionState(this);
      },
      set(value) {
        this.setAttribute('popovertargetaction', String(value));
      },
    });
  }
}
function installActivationBehavior(window, enqueueTask, cancelTask, markVisibilityChanged) {
  const buttonImpl = idlUtils.implForWrapper(window.document.createElement('button'));
  const inputImpl = idlUtils.implForWrapper(window.document.createElement('input'));
  const buttonPrototype = Object.getPrototypeOf(buttonImpl);
  const inputPrototype = Object.getPrototypeOf(inputImpl);
  if (!buttonPrototype.__duiPopoverActivationPatched) {
    buttonPrototype._activationBehavior = function activationBehavior(event) {
      const node = asWrapper(this);
      if (isDisabledElement(node) || !documentFullyActive(node.ownerDocument)) return;
      const form = this.form;
      if (form) {
        if (isSubmitButtonElement(node)) {
          form._doRequestSubmit(this);
          return;
        }
        if (buttonTypeState(node) === 'reset') {
          form._doReset();
          return;
        }
        if (buttonTypeState(node) === 'auto') return;
      }
      runPopoverTargetActivation(window, node, event?.target ?? null, enqueueTask, cancelTask, markVisibilityChanged);
    };
    Object.defineProperty(buttonPrototype, '__duiPopoverActivationPatched', { value: true });
  }
  if (!inputPrototype.__duiPopoverActivationPatched) {
    const originalInputActivation = inputPrototype._activationBehavior;
    inputPrototype._activationBehavior = function activationBehavior(event) {
      const node = asWrapper(this);
      if (!this._mutable && this.type !== 'checkbox' && this.type !== 'radio') return;
      originalInputActivation.call(this, event);
      if (this.form && this.type !== 'button') return;
      runPopoverTargetActivation(window, node, event?.target ?? null, enqueueTask, cancelTask, markVisibilityChanged);
    };
    Object.defineProperty(inputPrototype, '__duiPopoverActivationPatched', { value: true });
  }
}
function installRemovingSteps(window, enqueueTask, cancelTask, markVisibilityChanged) {
  const elementImpl = idlUtils.implForWrapper(window.document.createElement('div'));
  let prototype = Object.getPrototypeOf(elementImpl);
  while (prototype && prototype.constructor?.name !== 'HTMLElementImpl') {
    prototype = Object.getPrototypeOf(prototype);
  }
  if (!prototype || prototype.__duiPopoverRemovingPatched) return;
  const originalRemovingSteps = prototype._removingSteps;
  prototype._removingSteps = function removingSteps(isSubtreeRoot, oldAncestor) {
    originalRemovingSteps.call(this, isSubtreeRoot, oldAncestor);
    const element = asWrapper(this);
    if (popoverAttributeState(element) !== null) {
      hidePopover(window, element, false, false, false, null, enqueueTask, cancelTask, markVisibilityChanged);
    }
  };
  Object.defineProperty(prototype, '__duiPopoverRemovingPatched', { value: true });
}
export function installPopoverSupport(window, {
  enqueueTask,
  cancelTask,
  markVisibilityChanged = () => {},
  defineGlobal = (name, value) => {
    Object.defineProperty(window, name, { value, configurable: true, writable: true });
  },
} = {}) {
  installToggleEvent(window, defineGlobal);
  installMethods(window, enqueueTask, cancelTask, markVisibilityChanged);
  installTargetProperties(window, window.HTMLButtonElement.prototype);
  installTargetProperties(window, window.HTMLInputElement.prototype);
  installActivationBehavior(window, enqueueTask, cancelTask, markVisibilityChanged);
  installRemovingSteps(window, enqueueTask, cancelTask, markVisibilityChanged);
  return {
    serializableState(element) {
      element = asWrapper(element);
      if (!(element instanceof window.HTMLElement) || popoverAttributeState(element) === null) return undefined;
      return { open: popoverOpen(element) };
    },
  };
}
