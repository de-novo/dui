type Value = { kind: string; unit?: string; value?: unknown };
type Tree = { id?: string; style?: { property: string; value: Value }[]; children?: Tree[] };
type Host = { host: string; source: string; options: string[] };
type Ledger = {
  hosts: Record<string, Host>;
  cells: Record<string, string>;
  series?: Record<string, Record<string, string>>;
};
type PictureUse = { name: string; uses: ReadonlySet<string> };
type Screen = { width: number; height: number };
export const proofsPath: string;
export function cellUses(root: Tree, found?: Set<string>): Set<string>;
export function withoutCell<T extends Tree>(root: T, cell: string): T;
export function readProofs(file?: string): Ledger;
export function writeHostProofs(
  host: string,
  entry: Host,
  findings: Record<string, string>,
  file?: string,
): void;
export function hostFindings(input: {
  wanted: Iterable<string>;
  equal: PictureUse[];
  unequal: PictureUse[];
  shown: ReadonlyMap<string, { shown?: string; unseen?: string }>;
}): Record<string, string>;
export function isProof(finding: string): boolean;
export function valueWords(value: Value): string;
type Length = { kind: "length"; value: number; unit: string };
type Bound = { value: number; unit: "px" };
export function sameLength(
  value: Value,
  form: string,
  context: { fontSize?: number; rootFontSize?: number; screen?: Screen },
): Length | { kind: "clamp"; min: Bound; preferred: Bound; max: Bound } | undefined;

type ProofModel = {
  components: { root: Tree; location: object }[];
  documentStyle?: { rootFontSize?: { value: number } };
  tokens?: object[];
};
export function rewrittenModel<T extends ProofModel>(
  model: T,
  proven: string,
  form: string,
  screen: Screen,
): { model: T; original: Value } | undefined;
