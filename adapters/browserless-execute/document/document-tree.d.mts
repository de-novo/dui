// The layout transport visits serialized element attributes. The remaining
// node facts pass unchanged to the Rust layout process.
type Entry = {
  kind: string;
  attributes?: Record<string, string>;
  children?: Entry[];
};

export declare function serializeNode(
  node: Node,
  insertedByTimer?: boolean,
  exactTimeState?: boolean,
  nodePath?: string,
): Entry | null;

export declare function serializeDocumentTree(exactTimeState?: boolean): Entry | null;
