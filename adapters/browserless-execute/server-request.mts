// Applies the planned request with the regular expressions and the URLs of the host. Both server
// interfaces receive the same request.
/** The expression of a built route. */
export interface Matcher {
  pattern: string;
  flags: string;
  page?: unknown;
}
interface Plan {
  method: string;
  headers: [string, string][];
  searchParams: [string, string[]][];
  applied: { type: string; provenance: unknown }[];
  route?: string | null;
  matcher?: Matcher | null;
}

function checkRoute(matcher: Matcher | null | undefined, pathname: string) {
  if (!matcher) {
    return {
      type: "route-matcher-missing",
      reason: "no official built route matcher was recorded for the emitted server entry",
    };
  }
  let regex;
  try {
    regex = new RegExp(matcher.pattern, matcher.flags);
  } catch (error) {
    return {
      type: "route-matcher-missing",
      reason: `official built route matcher could not be applied: ${error instanceof Error ? error.message : String(error)}`,
    };
  }
  if (!regex.test(pathname)) {
    return {
      type: "route-mismatch",
      route: matcher.page,
      reason:
        "request URL does not match the official built route matcher for the emitted server entry",
    };
  }
  return undefined;
}

export function bindRequest(
  plan: Plan,
  address: string,
  runtimeMatcher: Matcher | undefined,
  diagnostics: { appliedInputs: unknown[]; unresolvedInputs: unknown[] },
) {
  diagnostics.appliedInputs.push(...plan.applied);
  const url = new URL(address, "https://dui.local");
  for (const [name, items] of plan.searchParams) {
    url.searchParams.delete(name);
    for (const item of items) url.searchParams.append(name, item);
  }
  const failure = checkRoute(runtimeMatcher ?? plan.matcher, url.pathname);
  if (failure) {
    diagnostics.unresolvedInputs.push({
      type: failure.type,
      route: failure.route ?? plan.route ?? undefined,
      pathname: url.pathname,
      reason: failure.reason,
    });
    return undefined;
  }
  return {
    method: plan.method,
    headers: Object.fromEntries(plan.headers),
    url,
    target: url.pathname + url.search,
  };
}
