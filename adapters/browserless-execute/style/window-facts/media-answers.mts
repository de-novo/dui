// The media features that an execution selects (Media Queries 5 §5.5, §6, §11). The DOM engine has
// one fixed answer for each. A feature in a query is replaced by its answer where the engine
// matches the query; the text of the query stays as it was written.
// @ts-expect-error jsdom ships no types for its own modules.
import MediaListImpl from "jsdom/lib/jsdom/living/css/MediaList-impl.js";
// @ts-expect-error jsdom ships no types for its own modules.
import values from "jsdom/lib/jsdom/living/css/values/value.js";

/** Only the host's discrete features. A bare query has its own answer. */
export type SelectedMedia = Readonly<Record<string, { keyword: string; bare: boolean }>>;
type Query = {
  kind?: string;
  name?: string;
  value?: unknown;
  condition?: unknown;
  values?: Query[];
};
type QueryList = Query[] & { separator: string; types: string[] };

const always: Query = { kind: "media-condition", operator: "and", values: [] } as Query;
const never: Query = { kind: "media-condition", operator: "or", values: [] } as Query;

function withAnswers(query: Query, selected: SelectedMedia): Query {
  switch (query.kind) {
    case "media-feature": {
      const answer = Object.hasOwn(selected, query.name!) ? selected[query.name!] : undefined;
      if (typeof answer?.bare !== "boolean" || typeof answer.keyword !== "string") return query;
      const asked = (query.value as { value: string } | undefined)?.value;
      const matches = asked === undefined ? answer.bare : asked === answer.keyword;
      return matches ? always : never;
    }
    case "media-group":
    case "media-not":
      return { ...query, value: withAnswers(query.value as Query, selected) };
    case "media-condition":
      return { ...query, values: query.values!.map((part) => withAnswers(part, selected)) };
    case "media-query":
      return query.condition
        ? { ...query, condition: withAnswers(query.condition as Query, selected) }
        : query;
    default:
      return query;
  }
}

/** The list for the engine's matcher, with the answers of this execution in it. */
export function answeredQueries(list: QueryList, selected: SelectedMedia): QueryList {
  return values.list(
    list.map((query) => withAnswers(query, selected)),
    list.separator,
    list.types,
  );
}

const written = Symbol("the queries as written");
const answered = Symbol("the queries with their answers");
type MediaList = { [written]: QueryList; [answered]: QueryList | null; _list: QueryList };

/** Whoever matches a media list of a style sheet reads its `_list`; its own members keep what is written. */
export function answerMediaLists(selected: SelectedMedia) {
  const { prototype } = MediaListImpl.implementation;
  let own = 0;
  const amongMembers = (member: Function) =>
    function (this: MediaList, ...input: unknown[]) {
      own += 1;
      try {
        return Reflect.apply(member, this, input);
      } finally {
        own -= 1;
        this[answered] = null;
      }
    };
  for (const key of Reflect.ownKeys(prototype)) {
    if (key === "constructor") continue;
    const descriptor = Object.getOwnPropertyDescriptor(prototype, key)!;
    for (const part of ["get", "set", "value"] as const) {
      if (typeof descriptor[part] === "function") descriptor[part] = amongMembers(descriptor[part]);
    }
    Object.defineProperty(prototype, key, descriptor);
  }
  Object.defineProperty(prototype, "_list", {
    get(this: MediaList) {
      if (own > 0) return this[written];
      return (this[answered] ??= answeredQueries(this[written], selected));
    },
    // The constructor of the engine assigns it.
    set(this: MediaList, list: QueryList) {
      this[written] = list;
      this[answered] = null;
    },
  });
}
