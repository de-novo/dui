// SVG `font-size` presentation attributes in the DOM engine's cascade.
import cssResolver from 'jsdom/lib/jsdom/living/css/resolve.js';
import { getDocumentStyleState } from 'jsdom/lib/jsdom/living/css/utils/style.js';

const resolvedProperty = cssResolver.getResolvedPropertyValue;
export function installSvgFontSizes() {
  cssResolver.getResolvedPropertyValue = function (property, element) {
    const resolved = resolvedProperty(property, element);
    if (property !== 'font-size' || !resolved || element?.namespaceURI !== 'http://www.w3.org/2000/svg') {
      return resolved;
    }
    const states = getDocumentStyleState(element._ownerDocument).elements;
    const pixels = value => Number.isFinite(value) ? `${value}px` : resolved;
    const scaledPixels = (base, factor) => base?.endsWith('px')
      ? pixels(Number(base.slice(0, -2)) * factor) : resolved;
    let scale = 1;
    for (let node = element; node?.namespaceURI === 'http://www.w3.org/2000/svg';
      node = cssResolver.getInheritanceParent(node)) {
      const declarations = states?.get(node)?.declared?.get('font-size');
      if (!declarations) return resolved;
      if (declarations.length) break;
      const attribute = node.getAttributeNS(null, 'font-size');
      if (attribute === null) continue;
      // SVG user units and CSS pixels have the same computed magnitude.
      // Relative attributes accumulate only through otherwise inherited sizes.
      const match = /^([+]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|em|rem|%)?$/i.exec(attribute.trim());
      if (!match) return resolved;
      const value = Number(match[1]);
      const unit = match[2]?.toLowerCase();
      if (!unit || unit === 'px') return pixels(value * scale);
      if (unit === 'rem') {
        const root = element._ownerDocument.documentElement;
        if (root?.namespaceURI !== 'http://www.w3.org/1999/xhtml') return resolved;
        return scaledPixels(resolvedProperty('font-size', root), value * scale);
      }
      scale *= unit === '%' ? value / 100 : value;
    }
    // At a declaration or the SVG boundary, the engine has already
    // computed the inherited base. Never parse a partial or non-pixel value.
    return scale === 1 ? resolved : scaledPixels(resolved, scale);
  };
}
