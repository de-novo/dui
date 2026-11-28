// Authored box from the model style channel. Not part of the field wrapper.
// The product card drops an input before it paints these declarations.

function cssValue(value) {
  if (!value || value.when) return null;
  if (value.kind === "length" && typeof value.value === "number" && value.unit === "px") return `${value.value}px`;
  if (value.kind === "keyword" && typeof value.value === "string") return value.value;
  if (value.kind === "color" && typeof value.value === "string") return value.value;
  return null;
}

function cssProperty(property) {
  return property.replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`);
}

function walk(node, visit) {
  if (!node) return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}

export function authoredBoxes(model) {
  const boxes = [];
  for (const component of model.components || []) {
    walk(component.root, (node) => {
      if (node.kind !== "element" || node.tag !== "input") return;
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
    });
  }
  return boxes;
}

export function applyBoxes(doc, boxes) {
  const inputs = [...doc.querySelectorAll("input")];
  if (inputs.length !== boxes.length) return { applied: false, reason: `inputs ${inputs.length} boxes ${boxes.length}` };
  boxes.forEach((box, index) => {
    for (const [property, value] of Object.entries(box.style)) inputs[index].style.setProperty(property, value);
  });
  return { applied: true, count: boxes.length };
}
