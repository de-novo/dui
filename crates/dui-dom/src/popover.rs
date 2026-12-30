//! Popovers that a button or a script shows and hides (HTML standard, section 6.12).
//!
//! `popover=hint` is not built, and a changed `popover` attribute does not hide an open one.
use super::focus;
use super::free::Names;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::window::Task;
use super::{Dom, dom, events, host, missing};
use std::iter::successors;

/// A popover that is shown now. The document has them in the order of their opening.
pub struct Shown {
    id: u32,
    /// Closes with the ones below it, unlike a manual one.
    auto: bool,
    /// What gets the focus back.
    previous: Option<u32>,
}
impl Shown {
    pub fn names(&self, names: &mut Names) {
        let Self {
            id,
            auto: _,
            previous,
        } = self;
        names.objects.push(*id);
        names.objects.extend(previous);
    }
}
/// What a popover says when it opens or closes.
#[derive(Clone, Copy)]
pub struct Change {
    pub id: u32,
    was_open: bool,
    is_open: bool,
    pub source: Option<u32>,
}
impl Change {
    /// Sends the event. False if a listener canceled it.
    pub fn tell(self, name: &str) -> Answer<bool> {
        let word = |open| Value::from(if open { "open" } else { "closed" });
        let fields = [
            ("oldState", word(self.was_open)),
            ("newState", word(self.is_open)),
            ("source", self.source.into()),
        ];
        let cancelable = name == "beforetoggle" && self.is_open;
        events::fire(self.id, "ToggleEvent", name, false, cancelable, &fields)
    }
}

impl Dom {
    pub fn is_shown(&self, id: u32) -> bool {
        self.popovers.iter().any(|own| own.id == id)
    }
    /// Whether the popover is an automatic one. None if the element is no popover.
    fn is_auto(&self, id: u32) -> Answer<Option<bool>> {
        if !self.element(id)?.is_html() {
            return Ok(None);
        }
        let word = self.attribute(id, "popover")?.map(str::to_ascii_lowercase);
        if word.as_deref() == Some("hint") {
            return missing("popover=hint");
        }
        Ok(word.map(|word| word.is_empty() || word == "auto"))
    }
    /// Whether a popover can be hidden, or shown.
    fn can_change(&self, id: u32, is_open: bool) -> Answer<bool> {
        if self.is_auto(id)?.is_none() {
            return Err("NotSupportedError: The element is no popover.".into());
        }
        if self.is_shown(id) != is_open {
            return Ok(false);
        }
        if !self.is_connected(id) {
            return Err("InvalidStateError: The popover is not in the document.".into());
        }
        Ok(true)
    }
    /// The last open popover around this one or around the button that opens it.
    fn anchor(&self, id: u32, source: Option<u32>) -> Option<u32> {
        let inside = |node: u32, own: u32| {
            successors(self.around(node), |id| self.around(*id)).any(|id| id == own)
        };
        let mut all = self.popovers.iter().rev().filter(|own| own.auto);
        all.find(|own| inside(id, own.id) || source.is_some_and(|node| inside(node, own.id)))
            .map(|own| own.id)
    }
    /// The automatic popovers over this one, or all of them, the last one first.
    fn over(&self, id: Option<u32>) -> Vec<u32> {
        let autos = self.popovers.iter().rev().filter(|own| own.auto);
        autos
            .map(|own| own.id)
            .take_while(|own| Some(*own) != id)
            .collect()
    }
    /// A removed popover closes without an event, and so do the ones over it.
    pub fn hide_removed(&mut self, node: u32) {
        let mut all = std::mem::take(&mut self.popovers);
        let mut closed = false;
        all.retain(|own| {
            let is_removed = self.outside(own.id).any(|id| id == node);
            closed |= is_removed && own.auto;
            !is_removed && !(closed && own.auto)
        });
        self.popovers = all;
    }
    /// `toggle` comes later, and once for several changes.
    fn toggled(&mut self, mut change: Change) -> Answer<()> {
        let id = change.id;
        let own = |task: &mut Task| matches!(task, Task::Toggle(own) if own.id == id);
        let mut tasks = self.tasks.iter_mut();
        if let Some(Task::Toggle(before)) = tasks.find_map(|task| task.take_if(own)) {
            change.was_open = before.was_open;
        }
        self.version += 1;
        self.later(Task::Toggle(change))
    }
}

