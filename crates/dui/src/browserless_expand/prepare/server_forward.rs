//! Owns the plan of a screen whose address the built server only sends on to another one.

use super::{
    super::{
        navigation::screen_at,
        probe_context::Forwarded,
        request::{ExecuteOptions, PrepareModelRequest},
        routes::route_for_component,
    },
    plan::{ExecutionPlan, Unplanned, plan_screen},
    stop::Stop,
};
use dui_core::source_model::SourceModel;

/// A server that sends a request on more often than this is not followed further.
const MAX_HOPS: usize = 5;

/// The plan of the screen where the server sends the request for this one, first to `route`. A
/// browser opens that address, so what runs there is what this one shows.
pub(super) fn plan_where_the_server_sends(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    mut route: String,
) -> Result<ExecutionPlan, Stop> {
    let asked_route = request
        .options
        .route
        .clone()
        .or_else(|| route_for_component(model, request.component))
        .ok_or_else(|| Stop::fallback("execution-input-missing: the screen has no route"))?;
    for _ in 0..MAX_HOPS {
        let Some(screen) = screen_at(&model.screens, &route).flatten() else {
            return Err(Stop::fallback(format!(
                "execution-unavailable: the built server sends {asked_route} to {route}, which is not one screen of the project"
            )));
        };
        let options = ExecuteOptions {
            route: Some(route),
            ..request.options.clone()
        };
        let there = PrepareModelRequest {
            component: &screen.component,
            options: &options,
            ..*request
        };
        match plan_screen(model, &there) {
            Ok(mut plan) => {
                plan.options.route.clone_from(&request.options.route);
                plan.context.archive_navigation = true;
                plan.context.forwarded = Some(Forwarded {
                    asked_route,
                    component: screen.component.clone(),
                });
                return Ok(plan);
            }
            Err(Unplanned::SentOn(next)) => route = next,
            Err(Unplanned::Stopped(stop)) => return Err(stop),
        }
    }
    Err(Stop::fallback(format!(
        "execution-unavailable: the built server sends {asked_route} on more than {MAX_HOPS} times"
    )))
}
