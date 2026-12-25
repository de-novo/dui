//! The operating system a page is told it runs on. Like the language, it is read once here and
//! given to the expansion as an explicit input, which the result records.

use dui_core::source_model::{OperatingSystem, SourceModel};
use serde_json::{Value, json};

/// The system of this computer, or `None` where no browser of ours was measured.
pub(crate) fn current() -> Option<OperatingSystem> {
    named(std::env::consts::OS)
}

/// The system of the pages of `model`, or `None` for screens that no browser shows.
pub(crate) fn of_pages(model: &SourceModel) -> Option<OperatingSystem> {
    crate::os_scrollbar::has_web_source(model)
        .then(current)
        .flatten()
}

pub(crate) fn named(name: &str) -> Option<OperatingSystem> {
    match name {
        "macos" => Some(OperatingSystem::Macos),
        "windows" => Some(OperatingSystem::Windows),
        "linux" => Some(OperatingSystem::Linux),
        _ => None,
    }
}

/// What a page reads of the system. Chrome 161 answers so on macOS 26.5; for the others the
/// values are the fixed ones of its reduced user agent string.
pub(crate) fn page_facts(system: OperatingSystem) -> Value {
    let (platform, user_agent, user_agent_data) = match system {
        OperatingSystem::Macos => ("MacIntel", "Macintosh; Intel Mac OS X 10_15_7", "macOS"),
        OperatingSystem::Windows => ("Win32", "Windows NT 10.0; Win64; x64", "Windows"),
        OperatingSystem::Linux => ("Linux x86_64", "X11; Linux x86_64", "Linux"),
    };
    json!({"platform": platform, "userAgent": user_agent, "userAgentData": user_agent_data})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_is_named_as_in_the_inputs() {
        for system in [
            OperatingSystem::Macos,
            OperatingSystem::Windows,
            OperatingSystem::Linux,
        ] {
            let name = serde_json::to_value(system).expect("a name");
            assert_eq!(name.as_str().and_then(named), Some(system));
        }
        assert_eq!(named("ios"), None);
        assert_eq!(current(), named(std::env::consts::OS));
    }
}
