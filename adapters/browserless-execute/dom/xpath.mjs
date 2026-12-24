// Element paths used to name nodes in every report.

export function xpath(element) {
  const parts = [];
  let current = element;
  while (current && current.nodeType === 1) {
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
