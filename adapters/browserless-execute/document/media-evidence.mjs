// The images of the document as evidence.
import { localName } from '../host/node-type.mts';
import { xpath } from '../host/paths.mts';
import { window } from '../host/sandbox.mjs';
import { serializedImageEvidence, trackedImages } from '../images/image-loading.mjs';

export function serializeMediaEvidence() {
  const images = [];
  const seen = new Set();
  const add = (element) => {
    if (seen.has(element)) return;
    seen.add(element);
    const connected = element.isConnected;
    const image = serializedImageEvidence(element);
    if (image) images.push({ xpath: connected ? xpath(element) : null, ...image });
  };
  const visit = (element) => {
    if (localName(element) === 'img') add(element);
    for (const child of element.children) visit(child);
  };
  for (const child of window.document.documentElement.children) visit(child);
  for (const element of trackedImages) add(element);
  return { images };
}
