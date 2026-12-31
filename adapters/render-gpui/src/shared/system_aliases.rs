//! The installed fonts and font configuration of this machine.
pub(super) use dui_layout::font_matching::installed::System;

/// The fonts of this machine, on Linux.
pub(super) fn of_machine() -> Option<System<'static>> {
    let applies = cfg!(target_os = "linux") && !crate::installed_fonts::web_fonts();
    applies.then_some(System {
        installed: &installed,
        matched: &matched,
    })
}

/// Keeps the answer for each name for the life of the process: text asks for every piece.
#[cfg(target_os = "linux")]
fn once<T: Clone>(
    known: &std::sync::Mutex<std::collections::BTreeMap<String, T>>,
    name: &str,
    find: impl FnOnce() -> T,
) -> T {
    let mut known = match known.lock() {
        Ok(known) => known,
        Err(broken) => broken.into_inner(),
    };
    if let Some(answer) = known.get(name) {
        return answer.clone();
    }
    let answer = find();
    known.insert(name.to_owned(), answer.clone());
    answer
}

#[cfg(target_os = "linux")]
fn installed(name: &str) -> bool {
    static KNOWN: std::sync::Mutex<std::collections::BTreeMap<String, bool>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    once(&KNOWN, name, || {
        crate::installed_fonts::database().faces().any(|face| {
            let mut names = face.families.iter();
            names.any(|(family, _)| family.eq_ignore_ascii_case(name))
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn installed(_: &str) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn matched(name: &'static str) -> Option<String> {
    static KNOWN: std::sync::Mutex<std::collections::BTreeMap<String, Option<String>>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    once(&KNOWN, name, || {
        let asked = std::process::Command::new("fc-match")
            .args(["-f", "%{family[0]}", name])
            .output()
            .ok()
            .filter(|output| output.status.success())?;
        let family = String::from_utf8(asked.stdout).ok()?;
        (!family.is_empty()).then_some(family)
    })
}

#[cfg(not(target_os = "linux"))]
fn matched(_: &'static str) -> Option<String> {
    None
}
