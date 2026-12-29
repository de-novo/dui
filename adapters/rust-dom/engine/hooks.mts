// What other files hear of. They set these functions once.
export const hooks = {
  /** The element with the focus cannot have it any more. */
  focusLost() {},
  /** The page asked for something that no document here does, such as another page. */
  notImplemented(_what: string) {},
};
