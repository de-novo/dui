import frames from "jsdom/lib/jsdom/living/nodes/HTMLFrameElement-impl.js";

type Page = Window & typeof globalThis;

// Observe the DOM host's document handles. A page can replace Window.close
// and a frame can receive a new global before the old one is collected.
export function observeFrameLifetime(dispose: (page: Page) => void, attach: (page: Page) => void) {
  const prototype = frames.implementation.prototype;
  const { _removingSteps, _attributeChangeSteps, _postConnectionSteps } = prototype;
  prototype._postConnectionSteps = function (...args) {
    const result = Reflect.apply(_postConnectionSteps, this, args);
    if (this.contentWindow) attach(this.contentWindow);
    return result;
  };
  prototype._removingSteps = function (...args) {
    if (this.contentWindow) dispose(this.contentWindow);
    return Reflect.apply(_removingSteps, this, args);
  };
  prototype._attributeChangeSteps = function (...args) {
    const previous = this.contentWindow;
    const result = Reflect.apply(_attributeChangeSteps, this, args);
    if (previous && previous !== this.contentWindow) dispose(previous);
    if (this.contentWindow && previous !== this.contentWindow) attach(this.contentWindow);
    return result;
  };
}
