//! Enter one widget of the recursive builder. Pause for missing locale
//! data or a table that still needs the host's style callback.
use super::{Catalog, F, calendar::Locale, name};
use crate::content::arguments::Prepared;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub struct Widget(F, Option<String>, Prepared);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Next {
    Parts(F),
    Ready(Box<Widget>),
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Step {
    Requests {
        requests: Vec<String>,
    },
    Placed {
        #[serde(skip_serializing_if = "Option::is_none")]
        environment: Option<F>,
        #[serde(skip_serializing_if = "Value::is_null")]
        language: Value,
        #[serde(flatten)]
        next: Next,
    },
}

impl Catalog {
    pub fn step(&self, input: &F) -> Step {
        let platform = input.string("platform").unwrap_or_default();
        let tree = self.tree(platform);
        let placed = tree.placed(input.at("view"), input.at("outer"), input.at("lengths"));
        // A bar can replace its view, so capture the speaker's state first.
        let environment = placed.field("environment").cloned();
        let tag = placed
            .at("environment")
            .string("locale")
            .unwrap_or("en-US")
            .replace('_', "-");
        let locale = Locale::new(&tag, input.at("answers"));
        let timed = tree.clock(placed, &locale);
        let requests = locale.requests();
        if !requests.is_empty() {
            return Step::Requests { requests };
        }
        let device = tree.device(timed);
        let (view, language) = tree.implied(&device).unwrap_or((device, Value::Null));
        let class = name(&view);
        let next = if tree.rules.at("words").at("arguments").has(class)
            || self.needs_parts(view.string("platform").unwrap_or(platform), class)
        {
            Next::Parts(view)
        } else {
            Next::Ready(Box::new(self.dress(view, input)))
        };
        Step::Placed {
            environment,
            language,
            next,
        }
    }

    pub fn dress(&self, view: F, input: &F) -> Widget {
        let tree = self.tree(input.string("platform").unwrap_or_default());
        let dressed = tree.dressed(
            view,
            input.at("theme"),
            input.at("texts").items(),
            input.at("icons"),
        );
        let (kind, prepared) = self.prepare_widget(dressed.at("node"));
        Widget(dressed, kind, prepared)
    }
}
