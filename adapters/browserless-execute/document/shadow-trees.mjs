// Shadow trees: what of them is proven, and their serialization inside the boundary.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { popoverSupport } from '../dom/popover-host.mjs';
import { nodeTypeOf } from '../host/node-type.mts';
import { window } from '../host/sandbox.mjs';
import {
  cssomStylesheetText, linkedStylesheetEvidence, styleElementEvidence, stylesheetMedia,
  stylesheetOwner,
} from '../style/stylesheets.mjs';
import { scriptEffectNames } from '../time/script-animations.mjs';
import {
  timeInsertedNodes, timeMutatedElements, timerInsertedNodes, timerMutatedElements,
} from '../time/time-mutations.mjs';
import { settleTime } from '../time/time-states.mjs';
import { virtualTimers } from '../time/virtual-tasks.mjs';
import { formControlState } from './form-controls.mjs';

// The public shadowRoot accessor hides closed roots. Neither mode is in
// the light DOM, so neither can be counted as an empty box.
export function hasShadowTree(element) {
  return !!idlUtils.implForWrapper(element)?._shadowRoot;
}

// Snapshot the boundary together with the light tree. Never serialize closed
// contents or expose shadow-local text, form state, selectors or CSS as document
// data. Prove the light tree at this instant, including any empty,
// out-of-flow announcement region, without manufacturing source nodes.
const shadowMode = Object.getOwnPropertyDescriptor(window.ShadowRoot.prototype, 'mode').get;
const shadowAdopted = Object.getOwnPropertyDescriptor(window.ShadowRoot.prototype, 'adoptedStyleSheets').get;
const slotAssignment = window.HTMLSlotElement.prototype.assignedNodes;
const shadowFirst = Object.getOwnPropertyDescriptor(window.Node.prototype, 'firstChild').get;
const shadowNext = Object.getOwnPropertyDescriptor(window.Node.prototype, 'nextSibling').get;
const shadowAttrs = Object.getOwnPropertyDescriptor(window.Element.prototype, 'attributes').get;
const shadowStyle = Object.getOwnPropertyDescriptor(window.HTMLElement.prototype, 'style').get;
const shadowTag = Object.getOwnPropertyDescriptor(window.Element.prototype, 'localName').get;
const shadowAttribute = window.Element.prototype.getAttribute;
// A visually clipped region can still carry accessibility content. Require
// an empty live region, no light children and no other style or scroll source.
// Keep only enumerated facts, never the internal id or announcement text.
function emptyLiveRegion(host, child) {
  if (shadowFirst.call(host) || !(child instanceof window.HTMLElement) ||
      !['div', 'span'].includes(shadowTag.call(child)) || shadowFirst.call(child)) return;
  const attrs = shadowAttrs.call(child);
  if (attrs.length > 4 || Array.from(attrs).some(a => !['style', 'role', 'aria-live', 'id'].includes(a.name))) return;
  const live = shadowAttribute.call(child, 'aria-live');
  const role = shadowAttribute.call(child, 'role');
  if (!['polite', 'assertive'].includes(live) || !['status', 'alert'].includes(role)) return;
  const style = shadowStyle.call(child);
  if (style.length > 48 || style.position !== 'absolute' ||
      !/^rect\(0(?:px)?(?:,?\s+0(?:px)?){3}\)$/.test(style.clip) ||
      style.overflowX !== 'hidden' || style.overflowY !== 'hidden' ||
      !['0px', '1px'].includes(style.width) || !['0px', '1px'].includes(style.height)) return;
  for (const side of ['Top', 'Right', 'Bottom', 'Left']) {
    if (style['padding' + side] !== '0px' || style['border' + side + 'Width'] !== '0px' ||
        style['margin' + side] !== (style[side === 'Top' || side === 'Bottom' ? 'height' : 'width'] === '1px' ? '-1px' : '0px')) return;
  }
  for (const name of style) {
    if (!/^(?:position|height|width|clip|overflow-[xy]|overflow-wrap|white-space-collapse|white-space-trim|text-wrap-mode|(?:padding|margin)-(?:top|right|bottom|left)|border-(?:top|right|bottom|left)-(?:width|style|color)|border-image-(?:source|slice|width|outset|repeat))$/.test(name)) return;
  }
  if (style.borderImageSource !== 'none') return;
  return { live, role, empty: true, absolute: true, zeroClip: true, contained: true };
}
const MAX_SHADOW_NODES_PER_ROOT = 2048;
const MAX_SHADOW_NODES_PER_DOCUMENT = 16384;
const MAX_SHADOW_LIGHT_CHILDREN = 16384;
const MAX_SHADOW_TEXT_CHARS = 65536;
const MAX_SHADOW_SHEETS = 64;
const MAX_SHADOW_SHEET_CHARS = 1024 * 1024;
const MAX_SHADOW_SHEET_TOTAL_CHARS = 4 * 1024 * 1024;
let shadowNodeBudget = MAX_SHADOW_NODES_PER_DOCUMENT;
export function resetShadowNodeBudget() {
  shadowNodeBudget = MAX_SHADOW_NODES_PER_DOCUMENT;
}

