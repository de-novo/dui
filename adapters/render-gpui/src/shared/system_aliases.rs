//! The installed font that Chrome on Linux draws a family in when the machine does not have
//! it, as the font configuration of the system (`fc-match`) names it.
//!
//! Measured in Chrome 159.0.8154.112 with an English interface, on a machine with Liberation
//! Sans, Liberation Serif and JetBrains Mono, but without Arial, Times New Roman and Menlo:
//!
//! - `Arial`, `Helvetica`, `Times New Roman` and `Courier New` are drawn in the Liberation font
//!   of the same widths, `sans-serif` as Arial, and `serif` and the standard font as Times New
//!   Roman. `monospace` and `system-ui` are what the configuration gives for these names.
//! - The configuration has an answer for `Menlo`, `Consolas` and `Georgia` too, but Chrome
//!   passes over such a family. Only a font of the same widths stands in for another.

/// Families with the same widths, the ones that are often missing first. The pairs are those of
/// fontconfig's `30-metric-aliases.conf`.
const SAME_WIDTHS: [(&[&str], &[&str]); 3] = [
    (&["arial", "helvetica"], &["Liberation Sans", "Arimo"]),
    (
        &["times new roman", "times"],
        &["Liberation Serif", "Tinos"],
    ),
    (&["courier new", "courier"], &["Liberation Mono", "Cousine"]),
];

/// What the machine knows about its fonts.
pub(super) struct System<'a> {
    pub installed: &'a dyn Fn(&str) -> bool,
    /// The family that the font configuration gives for a name.
    pub matched: &'a dyn Fn(&'static str) -> Option<String>,
}

impl System<'_> {
    /// The family that draws text in `name`, which is itself when nothing stands in for it.
    pub(super) fn named(&self, name: &str) -> String {
        let lower = name.to_ascii_lowercase();
        let stand_in = SAME_WIDTHS.iter().find_map(|(names, fonts)| {
            let asked = names.iter().find(|known| **known == lower)?;
            if (self.installed)(name) {
                return None;
            }
            let matched = (self.matched)(asked)?;
            fonts.contains(&matched.as_str()).then_some(matched)
        });
        stand_in.unwrap_or_else(|| name.to_owned())
    }

    /// The family of a generic name that the configuration alone decides.
    pub(super) fn generic(&self, name: &'static str) -> Option<String> {
        (self.matched)(name).filter(|family| (self.installed)(family))
    }
}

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
