//! The element with the focus (HTML standard, section 6.6).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, Dom, WINDOW, dom, events, host, reflect};

impl Dom {
    /// An attribute can affect the field through an ancestor or a sibling selector.
    /// Text outside a style sheet and changes in unrelated branches need no frame.
    pub fn focus_changed(&mut self, target: u32, added: &[u32], removed: &[u32]) {
        let Some(field) = self.focused else { return };
        if self.focus_style_changed || !self.is_element(target) {
            return;
        }
        let sheet = |id| self.is(id, "style") || self.is(id, "link");
        if added.is_empty() && removed.is_empty() {
            self.focus_style_changed = sheet(target)
                || target == field
                || self
                    .parent(target)
                    .is_some_and(|parent| self.ancestors(field).any(|id| id == parent));
        } else {
            self.focus_style_changed = sheet(target)
                || added
                    .iter()
                    .chain(removed)
                    .any(|&id| sheet(id) || self.elements_below(id).any(sheet));
        }
    }

    /// Whether an element can have focus before checking its rendered style.
    pub fn is_focusable(&self, id: u32) -> bool {
        let Ok(element) = self.element(id) else {
            return false;
        };
        if !self.is_connected(id) {
            return false;
        }
        let index = || {
            self.attribute(id, "tabindex")
                .ok()
                .flatten()
                .and_then(reflect::integer)
        };
        if !element.is_html() {
            return index().is_some() || (element.name == "a" && self.has(id, "href"));
        }
        match element.name.as_str() {
            "input" => self.input_type(id) != "hidden" && !self.is_disabled(id),
            "button" | "select" | "textarea" => !self.is_disabled(id),
            "a" if self.has(id, "href") => true,
            "summary" if self.parent(id).is_some_and(|id| self.is(id, "details")) => true,
            _ => index().is_some() || self.has(id, "contenteditable"),
        }
    }
}
fn tell(name: &str, target: u32, other: Option<u32>, bubbles: bool) -> Answer<()> {
    let fields = [
        ("relatedTarget", other.into()),
        ("view", Value::Object(WINDOW)),
    ];
    events::fire(target, "FocusEvent", name, bubbles, false, &fields).map(drop)
}
/// Gives the focus to an element, or takes it away.
pub fn set(new: Option<u32>) -> Answer {
    let (old, new) = dom(|dom| {
        let new = new.filter(|id| dom.is_focusable(*id) || dom.focused == Some(*id));
        (
            std::mem::take(&mut dom.focused).filter(|old| Some(*old) != new),
            new,
        )
    });
    if let Some(old) = old {
        tell("blur", old, new, false)?;
        tell("focusout", old, new, true)?;
        // A listener that moved the focus has the last word.
        if dom(|dom| dom.focused.is_some()) {
            return Ok(Value::Undefined);
        }
    }
    let Some(new) = new else {
        return Ok(Value::Undefined);
    };
    dom(|dom| {
        dom.focused = Some(new);
        dom.version += 1;
        dom.checked = dom.version;
        dom.focus_style_changed = false;
    });
    tell("focus", new, old, false)?;
    if dom(|dom| dom.focused == Some(new)) {
        tell("focusin", new, old, true)?;
    }
    Ok(Value::Undefined)
}
impl Dom {
    /// Notes that a dialog got modal, or that it closed.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn mark_modal(&mut self, dialog: u32, is_modal: bool) {
        if is_modal {
            self.modal = Some(dialog);
        } else if self.modal == Some(dialog) {
            self.modal = None;
        }
        self.version += 1;
    }
}
/// The host coalesces changes into one check per document at the next frame.
/// In particular, never resolve style inside a setter.
pub fn check() -> Answer<()> {
    if dom(|dom| {
        let Some(field) = dom.focused else {
            return false;
        };
        let changed = std::mem::replace(&mut dom.checked, dom.version) != dom.version;
        changed && (dom.focus_style_changed || !dom.is_focusable(field))
    }) {
        host()?.lose_focus();
    }
    Ok(())
}
/// Recheck the current target. A menu may already have reopened in the same task.
pub fn fix() -> Answer {
    let lost = dom(|dom| -> Answer<bool> {
        dom.focus_style_changed = false;
        let Some(own) = dom.focused else {
            return Ok(false);
        };
        Ok(!dom.is_focusable(own) || !dom.shown_for_focus(own)?)
    })?;
    if lost {
        return set(None);
    }
    Ok(Value::Undefined)
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Element", "scrollLeft", "", Get, |this, _| dom(|dom| Ok(dom.element(this)?.scroll[0].into()))),
    Member("Element", "scrollTop", "", Get, |this, _| dom(|dom| Ok(dom.element(this)?.scroll[1].into()))),
    Member("Element", "scrollLeft", "e", Set, |this, a| dom(|dom| {
        dom.element_mut(this)?.scroll[0] = a[0].number();
        Ok(Value::Undefined)
    })),
    Member("Element", "scrollTop", "e", Set, |this, a| dom(|dom| {
        dom.element_mut(this)?.scroll[1] = a[0].number();
        Ok(Value::Undefined)
    })),
    Member("HTMLElement|SVGElement", "focus", "D", Call, |this, _| {
        if dom(|dom| dom.is_focusable(this) && dom.focused != Some(this)) { set(Some(this)) } else { Ok(Value::Undefined) }
    }),
    Member("HTMLElement|SVGElement", "blur", "", Call, |this, _| if dom(|dom| dom.focused == Some(this)) { set(None) } else { Ok(Value::Undefined) }),
    Member("Document", "activeElement", "", Get, |this, _| dom(|dom| Ok(dom.focused.filter(|_| this == DOCUMENT).map(|own| dom.seen_from(own, this)).or_else(|| dom.body(this)).or_else(|| dom.root_element(this)).into()))),
    Member("Document", "hasFocus", "", Call, |this, _| Ok((this == DOCUMENT).into())),
    Member("HTMLElement|SVGElement", "tabIndex", "", Get, |this, _| dom(|dom| {
        let own = dom.attribute(this, "tabindex")?.and_then(reflect::integer);
        let element = dom.element(this)?;
        let first = match element.name.as_str() {
            "button" | "input" | "select" | "textarea" | "iframe" | "summary" => true,
            "a" | "area" => dom.has(this, "href"),
            _ => false,
        };
        Ok(own.unwrap_or(if first { 0.0 } else { -1.0 }).into())
    })),
    Member("HTMLElement|SVGElement", "tabIndex", "i", Set, |this, a| dom(|dom| dom.set_attribute(this, "tabindex", a[0].number().to_string()).map(|()| Value::Undefined))),
    Member("HTMLElement", "hidden", "", Get, |this, _| dom(|dom| Ok(dom.has(this, "hidden").into()))),
    Member("HTMLElement", "hidden", "*", Set, |this, a| dom(|dom| { if a[0].is_true() || matches!(&a[0], Value::Text(text) if !text.is_empty()) { dom.set_attribute(this, "hidden", String::new())?; } else { dom.remove_attribute(this, "hidden")?; } Ok(Value::Undefined) })),
    Member("HTMLElement", "draggable", "", Get, |this, _| dom(|dom| {
        let other = dom.is(this, "img") || (dom.is(this, "a") && dom.has(this, "href"));
        Ok(match dom.attribute(this, "draggable")? { Some("true") => true, Some("false") => false, _ => other }.into())
    })),
    Member("HTMLElement", "draggable", "b", Set, |this, a| dom(|dom| dom.set_attribute(this, "draggable", a[0].is_true().to_string()).map(|()| Value::Undefined))),
    Member("HTMLElement", "translate", "", Get, |this, _| dom(|dom| {
        let own = dom.ancestors(this).find_map(|id| match dom.attribute(id, "translate").ok()?? { "" | "yes" => Some(true), "no" => Some(false), _ => None });
        Ok(own.unwrap_or(true).into())
    })),
    Member("HTMLElement", "translate", "b", Set, |this, a| dom(|dom| dom.set_attribute(this, "translate", if a[0].is_true() { "yes" } else { "no" }.into()).map(|()| Value::Undefined))),
    Member("HTMLElement", "nonce", "", Get, |this, _| dom(|dom| Ok(dom.attribute(this, "nonce")?.unwrap_or_default().into()))),
    Member("HTMLElement", "nonce", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "nonce", a[0].text().to_owned()).map(|()| Value::Undefined))),
];
