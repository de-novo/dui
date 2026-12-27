declare module "jsdom/lib/generated/idl/HTMLMediaElement.js" {
  const media: {
    is(value: unknown): boolean;
    convert(
      page: Window & typeof globalThis,
      value: object,
    ): Pick<
      HTMLMediaElement,
      | "hasAttribute"
      | "querySelector"
      | "currentSrc"
      | "networkState"
      | "readyState"
      | "duration"
      | "paused"
    >;
  };
  export default media;
}

declare module "jsdom/lib/generated/idl/DOMException.js" {
  const exceptions: {
    create(page: Window & typeof globalThis, args: [string, string]): DOMException;
  };
  export default exceptions;
}
