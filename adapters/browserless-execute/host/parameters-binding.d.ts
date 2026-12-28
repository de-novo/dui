declare module "whatwg-url/webidl2js-wrapper.js" {
  const idl: {
    URL: {
      is(value: object): boolean;
      install(global: object, names: string[]): void;
    };
    URLSearchParams: {
      is(value: object): boolean;
      install(global: object, names: string[]): void;
      create(page: object, values: [string | string[][]]): URLSearchParams;
    };
  };
  export default idl;
}
