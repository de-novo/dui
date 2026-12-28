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
