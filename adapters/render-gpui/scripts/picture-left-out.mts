// The cases of a host that a comparison leaves out, by reason. A case that is not drawn has no
// picture that could be wrong, so without these lines it would pass unseen.

/** A case as far as it matters here: what the host measured in every scene. */
interface Measured {
  scenes?: Record<string, unknown>;
}
/** What a comparison needs before it draws a case. */
export interface Needs<Case> {
  /** Whether a look or a tree draws the kind of the case. */
  isDrawn: (one: Case) => boolean;
  /** Whether this host is the one that the case is compared with. */
  isCompared: (one: Case) => boolean;
  /** The scenes of which the host has a picture of the case. */
  scenesOf: (id: string) => string[];
}

/** Every reason with the cases that it keeps out of the comparison. */
export function casesLeftOut<Case extends Measured>(
  cases: [string, Case][],
  needs: Needs<Case>,
): Map<string, string[]> {
  const reasonOf = (id: string, one: Case) => {
    if (!needs.isCompared(one)) return "not compared with this host";
    if (!needs.isDrawn(one)) return "no look draws the kind";
    const scenes = needs.scenesOf(id);
    if (!scenes.length) return "no picture of the host";
    const missing = Object.keys(one.scenes ?? {}).filter((scene) => !scenes.includes(scene));
    return missing.length ? `no picture of the host in ${missing.join(", ")}` : undefined;
  };
  const found = new Map<string, string[]>();
  for (const [id, one] of cases) {
    const reason = reasonOf(id, one);
    if (reason) found.set(reason, [...(found.get(reason) ?? []), id]);
  }
  return found;
}

/** A line for every reason, with all the cases. */
export function reportLeftOut(found: Map<string, string[]>, host: string): string[] {
  return [...found].map(
    ([reason, ids]) => `${host}: ${ids.length} cases left out, ${reason}: ${ids.join(", ")}`,
  );
}
