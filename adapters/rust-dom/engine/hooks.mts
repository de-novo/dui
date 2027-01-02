// What other files hear of. They set these functions once.
export const hooks = {
  /** The element with the focus cannot have it any more. */
  focusLost() {},
  prepareFrame(_child: Window & typeof globalThis, _detached: () => boolean) {},
  /** The tasks of a worker end with it. The page needs no owner. */
  later(_run: () => void, _owner?: object): void {
    throw new Error("The tasks of the page are not installed");
  },
  usedSize(_element: Element, _name: string, _borderBox: boolean): number | undefined {
    throw new Error("Layout reads are not installed");
  },
  /** The page asked for something that no document here does, such as another page. */
  notImplemented(_what: string) {},
};
