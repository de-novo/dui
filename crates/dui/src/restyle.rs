//! A save that changes nothing but the text of a stylesheet: the proof of it, and what it can
//! reach. Neither depends on the tool that serves the stylesheet.

use dui_css::cascade::{CascadeChange, SheetRules};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::{collections::BTreeSet, sync::Arc};

pub(crate) struct Restyle {
    before: Arc<str>,
    after: Arc<str>,
    pub(crate) change: CascadeChange,
    /// The new text names the same files.
    fetches_the_same: bool,
}

impl Restyle {
    pub(crate) fn new(before: &Arc<str>, after: &Arc<str>) -> Self {
        let rules = |css: &str| SheetRules::read(css).ok();
        let read = rules(before).zip(rules(after));
        let (change, fetches_the_same) = read
            .map_or((CascadeChange::Everything, false), |(before, after)| {
                (before.change(&after), before.fetches_the_same(&after))
            });
        Self {
            before: Arc::clone(before),
            after: Arc::clone(after),
            change,
            fetches_the_same,
        }
    }
}

/// The texts that take the place of others in a document.
#[derive(Clone, Default)]
pub(crate) struct SheetSwaps(Vec<(Arc<str>, Arc<str>)>);

impl SheetSwaps {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What happened to a document since: these swaps, and `restyle` after them.
    pub(crate) fn add(&mut self, restyle: &Restyle) {
        let after = Arc::clone(&restyle.after);
        match self.0.iter_mut().find(|(_, now)| *now == restyle.before) {
            Some((_, now)) => *now = after,
            None => self.0.push((Arc::clone(&restyle.before), after)),
        }
    }

