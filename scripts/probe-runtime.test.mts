import assert from "node:assert/strict";
import test from "node:test";

const bound = "route element nesting exceeded the deterministic enumeration bound";

for (const shape of ["element", "array"]) {
  for (const depth of [50, 20_000]) {
    test(`route probe bounds ${depth} nested ${shape}s and keeps siblings`, async () => {
      // Each probe owns its own capture and deduplication state.
      const path = "../crates/dui/src/executed_routes/probe-runtime.mjs";
      const probe = await import(`${path}?${shape}-${depth}`);
      const route = (path: string) => ({ type: "Route", props: { path } });
      let tree: unknown = route("too-deep");
      for (let i = 0; i < depth; i++) {
        tree = shape === "array" ? [tree] : { type: "div", props: { children: tree } };
      }
      const children = [[route("first")], tree, route("last")];
      const { routes } = probe.captureRoutes(children, { pathnameBase: "/app" }, "");
      assert.deepEqual(routes, [{ path: "/app/first" }, { path: "/app/last" }]);
      probe.captureRoutes(children, { pathnameBase: "/app" }, "");
      await probe.finishProbe();
      const { result } = Reflect.get(globalThis, "__duiRouteProbe");
      assert.deepEqual(result.unsupportedGenerators, [{ route: "/app", reason: bound }]);
      assert.equal(result.captures.length, 1);
    });
  }
}
