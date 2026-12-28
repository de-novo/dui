declare module "jsdom/lib/jsdom/living/nodes/HTMLInputElement-impl.js" {
  interface Input {
    readonly _globalObject: Window & typeof globalThis;
    readonly type: string;
    readonly _minimum: number | null;
    readonly _maximum: number | null;
    value: string;
    valueAsNumber: number;
    valueAsDate: Date | null;
    readonly _convertNumberToString: (value: number) => string;
    getAttributeNS(namespace: null, name: string): string | null;
    _getValue(): string;
    _attributeChangeSteps(
      name: string,
      oldValue: string | null,
      value: string | null,
      namespace: string | null,
    ): void;
    _formReset(): void;
    _cloningSteps(copy: Input): void;
    _stepUpdate(count: number, up: boolean): void;
    _isStepAligned(value: number): boolean;
  }
  const input: { implementation: { prototype: Input } };
  export default input;
}