    /// Puts the new texts in the place of the old ones, wherever `document` holds them.
    pub(crate) fn apply(&self, document: &mut Value) {
        match document {
            Value::String(text) => {
                for (before, after) in &self.0 {
                    if text.contains(&**before) {
                        *text = text.replace(&**before, after);
                    }
                }
            }
            Value::Array(values) => values.iter_mut().for_each(|value| self.apply(value)),
            Value::Object(fields) => fields.values_mut().for_each(|value| self.apply(value)),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

/// The digests that an answer had with older stylesheets in it, and what changed them.
pub(crate) type Proofs = Vec<(String, Arc<Restyle>)>;

/// The stylesheets of the shown page, now and before.
#[derive(Default)]
pub(crate) struct SheetHistory {
    now: Vec<Arc<str>>,
    /// The newest one last.
    before: Vec<Arc<str>>,
    known: Vec<Arc<Restyle>>,
}

/// How many older texts are tried. A screen may have waited for as many saves.
const REMEMBERED: usize = 16;

impl SheetHistory {
    pub(crate) fn note(&mut self, sheets: &[Arc<str>]) {
        if self.now == sheets {
            return;
        }
        let gone = std::mem::replace(&mut self.now, sheets.to_vec());
        for sheet in gone {
            self.before.retain(|known| *known != sheet);
            if !self.now.contains(&sheet) && !sheet.trim().is_empty() {
                self.before.push(sheet);
            }
        }
        let extra = self.before.len().saturating_sub(REMEMBERED);
        self.before.drain(..extra);
        self.known
            .retain(|restyle| self.now.contains(&restyle.after));
    }

    /// Those of the `recorded` digests that `answer` would have if one of its stylesheets were
    /// still an older one: nothing but this stylesheet changed, and it needs no other files.
    pub(crate) fn proofs(&mut self, answer: &str, recorded: &BTreeSet<&str>) -> Proofs {
        let mut found = Vec::new();
        for after in self.now.iter().filter(|sheet| !sheet.trim().is_empty()) {
            // The text itself, or a script that holds it as a string.
            let written = [after.to_string(), script_string(after)];
            let Some(place) = written.iter().position(|text| answer.contains(text)) else {
                continue;
            };
            for before in &self.before {
                let old = if place == 0 {
                    before.to_string()
                } else {
                    script_string(before)
                };
                let older = answer.replace(&written[place], &old);
                let digest = format!("{:x}", Sha256::digest(older.as_bytes()));
                if recorded.contains(digest.as_str()) {
                    found.push((digest, Arc::clone(before), Arc::clone(after)));
                }
            }
        }
        found
            .into_iter()
            .map(|(digest, before, after)| (digest, self.restyle(&before, &after)))
            .filter(|(_, restyle)| restyle.fetches_the_same)
            .collect()
    }

    fn restyle(&mut self, before: &Arc<str>, after: &Arc<str>) -> Arc<Restyle> {
        let same = |known: &&Arc<Restyle>| known.before == *before && known.after == *after;
        if let Some(known) = self.known.iter().find(same) {
            return Arc::clone(known);
        }
        let restyle = Arc::new(Restyle::new(before, after));
        self.known.push(Arc::clone(&restyle));
        restyle
    }
}

/// `text` as JSON writes a string (ECMAScript `JSON.stringify` writes the same).
fn script_string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_css::cascade::ElementNames;
    use serde_json::json;

    fn sheets(css: &str) -> Vec<Arc<str>> {
        vec![Arc::from(".other{color:red}"), Arc::from(css)]
    }

    fn digest(text: &str) -> String {
        format!("{:x}", Sha256::digest(text.as_bytes()))
    }

    const OLD: &str = ".a{content:\"\\201c\"}\n.b{color:red}";
    const NEW: &str = ".a{content:\"\\201c\"}\n.b{color:red}\n.c{color:blue}";

    #[test]
    fn an_answer_proves_that_only_its_stylesheet_changed() {
        let mut history = SheetHistory::default();
        history.note(&sheets(OLD));
        history.note(&sheets(NEW));
        let module = |css: &str| {
            format!(
                "const css = {}\nupdate(\"/a.css\", css)",
                script_string(css)
            )
        };
        for (before, after) in [(OLD.to_owned(), NEW.to_owned()), (module(OLD), module(NEW))] {
            let recorded = digest(&before);
            let proofs = history.proofs(&after, &BTreeSet::from([&*recorded]));
            assert_eq!(proofs.len(), 1);
            assert_eq!(proofs[0].0, recorded);
            let names = |class: &str| BTreeSet::from([ElementNames::new("p", None, class)]);
            assert!(proofs[0].1.change.may_reach(&names("c")));
            assert!(!proofs[0].1.change.may_reach(&names("b")));
        }
        // Something else changed as well.
        let more = module(NEW) + "\nother()";
        let old = digest(&module(OLD));
        for answer in [&*more, "no stylesheet"] {
            assert!(history.proofs(answer, &BTreeSet::from([&*old])).is_empty());
        }
    }

    #[test]
    fn a_screen_that_waited_for_several_saves_is_still_known() {
        let mut history = SheetHistory::default();
        for css in [OLD, ".x{color:red}", NEW] {
            history.note(&sheets(css));
        }
        for older in [OLD, ".x{color:red}"].map(digest) {
            let recorded = BTreeSet::from([&*older]);
            assert_eq!(history.proofs(NEW, &recorded).len(), 1);
        }
    }

    #[test]
    fn the_new_text_takes_the_place_of_the_old_one_everywhere() {
        let document =
            |css: &str| json!({"html": format!("<style>{css}</style><p>"), "sheets": [css, 1]});
        let mut history = SheetHistory::default();
        history.note(&sheets(OLD));
        let mut swaps = SheetSwaps::default();
        let mut before = OLD;
        for css in [NEW, ".x{color:red}"] {
            history.note(&sheets(css));
            let old = digest(before);
            let proofs = history.proofs(css, &BTreeSet::from([&*old]));
            swaps.add(&proofs[0].1);
            let mut restyled = document(OLD);
            swaps.apply(&mut restyled);
            assert_eq!(restyled, document(css));
            before = css;
        }
        assert_eq!(swaps.0.len(), 1);
    }
}
