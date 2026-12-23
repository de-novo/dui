/**
 * Diagnostic codes that make an executed screen unverified: its drawing is not a fact, so the
 * page marks it and the comparisons with Chrome leave it out. The same codes as
 * `executed_verification` in crates/dui; a test there compares the two lists.
 */
export const UNVERIFIED_EXECUTIONS = [
  "layout-read-unknown",
  "never-settled-time-dependent",
  "timer-drain-incomplete",
  "script-animation-unverified",
  "random-values-unseeded",
  "shadow-root-unresolved",
  "runtime-only-document-elements",
  "dialog-presentation-unverified",
] as const;

export type UnverifiedExecution = (typeof UNVERIFIED_EXECUTIONS)[number];

export function isUnverifiedExecution(code: unknown): code is UnverifiedExecution {
  return UNVERIFIED_EXECUTIONS.some((known) => known === code);
}
