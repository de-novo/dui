// JSDOM's internal CSS grammar returns nested lists and component values.
type CssPart = { name?: string; types?: string[]; value?: string | number | CssPart | CssPart[] };
declare module "jsdom/lib/jsdom/living/css/parse/context.js" {
  export function createVirtualContext(window: Window, rule: string): unknown;
}
declare module "jsdom/lib/jsdom/living/css/parse/parser.js" {
  export function parseGrammar(
    input: string,
    grammar: "<media-query-list>",
    context: unknown,
  ): Parameters<typeof import("./style/window-facts/media-answers.mts").answeredQueries>[0];
  export function parseGrammar(
    input: string,
    grammar: string,
    context: unknown,
  ): CssPart | CssPart[] | null;
  export function parseDestructuredDeclaration(
    name: string,
    input: string,
    important: boolean,
    context: Element | Window,
  ): CssPart | null;
}
declare module "jsdom/lib/jsdom/living/css/properties/shorthands.js" {
  const shorthands: Map<string, string[][]>;
  export default shorthands;
}
declare module "jsdom/lib/jsdom/living/css/serialize.js" {
  export function serializeComponentValue(input: unknown): string;
  export function serializeComponentValues(input: unknown): string;
}
declare module "jsdom/lib/jsdom/living/css/values/value.js" {
  export function isFailure(input: unknown): boolean;
  export function list<T>(
    items: T[],
    separator: string,
    types: string[],
  ): T[] & { separator: string; types: string[] };
}
declare module "data-urls" {
  export default function parse(
    input: string,
  ): { body: Uint8Array<ArrayBuffer>; mimeType: object } | null;
}
