/** An app-declared CSS animation the renderer cannot bring to a settled end state. */
type StyleAnimationIssue = {
  node: string | null;
  pseudoElement: string | null;
  animationName: string;
  reason: string;
};

export type StyleAnimationReport = {
  mode: "finish-finite-hold-infinite-at-zero";
  heldAtStart: number;
  failed: number;
  finishedTransitions: number;
  finishedAnimations: number;
  unresolved: StyleAnimationIssue[];
  /** CSS transitions or animations still running after the last round (should be 0). */
  running: number;
};

/**
 * Self-contained for page.evaluate and classic-script injection. Reference
 * captures leave the application DOM untouched. Only the renderer marks owners.
 * Brings app-declared CSS transitions and finite CSS animations to their end state through
 * Web Animations, so a capture shows the settled page instead of a frame partway through.
 * Only `CSSTransition` and `CSSAnimation` instances are touched: dui's own motion records are
 * plain `Animation`s from `element.animate()` and keep their fixture-controlled time.
 * An infinite CSS animation has no end state; it is held at its start time and reported
 * unresolved, never sampled at whatever time the capture happens to land on.
 */
export async function settleStyleAnimations(markOwners = false): Promise<StyleAnimationReport> {
  const STYLE_ANIMATION_ROUNDS = 4;
  const STYLE_ANIMATION_ATTRIBUTE = "data-dui-style-animation";

  function isStyleAnimation(animation: Animation): animation is CSSAnimation | CSSTransition {
    return (
      (typeof CSSTransition !== "undefined" && animation instanceof CSSTransition) ||
      (typeof CSSAnimation !== "undefined" && animation instanceof CSSAnimation)
    );
  }

  function styleAnimationIssue(animation: CSSAnimation, reason: string): StyleAnimationIssue {
    const effect = animation.effect instanceof KeyframeEffect ? animation.effect : null;
    const target = effect?.target ?? null;
    const owner = markOwners ? (target?.closest("[data-dui-node]") ?? null) : null;
    owner?.setAttribute(STYLE_ANIMATION_ATTRIBUTE, "unresolved");
    return {
      node: owner?.getAttribute("data-dui-node") ?? null,
      pseudoElement: effect?.pseudoElement ?? null,
      animationName: animation.animationName,
      reason,
    };
  }

  /** True when the animation runs on a clock (the document timeline), not on scroll progress. */
  function isTimeDriven(animation: Animation): boolean {
    const timeline = animation.timeline;
    return timeline === null || timeline instanceof DocumentTimeline;
  }

  const report: StyleAnimationReport = {
    mode: "finish-finite-hold-infinite-at-zero",
    heldAtStart: 0,
    failed: 0,
    finishedTransitions: 0,
    finishedAnimations: 0,
    unresolved: [],
    running: 0,
  };
  const held = new Set<Animation>();
  for (let round = 0; round < STYLE_ANIMATION_ROUNDS; round += 1) {
    let changed = false;
    for (const animation of document.getAnimations()) {
      if (!isStyleAnimation(animation) || held.has(animation)) continue;
      // A scroll- or view-driven animation has no clock: its progress follows the scroll
      // position the capture sets, so it already shows a deterministic state. It also rejects
      // absolute times, so it is left exactly where the scroll position puts it.
      if (!isTimeDriven(animation)) continue;
      if (animation instanceof CSSTransition) {
        if (animation.playState === "finished") continue;
        try {
          animation.finish();
          report.finishedTransitions += 1;
          changed = true;
        } catch {
          report.failed += 1;
          held.add(animation);
        }
        continue;
      }
      const end = animation.effect?.getComputedTiming().endTime;
      if (typeof end === "number" && Number.isFinite(end)) {
        // An animation the stylesheet holds paused stays where the stylesheet holds it.
        if (animation.playState !== "running") continue;
        try {
          animation.finish();
          report.finishedAnimations += 1;
          changed = true;
        } catch {
          report.failed += 1;
          held.add(animation);
          report.unresolved.push(
            styleAnimationIssue(animation, "CSS animation cannot be finished (zero playback rate)"),
          );
        }
        continue;
      }
      held.add(animation);
      changed = true;
      try {
        animation.pause();
        animation.currentTime = 0;
        report.heldAtStart += 1;
      } catch {
        report.failed += 1;
        report.unresolved.push(
          styleAnimationIssue(animation, "CSS animation cannot be held at its start time"),
        );
        continue;
      }
      report.unresolved.push(
        styleAnimationIssue(
          animation,
          "infinite CSS animation has no settled end state; shown at its start time",
        ),
      );
    }
    if (!changed) break;
    await new Promise((resolve) => requestAnimationFrame(() => resolve(undefined)));
  }
  report.running = document
    .getAnimations()
    .filter(
      (animation) =>
        isStyleAnimation(animation) &&
        isTimeDriven(animation) &&
        !held.has(animation) &&
        animation.playState === "running",
    ).length;
  return report;
}
