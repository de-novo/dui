type Data = Record<string, any>;
// The page of a Flutter route that the navigator pushes or pops, and the page below it (source
// model §9). A Material page route has the transition of its theme's builder for the platform the
// application runs on, and lasts as long as that builder says, unless the route says otherwise. A
// Cupertino page route always slides, for 500 ms. The page below moves by the second animation of
// its own route, which follows the route above: by its own builder when both routes have the same
// transition for it, else by the one the route above hands down (`receivedTransition`), and not at
// all when it cannot follow the route above. The facts are those of Flutter's public source:
// MaterialRouteTransitionMixin (material/page.dart), PageTransitionsTheme
// (material/page_transitions_theme.dart), CupertinoRouteTransitionMixin (cupertino/route.dart) and
// ModalRoute.didChangeNext (widgets/routes.dart), https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src/
//
// The fact has the route's `type`, its `side` (`pushed`, the route that comes and goes, or `below`,
// the route under the one in `next`), the `targetPlatform` and the theme's `pageTransitionsTheme`
// with its `builders` by platform when the application gives one. A route that overrides its
// lengths gives them as `arguments.transitionDuration` and `arguments.reverseTransitionDuration`.
import { gap, own, ruleOf, prepare } from "./motion-table.mts";

/** The kind of a route and what it moves by. */
function routeRule(platform: string, route: any) {
  const type = route?.type ?? gap("The route above the page is not known");
  return ruleOf(platform, "routes", type) ?? gap("The route has no motion rule", type);
}

/** The builder that `table` names for the platform: the theme's, else its own choice. */
function builderOf(table: any, route: any, theme: any) {
  const platform =
    route.targetPlatform ?? gap("The platform the application runs on chooses the page transition");
  const builders = theme?.builders ?? table.themeBuilders;
  const given = own(builders, platform);
  if (given !== undefined) return typeof given === "string" ? { type: given } : given;
  return { type: own(table.fallback, platform) ?? table.fallback["*"] };
}

/** What a route moves by on each of its two sides, and how long it takes each way. */
function resolved(platform: string, route: any, theme: any) {
  const rule = routeRule(platform, route);
  const given = route.arguments ?? {};
  if (rule.builder) {
    const builder = {
      type: route.fullscreenDialog && rule.fullscreen ? rule.fullscreen : rule.builder,
    };
    const forward = given.transitionDuration ?? rule.transitionDuration;
    return {
      rule,
      builder,
      below: { type: rule.below },
      forward,
      reverse: given.reverseTransitionDuration ?? forward,
      handsDown: rule.below,
    };
  }
  const table =
    ruleOf(platform, "routes", rule.theme) ??
    gap("The page transitions of the theme are not known", rule.theme);
  const builder = builderOf(table.build, route, theme);
  const timed = builderOf(table.length, route, theme);
  const length = ruleOf(platform, "widgets", timed.type)?.defaults?.duration ?? table.duration;
  const forward = given.transitionDuration ?? length;
  const delegated = builderOf(table.delegated, route, theme);
  return {
    rule,
    builder,
    below: { type: `${builder.type}.delegatedTransition`, arguments: builder.arguments },
    forward,
    reverse: given.reverseTransitionDuration ?? forward,
    handsDown: `${delegated.type}.delegatedTransition`,
    handsDownArguments: delegated.arguments,
  };
}

/** The animations of `builder` for the phases of `lengths`: each phase with its own length. */
function phased(fact: Data, builder: any, lengths: any, widget: any) {
  const run = (duration: any) =>
    widget(
      {
        platform: fact.platform,
        motion: "widget",
        type: builder.type,
        arguments: { ...builder.arguments, duration },
      },
      fact.options,
    );
  if (JSON.stringify(lengths.enter) === JSON.stringify(lengths.exit)) return run(lengths.enter);
  const of = (phase: any) =>
    run(lengths[phase]).filter(({ trigger }: Data) => trigger?.phase === phase);
  return [...of("enter"), ...of("exit")];
}

/** Whether the route below follows the route above, and by which transition. */
function following(platform: string, below: any, next: Data) {
  const rule = routeRule(platform, below);
  return (
    prepare("routeFollow", {
      rule,
      fullscreen: !!next.route.fullscreenDialog,
      family: next.side.rule.family,
      delegated: !!next.side.handsDown,
    }) ?? undefined
  );
}

/** The animations of the page of a route: the one pushed, or the one below the route in `next`. */
export function routeMotion(fact: Data, options: any, widget: any) {
  const { platform } = fact;
  const theme = fact.pageTransitionsTheme;
  const withOptions = { ...fact, options };
  if (fact.side === "pushed") {
    const side = resolved(platform, fact, theme);
    return phased(withOptions, side.builder, { enter: side.forward, exit: side.reverse }, widget);
  }
  if (fact.side !== "below") gap("The side of the route is not known", fact.side);
  const nextRoute = {
    targetPlatform: fact.targetPlatform,
    ...(fact.next ?? gap("The route above the page is not known")),
  };
  const next = { route: nextRoute, side: resolved(platform, nextRoute, theme) };
  const way = following(platform, fact, next);
  if (way === undefined) return [];
  const own = resolved(platform, fact, theme);
  const builder =
    way === "own"
      ? own.below
      : { type: next.side.handsDown, arguments: next.side.handsDownArguments };
  // The page below goes as the route above comes, and comes back as it goes.
  return phased(
    withOptions,
    builder,
    { exit: next.side.forward, enter: next.side.reverse },
    widget,
  );
}
