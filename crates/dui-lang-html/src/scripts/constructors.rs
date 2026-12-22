//! Owns the host objects a script can construct.

use super::{
    url_values::{SearchParamsData, UrlData},
    value::{Host, V, js_string_value},
};

pub(super) fn search_params<'a>(input: Option<&V<'a>>) -> V<'a> {
    V::search_params(match input {
        None | Some(V::Undefined | V::Null) => SearchParamsData::Known(Vec::new()),
        Some(V::String(text)) => SearchParamsData::parse(text.strip_prefix('?').unwrap_or(text)),
        Some(V::Object(fields)) => fields
            .borrow()
            .iter()
            .map(|(key, value)| {
                js_string_value(value)
                    .map(|text| (key.clone(), text))
                    .ok_or_else(|| format!("unproven URLSearchParams value for `{key}`"))
            })
            .collect::<Result<_, _>>()
            .map_or_else(SearchParamsData::Unknown, SearchParamsData::Known),
        Some(V::Host(Host::UrlSearchParams(other))) => other.borrow().clone(),
        Some(V::Unknown(reason)) => SearchParamsData::Unknown(reason.clone()),
        Some(_) => SearchParamsData::Unknown("unsupported URLSearchParams input".into()),
    })
}

pub(super) fn url<'a>(args: &[V<'a>]) -> V<'a> {
    let Some(input) = args.first() else {
        return V::unknown("URL constructor missing its input");
    };
    let base = args.get(1);
    let resolved = match (input, base) {
        (V::Host(Host::DocumentResolvedUrl(raw)), None) => absolute(raw)
            .or_else(|| UrlData::from_relative_to_document_base(raw, true))
            .ok_or("invalid relative URL input"),
        _ => match js_string_value(input) {
            Some(raw) => absolute(&raw).map_or_else(|| against_base(&raw, base), Ok),
            None => Err("unproven URL input"),
        },
    };
    resolved.map_or_else(V::unknown, V::url)
}

fn absolute(raw: &str) -> Option<UrlData> {
    url::Url::parse(raw).ok().map(UrlData::from_absolute)
}

fn against_base(raw: &str, base: Option<&V<'_>>) -> Result<UrlData, &'static str> {
    match base {
        None => Err("relative URL requires a base URL"),
        Some(V::Host(Host::DocumentBaseUri)) => UrlData::from_relative_to_document_base(raw, true)
            .ok_or("invalid URL relative to document base"),
        Some(V::Host(Host::DocumentResolvedUrl(_))) => {
            UrlData::from_relative_to_document_base(raw, false)
                .ok_or("invalid URL relative to document-resolved base")
        }
        Some(base) => js_string_value(base)
            .and_then(|base| url::Url::parse(&base).ok()?.join(raw).ok())
            .map(UrlData::from_absolute)
            .ok_or("unproven URL base"),
    }
}
