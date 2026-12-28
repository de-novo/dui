type EngineError = Error & { type: string };
export declare const dom: {
  virtualConsole: {
    on(name: "jsdomError", hear: (error: EngineError) => void): void;
  };
};
export declare const window: Window & typeof globalThis;
export declare function recordMissingBrowserApi(name: string): void;
export declare const context: import("node:vm").Context;
export declare function define(name: string, value: unknown, target?: object): void;
