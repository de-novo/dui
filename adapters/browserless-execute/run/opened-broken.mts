// When a page that opened with errors is opened afresh. It can keep what it drew in place of the part
// that failed, also after the repair. But many pages raise an error at every opening and are whole all
// the same, as after a request that nobody answers: loading such a page again would help nobody.
import { loggedErrors, errors as raisedErrors } from "../host/errors.mjs";
import { window } from "../host/sandbox.mjs";
import { currentErrors, isOfReplaced } from "../report/page-errors.mts";

const SAYS_NOTHING = "script, style, template, noscript, link, meta";
const SHOWS_ITSELF =
  "img, svg, canvas, video, audio, iframe, object, embed, input, button, select, textarea, hr, progress, meter";

/** Whether nothing in the body can be seen, whatever its styles are. */
function isEmpty(): boolean {
  const { document, NodeFilter } = window;
  if (!document.body) return true;
  const { SHOW_ELEMENT, SHOW_TEXT, FILTER_ACCEPT, FILTER_SKIP, FILTER_REJECT } = NodeFilter;
  const seen = document.createTreeWalker(document.body, SHOW_ELEMENT | SHOW_TEXT, (node: Node) => {
    if (node.nodeType === node.TEXT_NODE) {
      return node.nodeValue?.trim() ? FILTER_ACCEPT : FILTER_SKIP;
    }
    const element = node as Element;
    if (element.matches(SAYS_NOTHING)) return FILTER_REJECT;
    return element.shadowRoot || element.matches(SHOWS_ITSELF) ? FILTER_ACCEPT : FILTER_SKIP;
  });
  return seen.nextNode() === null;
}

/** Tells of the page as it is now whether the scripts that it loads later need a fresh one. */
export function repairOfOpening(): () => boolean {
  // The page caught these and drew something else.
  const drewInstead = currentErrors(loggedErrors).length > 0;
  const raised = [...raisedErrors];
  if (drewInstead || (raised.length > 0 && isEmpty())) return () => true;
  return () => raised.some(isOfReplaced);
}
