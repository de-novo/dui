//! The page of a Flutter route that the navigator pushes or pops, and the page below it (source
//! model §9). A Material page route has the transition of its theme's builder for the platform the
//! application runs on, and lasts as long as that builder says, unless the route says otherwise. A
//! Cupertino page route always slides, for 500 ms. The page below moves by the second animation of
//! its own route, which follows the route above: by its own builder when both routes have the same
//! transition for it, else by the one the route above hands down (`receivedTransition`), and not at
//! all when it cannot follow the route above. The facts are those of Flutter's public source:
//! MaterialRouteTransitionMixin (material/page.dart), PageTransitionsTheme
//! (material/page_transitions_theme.dart), CupertinoRouteTransitionMixin (cupertino/route.dart) and
//! ModalRoute.didChangeNext (widgets/routes.dart),
//! <https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src/>
//!
//! The fact has the route's `type`, its `side` (`pushed`, the route that comes and goes, or `below`,
//! the route under the one in `next`), the `targetPlatform` and the theme's `pageTransitionsTheme`
//! with its `builders` by platform when the application gives one. A route that overrides its
//! lengths gives them as `arguments.transitionDuration` and `arguments.reverseTransitionDuration`.
use super::table::{Known, call_of, gap, gap_of, prep, rule_of};
use super::value::{entries, given, rec, same, spelled, truth, with};
use super::{Cx, F, Read, prepare, widget};

/// The kind of a route and what it moves by.
fn route_rule(platform: &str, route: &F) -> Read<F> {
    let name = given(route, "type").or_gap("The route above the page is not known")?;
    rule_of(platform, "routes", &spelled(Some(name)))?
        .map_or_else(|| gap_of("The route has no motion rule", Some(name)), Ok)
}

/// The builder that `table` names for the platform: the theme's, else its own choice.
fn builder_of(table: &F, route: &F, theme: Option<&F>) -> Read<F> {
    let platform = given(route, "targetPlatform")
        .or_gap("The platform the application runs on chooses the page transition")?;
    let platform = spelled(Some(platform));
    let builders = theme
        .and_then(|theme| given(theme, "builders"))
        .or_else(|| table.field("themeBuilders"));
    if let Some(builder) = builders.and_then(|all| all.field(&platform)) {
        return Ok(if builder.text().is_some() {
            rec! {"type" => builder}
        } else {
            builder.clone()
        });
    }
    let fallback = table.at("fallback");
    let name = given(fallback, &platform).or_else(|| fallback.field("*"));
    Ok(rec! {"type" => name})
}

/// What a route moves by on each of its two sides, and how long it takes each way.
struct Side {
    rule: F,
    builder: F,
    below: F,
    forward: Option<F>,
    reverse: Option<F>,
    hands_down: Option<F>,
    hands_down_arguments: Option<F>,
}
fn resolved(platform: &str, route: &F, theme: Option<&F>) -> Read<Side> {
    let rule = route_rule(platform, route)?;
    let args = route.at("arguments");
    let length = |usual: Option<&F>| {
        let forward = given(args, "transitionDuration").or(usual).cloned();
        let reverse = given(args, "reverseTransitionDuration").cloned();
        (forward.clone(), reverse.or(forward))
    };
    if let Some(builder) = rule.field("builder").filter(|v| truth(Some(v))) {
        let whole = rule
            .field("fullscreen")
            .filter(|v| truth(route.field("fullscreenDialog")) && truth(Some(v)));
        let (forward, reverse) = length(rule.field("transitionDuration"));
        return Ok(Side {
            builder: rec! {"type" => whole.unwrap_or(builder)},
            below: rec! {"type" => rule.field("below")},
            forward,
            reverse,
            hands_down: rule.field("below").cloned(),
            hands_down_arguments: None,
            rule,
        });
    }
    let name = rule.field("theme");
    let Some(table) = rule_of(platform, "routes", &spelled(name))? else {
        return gap_of("The page transitions of the theme are not known", name);
    };
    let builder = builder_of(table.at("build"), route, theme)?;
    let timed = builder_of(table.at("length"), route, theme)?;
    let widget = rule_of(platform, "widgets", &spelled(timed.field("type")))?;
    let usual = widget
        .as_ref()
        .and_then(|rule| given(rule.at("defaults"), "duration"))
        .or_else(|| table.field("duration"));
    let (forward, reverse) = length(usual);
    let delegated = builder_of(table.at("delegated"), route, theme)?;
    let hands = |builder: &F| spelled(builder.field("type")) + ".delegatedTransition";
    Ok(Side {
        rule,
        below: rec! {"type" => hands(&builder), "arguments" => builder.field("arguments")},
        builder,
        forward,
        reverse,
        hands_down: Some(F::Text(hands(&delegated))),
        hands_down_arguments: delegated.field("arguments").cloned(),
    })
}

/// The animations of `builder` for both phases, each with its own length.
fn phased(c: &Cx, platform: &F, builder: &F, enter: Option<&F>, exit: Option<&F>) -> Read<Vec<F>> {
    let run = |duration: Option<&F>| {
        let args = entries(builder.at("arguments")).iter();
        let args = args.map(|(key, value)| (key.clone(), Some(value.clone())));
        let mut args = args.collect::<Vec<_>>();
        args.push(("duration".into(), duration.cloned()));
        let call = call_of(builder.field("type"), args);
        let fact = rec! {"platform" => platform, "motion" => "widget"};
        widget(c, &with(&fact, call))
    };
    if same(enter, exit) {
        return run(enter);
    }
    let mut animations = Vec::new();
    for (phase, duration) in [("enter", enter), ("exit", exit)] {
        let found = run(duration)?.into_iter();
        animations.extend(found.filter(|a| a.at("trigger").string("phase") == Some(phase)));
    }
    Ok(animations)
}

/// The animations of the page of a route: the one pushed, or the one below the route in `next`.
pub(super) fn route_motion(c: &Cx, name: &str, fact: &F) -> Read<Vec<F>> {
    let theme = fact.field("pageTransitionsTheme");
    let platform = fact.at("platform");
    match fact.string("side") {
        Some("pushed") => {
            let side = resolved(name, fact, theme)?;
            let (enter, exit) = (side.forward.as_ref(), side.reverse.as_ref());
            return phased(c, platform, &side.builder, enter, exit);
        }
        Some("below") => {}
        _ => return gap_of("The side of the route is not known", fact.field("side")),
    }
    let Some(next) = given(fact, "next") else {
        return gap("The route above the page is not known");
    };
    let platform_of = rec! {"targetPlatform" => fact.field("targetPlatform")};
    let route = with(&platform_of, next.clone());
    let next = resolved(name, &route, theme)?;
    // Whether the route below follows the route above, and by which transition.
    let way = prep(
        prepare::Action::RouteFollow,
        rec! {
            "rule" => route_rule(name, fact)?,
            "fullscreen" => truth(route.field("fullscreenDialog")),
            "family" => next.rule.field("family"),
            "delegated" => truth(next.hands_down.as_ref()),
        },
    )?;
    if way == F::Null {
        return Ok(vec![]);
    }
    let own = resolved(name, fact, theme)?;
    let builder = if way.text() == Some("own") {
        own.below
    } else {
        rec! {"type" => next.hands_down, "arguments" => next.hands_down_arguments}
    };
    // The page below goes as the route above comes, and comes back as it goes.
    let (enter, exit) = (next.reverse.as_ref(), next.forward.as_ref());
    phased(c, platform, &builder, enter, exit)
}
