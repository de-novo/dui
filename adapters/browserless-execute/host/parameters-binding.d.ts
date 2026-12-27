declare module "whatwg-url/webidl2js-wrapper.js" {
  const idl: {
    URLSearchParams: {
      create(page: Window & typeof globalThis, values: [string | string[][]]): URLSearchParams;
    };
  };
  export default idl;
}