function shadowSlotMode(root) {
  return typeof root.slotAssignment === 'string' ? root.slotAssignment : 'named';
}
function shadowOmission(base, cause, reason) {
  return {
    ...base,
    projection: 'omitted',
    omittedCause: cause,
    reason,
    ...(cause === 'truncated' ? { truncated: true } : {}),
  };
}
function slottableLightChildren(host) {
  return [...host.childNodes].filter((node) => {
    const type = nodeTypeOf(node);
    return type === 1 || type === 3;
  });
}
function inspectShadowTree(root) {
  const out = {
    nodes: 0, slots: 0, nestedHosts: 0, styleOwners: 0, truncated: false,
  };
  const first = shadowFirst.call(root);
  const pending = first ? [first] : [];
  while (pending.length) {
    if (out.nodes >= MAX_SHADOW_NODES_PER_ROOT) {
      out.truncated = true;
      return out;
    }
    const node = pending.pop();
    const type = nodeTypeOf(node);
    out.nodes += 1;
    if (type === 3 && (node.nodeValue ?? '').length > MAX_SHADOW_TEXT_CHARS) {
      out.truncated = true;
      return out;
    }
    if (node instanceof window.HTMLSlotElement) out.slots += 1;
    if (type === 1) {
      if (hasShadowTree(node)) out.nestedHosts += 1;
      if (node.localName === 'style' || node.localName === 'link') out.styleOwners += 1;
    }
    const next = shadowNext.call(node);
    const child = shadowFirst.call(node);
    if (next) pending.push(next);
    if (child) pending.push(child);
  }
  return out;
}
function shadowSheetOutput(kind, ownerPath, node, sheet, evidence) {
  const out = {
    kind,
    ...(ownerPath ? { ownerPath } : {}),
    ...(kind === 'link' ? { href: node?.getAttribute('href') ?? '' } : {}),
    media: stylesheetMedia(sheet, node),
    disabled: Boolean(sheet?.disabled ?? node?.disabled),
    status: evidence.status,
  };
  if (evidence.status === 'readable') {
    const cssText = String(evidence.cssText ?? '');
    if (cssText.length <= MAX_SHADOW_SHEET_CHARS) {
      out.cssText = cssText;
    } else {
      out.status = 'unreadable';
      out.reason = `shadow stylesheet exceeds the ${MAX_SHADOW_SHEET_CHARS}-character evidence bound`;
    }
  } else {
    out.reason = String(evidence.reason ?? `${kind} stylesheet is not readable`);
  }
  return out;
}
function collectShadowStylesheets(root, pathByNode, adopted) {
  const owners = [];
  const visit = (parent) => {
    for (const child of parent.childNodes) {
      if (nodeTypeOf(child) === 1) {
        if (stylesheetOwner(child)) owners.push(child);
        visit(child);
      }
    }
  };
  visit(root);
  if (owners.length + adopted.length > MAX_SHADOW_SHEETS) {
    return { error: `shadow root exceeds the ${MAX_SHADOW_SHEETS}-stylesheet evidence bound` };
  }
  const sheets = [];
  let totalChars = 0;
  const pushSheet = (kind, node, sheet, evidence) => {
    const ownerPath = node ? pathByNode.get(node) : undefined;
    const out = shadowSheetOutput(kind, ownerPath, node, sheet, evidence);
    if (out.cssText) {
      totalChars += out.cssText.length;
      if (totalChars > MAX_SHADOW_SHEET_TOTAL_CHARS) {
        delete out.cssText;
        out.status = 'unreadable';
        out.reason = `shadow root exceeds the ${MAX_SHADOW_SHEET_TOTAL_CHARS}-character total stylesheet evidence bound`;
      }
    }
    sheets.push(out);
  };
  for (const node of owners) {
    const kind = node.localName;
    const sheet = node.sheet ?? null;
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    pushSheet(kind, node, sheet, evidence);
  }
  adopted.forEach((sheet) => {
    pushSheet('adopted', null, sheet, cssomStylesheetText(sheet));
  });
  return { sheets };
}
function collectShadowSlots(root, host, pathByNode) {
  const hostChildren = [...host.childNodes];
  if (hostChildren.length > MAX_SHADOW_LIGHT_CHILDREN) {
    return { error: `shadow host exceeds the ${MAX_SHADOW_LIGHT_CHILDREN}-light-child evidence bound` };
  }
  const slots = [];
  const visit = (parent) => {
    for (const child of parent.childNodes) {
      if (nodeTypeOf(child) !== 1) continue;
      if (child instanceof window.HTMLSlotElement) {
        let assigned;
        try {
          assigned = slotAssignment.call(child, { flatten: false });
        } catch (error) {
          return { error: `slot assignment is unreadable: ${error instanceof Error ? error.message : String(error)}` };
        }
        const entries = [];
        for (const node of assigned) {
          const type = nodeTypeOf(node);
          if (type !== 1 && type !== 3) {
            return { error: 'slot assignment contains a non-slottable node' };
          }
          const lightIndex = hostChildren.indexOf(node);
          if (lightIndex < 0) return { error: 'slot assignment does not identify a direct light child' };
          entries.push({
            kind: type === 1 ? 'element' : 'text',
            lightIndex,
          });
        }
        slots.push({
          path: pathByNode.get(child),
          name: shadowAttribute.call(child, 'name') ?? '',
          assigned: entries,
        });
      }
      const nested = visit(child);
      if (nested) return nested;
    }
    return null;
  };
  const error = visit(root);
  if (error) return error;
  return { slots };
}
// The first evidence bound this tree exceeds, in words, or null.
function exceededShadowBound(host, inspection) {
  if (inspection.truncated) {
    return `shadow tree exceeds the ${MAX_SHADOW_NODES_PER_ROOT}-node or ${MAX_SHADOW_TEXT_CHARS}-character text evidence bound`;
  }
  if (inspection.nodes > shadowNodeBudget) {
    return `shadow tree exceeds the ${MAX_SHADOW_NODES_PER_DOCUMENT}-node document evidence budget`;
  }
  if (slottableLightChildren(host).length > MAX_SHADOW_LIGHT_CHILDREN) {
    return `shadow host exceeds the ${MAX_SHADOW_LIGHT_CHILDREN}-light-child evidence bound`;
  }
  return null;
}
function serializeShadowChildren(root, insertedByTimer, exactTimeState, pathByNode) {
  const ordinals = new Map();
  return [...root.childNodes].map((child, childIndex) => {
    let path = '';
    if (nodeTypeOf(child) === 1) {
      const tag = child.localName;
      const index = (ordinals.get(tag) ?? 0) + 1;
      ordinals.set(tag, index);
      path = `/${tag}[${index}]`;
    }
    const serialized = serializeShadowNode(child, insertedByTimer, exactTimeState, path, pathByNode);
    if (serialized) serialized.childIndex = childIndex;
    return serialized;
  }).filter(Boolean);
}
// A tree with one unstyled node can be an empty live region or a plain default slot.
function simplifyShadowProjection(boundary, host, root) {
  const first = shadowFirst.call(root);
  if (boundary.nodes === 1 && boundary.adoptedSheets === 0 && boundary.nestedHosts === 0 && boundary.styleOwners === 0) {
    if (!boundary.slots) {
      const region = emptyLiveRegion(host, first);
      if (region) {
        boundary.projection = 'empty-live-region';
        boundary.region = region;
      }
    } else if (!shadowAttrs.call(first).length) {
      const assigned = slotAssignment.call(first);
      boundary.assigned = assigned.length;
      const slottables = slottableLightChildren(host);
      if (assigned.length === slottables.length) {
        let identical = true;
        for (const [index, child] of slottables.entries()) {
          if (child !== assigned[index]) identical = false;
        }
        if (identical) boundary.projection = 'default-slot';
      }
    }
  }
}
export function shadowBoundary(host, insertedByTimer = false, exactTimeState = false) {
  const impl = idlUtils.implForWrapper(host)?._shadowRoot;
  if (!impl) return undefined;
  const root = idlUtils.wrapperForImpl(impl);
  const slotAssignmentMode = shadowSlotMode(root);
  if (shadowMode.call(root) !== 'open') {
    return {
      version: 1,
      mode: 'closed',
      slotAssignment: slotAssignmentMode,
      projection: 'omitted',
      omittedCause: 'closed',
    };
  }
  const inspection = inspectShadowTree(root);
  let adopted;
  try {
    adopted = Array.from(shadowAdopted.call(root) ?? []);
  } catch (error) {
    adopted = null;
    return shadowOmission({
      version: 1,
      mode: 'open',
      slotAssignment: slotAssignmentMode,
      nodes: inspection.nodes,
      slots: inspection.slots,
      nestedHosts: inspection.nestedHosts,
      styleOwners: inspection.styleOwners,
      lightChildCount: slottableLightChildren(host).length,
    }, 'unsupported', `adoptedStyleSheets is unreadable: ${error instanceof Error ? error.message : String(error)}`);
  }
  const boundary = {
    version: 1,
    mode: 'open',
    slotAssignment: slotAssignmentMode,
    projection: 'omitted',
    nodes: inspection.nodes,
    slots: inspection.slots,
    nestedHosts: inspection.nestedHosts,
    styleOwners: inspection.styleOwners,
    adoptedSheets: adopted.length,
    lightChildCount: slottableLightChildren(host).length,
  };
  const exceeded = exceededShadowBound(host, inspection);
  if (exceeded) return shadowOmission(boundary, 'truncated', exceeded);

  shadowNodeBudget -= inspection.nodes;
  const pathByNode = new Map();
  const children = serializeShadowChildren(root, insertedByTimer, exactTimeState, pathByNode);
  const slotsEvidence = collectShadowSlots(root, host, pathByNode);
  if (slotsEvidence.error) {
    return shadowOmission(boundary, 'unsupported', slotsEvidence.error);
  }
  const sheetsEvidence = collectShadowStylesheets(root, pathByNode, adopted);
  if (sheetsEvidence.error) {
    return shadowOmission(boundary, 'unsupported', sheetsEvidence.error);
  }
  boundary.children = children;
  boundary.slotAssignments = slotsEvidence.slots;
  boundary.styleSheets = sheetsEvidence.sheets;
  boundary.projection = 'represented';
  simplifyShadowProjection(boundary, host, root);
  return boundary;
}

