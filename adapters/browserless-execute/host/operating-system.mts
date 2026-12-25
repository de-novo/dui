// The operating system a page is told it runs on.

/** What the page reads of the system; dui takes all three from one table. */
export type SystemFacts = { platform: string; userAgent: string; userAgentData: string };

/** The user agent string with the system of `facts` in its first brackets. */
export function userAgentOn(userAgent: string, facts: SystemFacts): string {
  return userAgent.replace(/\([^)]*\)/, `(${facts.userAgent})`);
}

/**
 * `navigator.userAgentData` (User-Agent Client Hints). It names no brand, because this runtime
 * is no browser that a page could know.
 */
export function userAgentData(facts: SystemFacts) {
  const low = { brands: [], mobile: false, platform: facts.userAgentData };
  return {
    ...low,
    getHighEntropyValues: async () => ({ ...low }),
    toJSON: () => ({ ...low }),
  };
}

/** Makes a navigator answer with the system of `facts`. */
export function installSystem(navigator: object, facts: SystemFacts): void {
  const answers = {
    platform: facts.platform,
    userAgent: userAgentOn(String(Reflect.get(navigator, "userAgent")), facts),
    userAgentData: userAgentData(facts),
  };
  for (const [name, value] of Object.entries(answers)) {
    Object.defineProperty(navigator, name, { value, configurable: true });
  }
}
