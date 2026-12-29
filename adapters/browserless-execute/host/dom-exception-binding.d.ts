declare module "jsdom/lib/generated/idl/DOMException.js" {
  const binding: {
    install(global: object, names: string[]): void;
    is(value: object): boolean;
    setup(target: object, global: object, args: unknown[]): void;
    create(page: Window & typeof globalThis, args: [string, string]): DOMException;
  };
  export default binding;
}
