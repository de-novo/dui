//! Data-driven route-outlet export declarations loaded from `rules/route-outlets.json`.
use serde_json::Value;
use std::sync::OnceLock;

const ROUTE_OUTLETS_PACK: &str = include_str!("../../../rules/route-outlets.json");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteOutletRule {
    pub id: String,
    pub module: String,
    pub symbol: String,
}

pub fn parse_rules(json: &str) -> Result<Vec<RouteOutletRule>, String> {
    let pack: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let version = pack.get("schemaVersion").and_then(Value::as_u64);
    if version != Some(1) {
        return Err(format!(
            "unsupported route-outlet rule pack schemaVersion: {version:?}"
        ));
    }
    let Some(entries) = pack.get("routeOutletRules").and_then(Value::as_array) else {
        return Err("route-outlet rule pack missing routeOutletRules array".into());
    };
    let mut rules = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(id) = entry
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err("route-outlet rule missing non-empty id".into());
        };
        let Some(module) = entry
            .get("module")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err(format!("route-outlet rule {id} missing non-empty module"));
        };
        let Some(symbol) = entry
            .get("symbol")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err(format!("route-outlet rule {id} missing non-empty symbol"));
        };
        rules.push(RouteOutletRule {
            id: id.to_owned(),
            module: module.to_owned(),
            symbol: symbol.to_owned(),
        });
    }
    Ok(rules)
}

pub fn default_rules() -> &'static [RouteOutletRule] {
    static RULES: OnceLock<Vec<RouteOutletRule>> = OnceLock::new();
    RULES
        .get_or_init(|| parse_rules(ROUTE_OUTLETS_PACK).unwrap_or_default())
        .as_slice()
}

pub fn match_rule<'a>(
    rules: &'a [RouteOutletRule],
    module: &str,
    symbol: &str,
) -> Option<&'a RouteOutletRule> {
    rules
        .iter()
        .find(|rule| rule.module == module && rule.symbol == symbol)
}

pub fn match_default(module: &str, symbol: &str) -> Option<&'static RouteOutletRule> {
    match_rule(default_rules(), module, symbol)
}
