export declare const shellElements: WeakSet<Element>;
export declare const shippedPaths: WeakMap<Element, string>;
export declare function provenanceFor(element: Element): unknown;
export declare function onElementCreated(listener: (element: Element, stack: string) => void): void;
/** How a script made an element, and where in the files of the page. */
export declare const elementProvenance: WeakMap<
  Element,
  { generated: { file: string; line: number; column: number } | null }
>;
export declare function captureGeneratedFrame(): {
  file: string;
  line: number;
  column: number;
} | null;
