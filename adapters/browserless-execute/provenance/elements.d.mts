export declare function onElementCreated(listener: (element: Element, stack: string) => void): void;
/** How a script made an element, and where in the files of the page. */
export declare const elementProvenance: WeakMap<
  Element,
  { generated: { file: string; line: number; column: number } | null }
>;
