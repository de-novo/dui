import { dom, rules } from "../worker-rules.mts";
import frames from "jsdom/lib/jsdom/living/nodes/HTMLFrameElement-impl.js";

type Page = Window & typeof globalThis;

// Observe the DOM host's document handles. A page can replace Window.close
// and a frame can receive a new global before the old one is collected.
export function observeFrameLifetime(dispose: (page: Page) => void, attach: (page: Page) => void) {
  function notify(previous: Page | null, current: Page | null) {
    const effects = rules.dui_frame_change(!!previous, !!current, previous === current);
    if (effects & dom.FRAME_DISPOSE) dispose(previous!);
    if (effects & dom.FRAME_ATTACH) attach(current!);
  }
  const prototype = frames.implementation.prototype;
  const { _removingSteps, _attributeChangeSteps, _postConnectionSteps } = prototype;
  prototype._postConnectionSteps = function (...args) {
    const result = Reflect.apply(_postConnectionSteps, this, args);
    notify(null, this.contentWindow);
    return result;
  };
  prototype._removingSteps = function (...args) {
    notify(this.contentWindow, null);
    return Reflect.apply(_removingSteps, this, args);
  };
  prototype._attributeChangeSteps = function (...args) {
    const previous = this.contentWindow;
    const result = Reflect.apply(_attributeChangeSteps, this, args);
    notify(previous, this.contentWindow);
    return result;
  };
}