export function serializationTimeState(node, insertedByTimer, exactTimeState) {
  // A subtree a late callback inserted is time-dependent as a whole; an element whose
  // attributes or text it changed is time-dependent itself. A never-settled document has no
  // quiet settle time, so every observed timer or animation-frame mutation is dependent on
  // where the drain bound stopped that unfinished timeline.
  const neverSettled = settleTime === null && virtualTimers.size > 0;
  const inserted = !exactTimeState && (insertedByTimer
    || timeInsertedNodes.has(node)
    || (neverSettled && timerInsertedNodes.has(node)));
  const timeDependent = !exactTimeState && (inserted
    || timeMutatedElements.has(node)
    || (neverSettled && timerMutatedElements.has(node)));
  return { inserted, timeDependent };
}

function serializeShadowNode(node, insertedByTimer = false, exactTimeState = false, nodePath = '', pathByNode = new Map()) {
  const type = nodeTypeOf(node);
  if (type === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (type !== 1) return null;
  const { inserted, timeDependent } = serializationTimeState(node, insertedByTimer, exactTimeState);
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  if (nodePath) pathByNode.set(node, nodePath);
  const ordinals = new Map();
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    control: formControlState(node),
    popover: popoverSupport.serializableState(node),
    shadowPath: nodePath,
    shadowBoundary: shadowBoundary(node, inserted, exactTimeState),
    timeDependent: timeDependent || undefined,
    scriptEffects: scriptEffectNames(node),
    children: [...node.childNodes].map((child, childIndex) => {
      let path = '';
      if (nodeTypeOf(child) === 1) {
        const tag = child.localName;
        const index = (ordinals.get(tag) ?? 0) + 1;
        ordinals.set(tag, index);
        path = `${nodePath}/${tag}[${index}]`;
      }
      const serialized = serializeShadowNode(child, inserted, exactTimeState, path, pathByNode);
      if (serialized) serialized.childIndex = childIndex;
      return serialized;
    }).filter(Boolean),
  };
}
