// The built route uses ECMAScript regular expressions. Both server interfaces
// receive the same request, with native string conversion and URL semantics.
interface Matcher {
  regex: string;
  namedRegex?: string;
  flags?: string;
  page?: string;
}
interface Plan {
  method: unknown;
  headers: Record<string, unknown> | null;
  defaults: [string, string][];
  cookies: Record<string, unknown> | null;
  searchParams: Record<string, unknown[]>;
  applied: { type: string; provenance: unknown }[];
  route?: string | null;
  matcher?: Matcher | null;
}

function checkRoute(matcher: Matcher | null | undefined, pathname: string) {
  if (typeof matcher?.regex !== "string") {
    return {
      type: "route-matcher-missing",
      reason: "no official built route matcher was recorded for the emitted server entry",
    };
  }
  let regex;
  try {
    regex = new RegExp(matcher.namedRegex ?? matcher.regex, matcher.flags ?? "");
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
  const headers: Record<string, string> = {};
  for (const [name, value] of Object.entries(plan.headers ?? {})) {
    if (value !== null)
      headers[name.toLowerCase()] = Array.isArray(value) ? value.join(", ") : String(value);
  }
  for (const [name, value] of plan.defaults) headers[name] = value;
  const cookies = Object.entries(plan.cookies ?? {}).map(
    ([name, value]) => `${encodeURIComponent(name)}=${encodeURIComponent(String(value))}`,
  );
  if (cookies.length) {
    headers.cookie = headers.cookie
      ? `${headers.cookie}; ${cookies.join("; ")}`
      : cookies.join("; ");
  }
  diagnostics.appliedInputs.push(...plan.applied);
  const url = new URL(address, "https://dui.local");
  for (const [name, items] of Object.entries(plan.searchParams)) {
    url.searchParams.delete(name);
    for (const item of items) url.searchParams.append(name, String(item));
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
    method: String(plan.method).toUpperCase(),
    headers,
    url,
    target: url.pathname + url.search,
  };
}
