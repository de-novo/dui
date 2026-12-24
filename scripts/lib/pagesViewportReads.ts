import assert from "node:assert/strict";

export function viewportReads() {
  const observed: string[] = [];
  const expected: string[] = [];
  return {
    request(file: string) {
      if (/^\/demo\/archive\/[^/]+\/(?:source-model|expanded-model[^/]*)\.json$/.test(file))
        observed.push(file);
    },
    painted(project: string, width: number) {
      assert(width === 390 || width === 1440);
      const file =
        "/demo/archive/" +
        project +
        "/expanded-model" +
        (width === 390 ? "" : "-1440x920") +
        ".json";
      if (!expected.includes(file)) expected.push(file);
      assert.deepEqual(
        observed,
        expected,
        project + " unexpected viewport model reads at " + width,
      );
    },
  };
}
