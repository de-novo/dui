// Element paths used to name nodes in every report.
import { nodeTypeOf } from '../host/node-type.mts';

export function xpath(element) {
  const parts = [];
  let current = element;
  while (nodeTypeOf(current) === 1) {
    let index = 1;
    let sibling = current.previousElementSibling;
    while (sibling) {
      if (sibling.localName === current.localName) index += 1;
      sibling = sibling.previousElementSibling;
    }
    parts.unshift(`${current.localName}[${index}]`);
    current = current.parentElement;
  }
  return `/${parts.join('/')}`;
}
