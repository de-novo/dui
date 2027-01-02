//! Admission of document scripts from the page's object URL store.
//! The host supplies the parsed scheme, never a file path or fetched content.
use crate::value::Value;

pub(super) fn refusal(check: &str, value: &Value) -> Option<&'static str> {
    match check {
        "integrity" if value == &Value::Bool(false) => None,
        "integrity" => Some("blob script integrity unavailable"),
        "module" if matches!(value, Value::Text(kind) if kind == "javascript") => None,
        "module" => Some("unsupported blob module type"),
        "import" if matches!(value, Value::Text(scheme) if scheme == "blob:") => None,
        "import" => Some("unsupported import from a blob URL"),
        _ => Some("unknown blob script check"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Value, refusal};

    #[test]
    fn only_an_absolute_blob_dependency_can_enter_the_graph() {
        assert_eq!(refusal("import", &"blob:".into()), None);
        for scheme in ["", "https:", "file:", "node:", "data:"] {
            assert_eq!(
                refusal("import", &scheme.into()),
                Some("unsupported import from a blob URL")
            );
        }
    }

    #[test]
    fn module_type_and_integrity_must_be_supported() {
        assert_eq!(refusal("integrity", &Value::Bool(false)), None);
        assert_eq!(
            refusal("integrity", &Value::Bool(true)),
            Some("blob script integrity unavailable")
        );
        assert_eq!(refusal("module", &"javascript".into()), None);
        for kind in ["json", "css"] {
            assert_eq!(
                refusal("module", &kind.into()),
                Some("unsupported blob module type")
            );
        }
    }
}