fn show(id: u32, source: Option<u32>) -> Answer<()> {
    if !dom(|dom| dom.can_change(id, false))? {
        return Ok(());
    }
    let auto = dom(|dom| dom.is_auto(id))?;
    let change = Change {
        id,
        was_open: false,
        is_open: true,
        source,
    };
    if !change.tell("beforetoggle")? || !dom(|dom| dom.can_change(id, false))? {
        return Ok(());
    }
    if auto == Some(true) {
        let below = dom(|dom| dom.anchor(id, source));
        for other in dom(|dom| dom.over(below)) {
            hide(other, false, true)?;
        }
        // One that a listener opened meanwhile hears nothing.
        for other in dom(|dom| dom.over(below)) {
            hide(other, false, false)?;
        }
    }
    if dom(|dom| dom.is_auto(id))? != auto {
        return Err("InvalidStateError: The kind of the popover changed.".into());
    }
    if !dom(|dom| dom.can_change(id, false))? {
        return Ok(());
    }
    let auto = auto == Some(true);
    let target = dom(|dom| {
        let is_first = auto && dom.over(None).is_empty();
        let previous = dom.focused.filter(|_| is_first);
        dom.popovers.push(Shown { id, auto, previous });
        dom.version += 1;
        let mut all = std::iter::once(id).chain(dom.elements_below(id));
        all.find(|id| dom.has(*id, "autofocus"))
            .filter(|id| dom.is_focusable(*id) && dom.focused != Some(*id))
    });
    if target.is_some() {
        focus::set(target)?;
    }
    dom(|dom| dom.toggled(change))
}
/// Hides a popover that is open. `back` gives the focus back to what had it before.
fn hide(id: u32, back: bool, tells: bool) -> Answer<()> {
    let kind = |dom: &mut Dom| Some(dom.popovers.iter().find(|own| own.id == id)?.auto);
    let Some(auto) = dom(kind) else {
        return Ok(());
    };
    if auto {
        for other in dom(|dom| dom.over(Some(id))) {
            hide(other, back, tells)?;
        }
    }
    let change = Change {
        id,
        was_open: true,
        is_open: false,
        source: None,
    };
    if tells {
        change.tell("beforetoggle")?;
    }
    let previous = dom(|dom| {
        let at = dom.popovers.iter().position(|own| own.id == id);
        let Some(at) = at else {
            return Ok(None);
        };
        let own = dom.popovers.remove(at);
        dom.toggled(change)?;
        let had_focus = |own: u32| dom.outside(own).any(|own| own == id);
        let is_inside = dom.focused.is_some_and(had_focus);
        let previous = own.previous.filter(|_| back && is_inside);
        Ok::<_, String>(previous.filter(|own| dom.is_focusable(*own) && dom.focused != Some(*own)))
    })?;
    if previous.is_some() {
        focus::set(previous)?;
    }
    Ok(())
}
/// What a click on a button does with the popover that it names.
pub fn activate(button: u32) -> Answer<()> {
    let found = dom(|dom| {
        let Some(id) = dom.popover_of(button).filter(|_| dom.is_connected(button)) else {
            return Ok(None);
        };
        let action = dom.attribute(button, "popovertargetaction")?;
        let action = action.unwrap_or_default().to_ascii_lowercase();
        let is_open = dom.is_shown(id);
        let changes = match action.as_str() {
            "show" => !is_open,
            "hide" => is_open,
            _ => true,
        };
        let is_popover = dom.is_auto(id)?.is_some();
        Ok::<_, String>((changes && is_popover).then_some((id, is_open)))
    })?;
    let answer = match found {
        Some((id, true)) => hide(id, true, true),
        Some((id, false)) => show(id, Some(button)),
        None => Ok(()),
    };
    // Nobody called a method that could throw what a listener made impossible.
    let is_quiet = |error: &String| {
        error.starts_with("InvalidStateError") || error.starts_with("NotSupportedError")
    };
    answer.or_else(|error| if is_quiet(&error) { Ok(()) } else { Err(error) })
}
impl Dom {
    fn popover_of(&self, button: u32) -> Option<u32> {
        let name = self.attribute(button, "popovertarget").ok()??;
        let mut all = self.elements_below(self.root(button));
        all.find(|id| self.attribute(*id, "id") == Ok(Some(name)))
    }
}

/// The `source` of the options of a method.
fn source(options: &Value) -> Answer<Option<u32>> {
    let Value::Held(given) = options else {
        return Ok(None);
    };
    Ok(host()?.property(*given, "source", 'O')?.object())
}
fn hide_now(id: u32) -> Answer<()> {
    if dom(|dom| dom.can_change(id, true))? {
        hide(id, true, true)?;
    }
    Ok(())
}
fn toggle(this: u32, a: &[Value]) -> Answer {
    let force = if let Value::Held(given) = a[0] {
        host()?.property(given, "force", 'B')?
    } else {
        a[0].clone()
    };
    let force = if let Value::Bool(force) = force {
        Some(force)
    } else {
        None
    };
    let is_open = dom(|dom| dom.is_shown(this));
    if is_open && force != Some(true) {
        hide_now(this)?;
    } else if !is_open && force != Some(false) {
        show(this, source(&a[0])?)?;
    } else {
        dom(|dom| dom.can_change(this, is_open))?;
    }
    Ok(dom(|dom| dom.is_shown(this)).into())
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("HTMLElement", "popover", "", Get, |this, _| dom(|dom| Ok(match dom.is_auto(this)? { Some(true) => "auto".into(), Some(false) => "manual".into(), None => Value::Null }))),
    Member("HTMLElement", "popover", "n", Set, |this, a| dom(|dom| {
        if a[0] == Value::Null { dom.remove_attribute(this, "popover")?; } else { dom.set_attribute(this, "popover", a[0].text().to_owned())?; }
        Ok(Value::Undefined)
    })),
    Member("HTMLElement", "showPopover", "D", Call, |this, a| show(this, source(&a[0])?).map(|()| Value::Undefined)),
    Member("HTMLElement", "hidePopover", "", Call, |this, _| hide_now(this).map(|()| Value::Undefined)),
    Member("HTMLElement", "togglePopover", "*", Call, toggle),
    Member("HTMLButtonElement|HTMLInputElement", "popoverTargetElement", "", Get, |this, _| dom(|dom| Ok(dom.popover_of(this).into()))),
];
