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

`cargo +1.100.0 test -p dui-lang-typescript --test class_initial_state`: 8 passed. The tests use an unrelated synthetic class: competing field and constructor writes, constructor `setState`, a conditional write, a prop fallback, an unknown or reassigned identifier, a missing key, a prop named `state`, separate classes, and a warm edit that matches a cold extract. Constructor field, bracket, dynamic, nested, update, delete, and augmented writes through `this.state` reject the record. A module or constructor object or array alias that is mutated, passed to a call, or stored in a second binding also rejects it. A stable alias, a single-quoted key, `'code' in this.state.fault`, and a `componentDidCatch` field write keep the initial record. The three gates stay structured and no branch condition is literal `false`.

`node --test apps/canvas/tests/model-expressions.test.mts`: 12 passed. An own key of a known object is true. A missing key is false only for a source-proven closed record with a null prototype. Inherited names such as `toString`, partial reviewer records, and null stay unresolved. The Cal-shaped conjunction still short-circuits on the initial null. An override can select the other arm. Two slot values do not leak into each other.

## Not remeasured

The paired Boat release run (10 source saves at 1440 and 390, Chrome comparison, ≤66 ms) was deferred. This change did not start, fork, or resume a sandbox, and it did not duplicate the combined Cal capture. The #507 owner is running that capture sequentially on its own already-running VM.

`~/.t3/handoff/boat-starts.log` records stops as well as starts. This note does not treat log rows as starts and does not assert that an earlier hourly row count exceeded a platform limit. Start counts were not revalidated by recounting that log. The 19:41Z admission is a start-count limit, not quota depletion: the shared M1 log had 121 resumes, 19 forks, and 10 creates in 24 hours, before two additional resume-grace records. New creates, forks, and resumes are stopped, including grace and retries. No Linux build, Chrome capture, or pixel score was run for this change.

The earlier report from #507 `e54ecc7` still stands for pixels and save latency, and was not remeasured here: populated within-2 / within-20 was 70.54% / 91.83% at 1440 and 48.74% / 83.69% at 390, and 0/10 saves were within 66 ms at either width.

## Merge readiness

The extractor and canvas expression checks are the review gate for this PR. The composed `/event-types` visual and 10-save measurement remains deferred until coordinated reuse of an already-running VM. This PR does not claim that measurement and does not close #502.
