export function nodeStart(source: unknown, node: unknown): number;
export function hasDeclareModifier(node: unknown): boolean;
export function forEachNode(node: unknown, visit: (node: any) => void): void;
export function isConstIdentifierDeclaration(declaration: unknown): boolean;
export function declarationNode(declaration: unknown): any;
