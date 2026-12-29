// The bundled GraphQL library owns parsing and schema/document validation.
// Keep its live schemas inside this bounded invocation.
import { readFileSync } from "node:fs";
import {
  buildASTSchema,
  buildClientSchema,
  introspectionFromSchema,
  lexicographicSortSchema,
  parse,
  validate,
  validateSchema,
  visit,
  type IntrospectionQuery,
} from "graphql";

type Input = {
  schemas: ({ sdl: string } | { introspection: string })[];
  queries: string[];
  origins: unknown[];
};

const input: Input = JSON.parse(readFileSync(process.argv[2], "utf8"));
const documents = input.queries.map((query) => {
  try {
    return { document: parse(query, { noLocation: true }) };
  } catch (error) {
    return { error: (error as Error).message };
  }
});
const schemas = input.schemas.map((source) => {
  try {
    const schema =
      "sdl" in source
        ? buildASTSchema(parse(source.sdl))
        : buildClientSchema({ __schema: JSON.parse(source.introspection) } as IntrospectionQuery);
    const errors = validateSchema(schema);
    if (errors.length) return { errors };
    return {
      identity: introspectionFromSchema(lexicographicSortSchema(schema), {
        descriptions: false,
        directiveIsRepeatable: true,
        inputValueDeprecation: true,
        schemaDescription: false,
        specifiedByUrl: true,
      }).__schema,
      types: introspectionFromSchema(schema, { descriptions: false, typeDepth: 66 }).__schema,
      validation: documents.map(({ document }) =>
        document ? validate(schema, document).map((error) => error.message) : null,
      ),
    };
  } catch (error) {
    return { error: (error as Error).message };
  }
});
// Use the library's visitor to transport nested selection sets by index.
// A deep document must not exceed the JSON decoder depth for the whole batch.
const trees = documents.map(({ document, error }) => {
  if (!document) return { error };
  const sets: unknown[] = [];
  const directives: unknown[] = [];
  const root = visit(document, {
    SelectionSet: {
      leave(node) {
        return sets.push(node) - 1;
      },
    },
    Directive: {
      leave(node) {
        directives.push(node);
      },
    },
    ListValue: {
      leave() {
        return null;
      },
    },
    ObjectValue: {
      leave() {
        return null;
      },
    },
  });
  return { document: { root, sets, directives } };
});
process.stdout.write(JSON.stringify({ schemas, documents: trees, origins: input.origins }));
