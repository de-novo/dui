# Class initial state for the Cal.com error boundary

Pinned class: Cal.com `ae027bb70e694e2d2c44569f398d6cbcee0389b1`, `packages/ui/components/errorBoundary/ErrorBoundary.tsx`. The measurement copy was extracted and not vendored. Product base is `b0c4817` (locale from #500). This change does not include the #507 `appRoot` wiring.

The constructor assigns one closed record, `{ error: null, errorInfo: null }`. `componentDidCatch` calls `setState` and is not executed. That record supports 3 of 3 gates that previously needed a separate no-error expression override:

| Gate in `render` | Before | After |
| --- | --- | --- |
| `this.state.error !== null && "digest" in this.state.error && this.state.error.digest === "NEXT_NOT_FOUND"` | one opaque expression | binary `!==`, `in`, and `===` on slot paths `error` and `error.digest` |
| `this.state.errorInfo` | opaque | local slot path `errorInfo` |
| `this.state.error` before `toString()` | opaque | local slot path `error` |

The initial `error !== null` comparison is false, so `&&` short-circuits. The model does not replace any condition with literal `false`. `this.state.error.toString()` stays an invoke of slot path `["error", "toString"]`. It is not called and is not on the arm taken from the initial record. A key missing from the closed record stays opaque. An explicit slot override can still select the not-found arm or the error arm.

Session, query, and empty-search inputs are unchanged. They are not class state.

## Checks

`cargo +1.100.0 test -p dui-lang-typescript --test class_initial_state`: 5 passed. The tests use an unrelated synthetic class, including competing field and constructor writes, constructor `setState`, a conditional write, a prop fallback, an unknown or reassigned identifier, a missing key, a prop named `state`, separate classes, and a warm edit that matches a cold extract.

`node --test apps/canvas/tests/model-expressions.test.mts`: 12 passed. `in` on null stays unresolved. The same expression with an override object resolves `true` or `false` from `Object.hasOwn`. Two different slot values do not leak into each other.

## Not remeasured

The paired Boat release run from #507 `e54ecc7` (10 source saves at 1440 and 390, Chrome comparison, ≤66 ms) was not repeated. At the check, `~/.t3/handoff/boat-starts.log` had 62 starts in the previous hour, above the 45/hour included floor and the plan limit of 60. Included hours remaining were about 302 of 555, above the 10% floor. No sandbox owned by this task was already up. Other workers' sandboxes were not resumed, forked, or stopped. The earlier report still stands for pixels and save latency: populated within-2 / within-20 was 70.54% / 91.83% at 1440 and 48.74% / 83.69% at 390, and 0/10 saves were within 66 ms at either width.
