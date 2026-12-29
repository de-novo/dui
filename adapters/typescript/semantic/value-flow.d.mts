export function unwrapValueSource(
  checker: unknown,
  node: unknown,
  allowBareStringAssertion?: boolean,
): any;
export function directConsumerEvidenceForValue(
  checker: unknown,
  valueNode: unknown,
  allowBareStringAssertion?: boolean,
): { shape: unknown; proof: { kind: string; node: unknown } } | undefined;
export function collectConstAliases(
  checker: unknown,
  sourceNode: unknown,
  declarations: unknown[],
  allowBareStringAssertion?: boolean,
): Set<unknown>;
