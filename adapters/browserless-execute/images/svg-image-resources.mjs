// Resources of SVG image and use elements.
import { hostObserver } from '../host/observers.mts';
import { isElement } from '../host/node-type.mts';
import { answerPicture, releasePicture } from '../host/page-objects.mts';
import { window } from '../host/sandbox.mjs';
import { scheduleVirtual } from '../time/timer-arguments.mts';
import { inspectImage } from './image-handles.mts';

const requested = new WeakMap();
// A link with the icon keyword is not a document resource (#1484). The HTML Standard gives it
// fetch setup steps but no steps that process the response for the document, so no load or
// error event reaches the element, and the icon is only used for the browser's own interface.
// It never draws in the viewport. The reference engine was checked: headless Chrome may fetch
// icons for its own interface, but no load or error handler at the element runs. Requesting it
// here would run handlers the reference never runs, and an unavailable icon would block a screen
// it cannot change.
function externalResourceSpec(element) {
  if (!isElement(element)) return null;
  if (element.localName === 'image') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-image', url: href };
  }
  if (element.localName === 'use') {
    const href = element.getAttribute('href') ?? element.getAttribute('xlink:href') ?? '';
    return { type: 'svg-use', url: href };
  }
  return null;
}
function processExternalResource(element) {
  const spec = externalResourceSpec(element);
  if (!spec) return;
  const url = spec.url.trim();
  if (requested.get(element)?.url === url) return;
  const request = { url };
  requested.set(element, request);
  releasePicture(element);
  if (!url || url.startsWith('#')) return;
  const answer = answerPicture(element, spec.type, url);
  if (answer.waits) return;
  const { failed } = answer.bytes ? inspectImage(answer.bytes, answer.contentType, 1, true) : answer;
  scheduleVirtual(() => {
    if (requested.get(element) === request) element.dispatchEvent(new window.Event(failed ? 'error' : 'load'));
  }, 0, [], false);
}
function scanExternalResources(rootNode) {
  if (!rootNode) return;
  processExternalResource(rootNode);
  if (rootNode.querySelectorAll) for (const element of rootNode.querySelectorAll('image,use')) processExternalResource(element);
}
export function installExternalResources() {
  const externalResourceObserver = hostObserver(window, (records) => {
    for (const record of records) {
      if (record.type === 'attributes') processExternalResource(record.target);
      for (const node of record.addedNodes ?? []) scanExternalResources(node);
    }
  });
  externalResourceObserver.observe(window.document, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['href', 'xlink:href'],
  });
  scanExternalResources(window.document);
}
