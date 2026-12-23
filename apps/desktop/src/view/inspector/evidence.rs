//! What the capture of the selected width recorded about the page it reached.
use super::{status_name, topic};
use crate::{
    i18n::{self, Strings},
    store::{CellItem, ScreenItem},
    tokens::Palette,
    view::{DuiDesktopView, widgets::small},
};
use gpui_kit::{Div, Stateful, base::StyledExt, component::label::Label, prelude::*};
use serde_json::Value;

/// The recorded facts, one line each. Lines without a color of their own take the panel's.
fn evidence_lines(screen: &ScreenItem, evidence: &Value, p: &Palette, tr: &Strings) -> Vec<Label> {
    let matched = |value: &Value| match value.as_bool() {
        Some(true) => tr.matched,
        Some(false) => tr.unmatched,
        None => tr.not_observed,
    };
    let text = |key: &str| evidence[key].as_str().unwrap_or(tr.not_observed);
    let status = evidence["screenStatus"].as_str().unwrap_or("unverified");
    let answer = evidence["documentStatus"]
        .as_u64()
        .map_or_else(|| tr.not_observed.to_owned(), |code| code.to_string());
    let by_project = evidence["selectorSource"] == "project";
    let condition = if by_project {
        tr.project_condition
    } else {
        tr.default_readiness
    };
    let facts = [
        format!("{} · {}", tr.screen_evidence, status_name(status, tr)),
        format!(
            "{} → {} · {}",
            screen.path,
            text("observedPath"),
            matched(&evidence["routeMatches"])
        ),
        format!("HTTP {answer}"),
        format!(
            "{condition} · {} · {}",
            text("selector"),
            matched(&evidence["selectorMatched"])
        ),
    ];
    let mut lines = Vec::from(facts.map(|fact| small(fact, p.foreground)));
    if let Some(canonical) = evidence["canonicalPath"].as_str() {
        let same = matched(&evidence["canonicalMatches"]);
        lines.push(Label::new(format!("rel=canonical · {canonical} · {same}")).text_xs());
    }
    if by_project {
        let visible = matched(&evidence["selectorVisible"]);
        lines.push(Label::new(format!("{} · {visible}", tr.visible_match)).text_xs());
    }
    if evidence["settled"] == false {
        lines.push(Label::new(tr.did_not_settle).text_xs());
    }
    if let Some(heading) = evidence["heading"].as_str() {
        let text = format!("{} · {heading}", tr.observed_heading);
        lines.push(small(text, p.foreground));
    }
    lines
}

/// The address the capture ended at, when it is not the screen's.
fn other_path<'a>(cell: &'a CellItem, screen: &ScreenItem) -> Option<&'a str> {
    let observed = cell.observed_path.as_deref()?;
    (!observed.is_empty() && observed != screen.path).then_some(observed)
}

impl DuiDesktopView {
    /// Nothing for a verified width with no evidence, error or other address to tell of.
    pub(super) fn evidence_box(&self, screen: &ScreenItem) -> Option<Stateful<Div>> {
        let cell = self.active_cell()?;
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let mut lines = Vec::new();
        let failed = cell.status_kind != "verified";
        if failed {
            let reason = cell.reason.as_deref().unwrap_or("missing-evidence");
            let text = format!("{} · {reason}", status_name(&cell.status_kind, tr));
            lines.push(small(text, p.primary).font_semibold());
        }
        if let Some(evidence) = &cell.screen_evidence {
            lines.extend(evidence_lines(screen, evidence, &p, tr));
        }
        let errors = cell.http_errors.iter();
        lines.extend(errors.map(|error| small(error.clone(), p.foreground)));
        if let Some(path) = other_path(cell, screen) {
            lines.push(small(format!("URL: {path}"), p.muted_foreground));
        }
        if lines.is_empty() {
            return None;
        }
        let numbered = lines.into_iter().enumerate();
        let numbered = numbered.map(|(idx, line)| line.id(("evidence-line", idx)));
        Some(
            topic("inspector-cell-diagnostics", &p)
                .when(failed, |el| el.border_color(p.primary))
                .gap_1()
                .children(numbered),
        )
    }
}
