//! What the server said about the files that it refuses. It tells every page that is open, so a
//! page can hear of a file that it does not use, and hears it again whenever somebody asks for
//! the file.

use super::Screen;
use crate::{
    served_inputs::{Reach, ServedInputs, reach},
    viewer::live::Condition,
};
use url::Url;

struct Message {
    text: String,
    /// Whether it named a file that the server refused. Any other failure is none of the
    /// server's words.
    about_refused: bool,
}

#[derive(Default)]
pub(super) struct Mistakes {
    /// The addresses that the server refused the last time it was asked for everything.
    refused: Vec<String>,
    /// Its messages, the newest one last.
    said: Vec<Message>,
    /// Whether the last message was known already.
    pub(super) echo: bool,
}

impl Mistakes {
    /// Takes a message in; whether it was known.
    pub(super) fn hear(&mut self, message: &str) -> bool {
        self.echo = self.knows(message);
        if !self.echo {
            self.said.push(Message {
                text: message.to_owned(),
                about_refused: false,
            });
        }
        self.echo
    }

    /// Whether the server said something about a file that it refuses still.
    pub(super) fn stand(&self) -> bool {
        self.said.iter().any(|said| said.about_refused)
    }

    pub(super) fn knows(&self, message: &str) -> bool {
        self.said.iter().any(|said| said.text == message)
    }

    /// Whether `message` is about a refused file that is none of `loaded`.
    pub(super) fn is_strange(&self, message: &str, loaded: &ServedInputs) -> bool {
        let mut about = self
            .refused
            .iter()
            .filter(|url| names(message, url))
            .peekable();
        about.peek().is_some()
            && about.all(|url| loaded.keys().all(|input| path(&input.url) != path(url)))
    }

    /// Takes in what the server answers `now`, and gives the messages that are over with it.
    pub(super) fn compare(&mut self, now: &ServedInputs) -> Vec<String> {
        let refused = now.iter().filter(|(_, answer)| answer.is_none());
        self.refused = refused.map(|(input, _)| input.url.clone()).collect();
        let mut over = Vec::new();
        for mut message in std::mem::take(&mut self.said) {
            if self.refused.iter().any(|url| names(&message.text, url)) {
                message.about_refused = true;
                self.said.push(message);
            } else if message.about_refused {
                over.push(message.text);
            }
        }
        over
    }

    /// The condition of the shown screen, when an error that it was told does not concern it.
    pub(super) fn after(&self, screen: &Screen, now: &ServedInputs) -> Option<Condition> {
        let Condition::Failed(reason) = &screen.condition else {
            return None;
        };
        let strange = screen.picture.is_some()
            && !screen.is_late
            && self.knows(reason)
            && self.is_strange(reason, &screen.inputs)
            && reach(&screen.inputs, now) == Reach::Same;
        strange.then_some(Condition::Current)
    }

    /// The condition with the server's own words about the file that it refuses, if it said any.
    pub(super) fn explained(
        &self,
        condition: Condition,
        screen: &Screen,
        now: &ServedInputs,
    ) -> Condition {
        let Condition::Failed(_) = &condition else {
            return condition;
        };
        let Reach::Refused(url) = reach(&screen.inputs, now) else {
            return condition;
        };
        let said = self.said.iter().rfind(|said| names(&said.text, &url));
        said.map_or(condition, |said| Condition::Failed(said.text.clone()))
    }
}

fn path(url: &str) -> &str {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let host = url.find("://").map_or(0, |scheme| scheme + 3);
    url[host..]
        .find('/')
        .map_or("", |start| &url[host + start..])
}

/// The path of `url` as a file system writes it.
fn file_path(url: &str) -> Option<String> {
    let file = Url::parse(&format!("file://{}", path(url))).ok()?;
    Some(file.to_file_path().ok()?.to_str()?.to_owned())
}

/// Whether `message` names the file behind `url`, at the end of any path.
pub(super) fn names(message: &str, url: &str) -> bool {
    let is_named = |file: &str| {
        let ends = |at: usize| {
            // A dot can end a sentence or go on with an extension.
            let rest = message[at + file.len()..].trim_start_matches('.');
            let next = rest.chars().next();
            !next.is_some_and(|next| next.is_alphanumeric() || "-_/".contains(next))
        };
        file.len() > 1 && message.match_indices(file).any(|(at, _)| ends(at))
    };
    is_named(path(url)) || file_path(url).is_some_and(|file| is_named(&file))
}
