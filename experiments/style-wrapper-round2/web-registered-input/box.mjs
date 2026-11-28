// Authored box from the model style channel. Applied by node id inside one card.
// The text drawer does not read these declarations.

function cssValue(value) {
  if (!value || value.when) return null;
  if (value.kind === "length" && typeof value.value === "number" && value.unit === "px") return `${value.value}px`;
  if (value.kind === "keyword" && typeof value.value === "string") return value.value;
  if (value.kind === "color" && typeof value.value === "string") return value.value;
  return null;
}

function cssProperty(property) {
  return property.replace(/[A-Z]/g, (character) => `-${character.toLowerCase()}`);
}

function elementChildren(node) {
  return (node.children || []).filter((child) => child && child.kind === "element");
}

function modelId(node) {
  if (!node) return null;
  if (node.dataset && node.dataset.modelNode) return node.dataset.modelNode;
  if (node.getAttribute) {
    const value = node.getAttribute("data-model-node");
    if (value) return value;
  }
  return null;
}

function find(node, id) {
  if (!node) return null;
  if (modelId(node) === id) return node;
  for (const child of [...(node.children || [])]) {
    const found = find(child, id);
    if (found) return found;
  }
  return null;
}

export function authoredBoxes(model, componentId) {
  const component = (model.components || []).find((item) => item.id === componentId);
  if (!component) throw Error("missing component " + componentId);
  const boxes = [];
  function walk(node) {
    if (node.kind === "element" && node.tag === "input") {
      const style = {};
      const skipped = [];
      for (const declaration of node.style || []) {
        if (declaration.when) {
          skipped.push({ property: declaration.property, reason: "conditional style" });
          continue;
        }
        const value = cssValue(declaration.value);
        if (!value) {
          skipped.push({ property: declaration.property, reason: "unresolved style value" });
          continue;
        }
        style[cssProperty(declaration.property)] = value;
      }
      boxes.push({ id: node.id, style, skipped });
    }
    for (const child of elementChildren(node)) walk(child);
  }
  walk(component.root);
  return boxes;
}

export function applyBoxes(doc, rootId, boxes) {
  const start = (doc && doc.body) || (doc && doc.documentElement) || doc;
  const root = find(start, rootId);
  if (!root) return { applied: false, reason: "card root is not in this document" };
  let count = 0;
  for (const box of boxes || []) {
    const node = find(root, box.id);
    if (!node || node === root) return { applied: false, reason: "missing box node " + box.id };
    if (!node.style || !node.style.setProperty) return { applied: false, reason: "node has no style" };
    for (const [property, value] of Object.entries(box.style || {})) node.style.setProperty(property, value);
    count += 1;
  }
  return { applied: true, count };
}
