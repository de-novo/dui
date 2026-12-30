//! Popovers that a button or a script shows and hides (HTML standard, section 6.12).
//!
//! A changed `popover` attribute does not hide an open one.
use super::focus;
use super::free::Names;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::window::Task;
use super::{Dom, dom, events, host};
use std::collections::BTreeMap;
use std::iter::successors;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Closes the others when it opens, and closes with the ones below it.
    Auto,
    /// Closes only the other hints.
    Hint,
    Manual,
}
impl Mode {
    fn word(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hint => "hint",
            Self::Manual => "manual",
        }
    }
}

/// A popover that is shown now. The document has them in the order of their opening.
pub struct Shown {
    id: u32,
    /// How it was opened. An automatic one inside of a hint is a hint.
    mode: Mode,
    /// What gets the focus back.
    previous: Option<u32>,
}
impl Shown {
    pub fn names(&self, names: &mut Names) {
        let Self {
            id,
            mode: _,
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

/// What the document knows of its popovers.
#[derive(Default)]
pub struct Popovers {
    shown: Vec<Shown>,
    /// The automatic one that the open hints belong to.
    parent: Option<u32>,
    /// The changes that run now, the inner ones last: the popover that closes, or none for one
    /// that opens. A listener of `beforetoggle` can start another change.
    running: Vec<Option<u32>>,
    /// What a script made the popover of a button.
    pub targets: BTreeMap<u32, u32>,
}
impl Popovers {
    pub fn names(&self, names: &mut Names) {
        let Self {
            shown,
            parent,
            running,
            // These hang on their buttons.
            targets: _,
        } = self;
        for own in shown {
            own.names(names);
        }
        names.objects.extend(parent);
        names.objects.extend(running.iter().flatten());
    }
    fn mode(&self, id: u32) -> Option<Mode> {
        Some(self.shown.iter().find(|own| own.id == id)?.mode)
    }
    /// The open ones of a kind, the last one first.
    fn all(&self, mode: Mode) -> Vec<u32> {
        let all = self.shown.iter().rev().filter(|own| own.mode == mode);
        all.map(|own| own.id).collect()
    }
    /// The kinds whose popovers close before this one, down to it.
    fn closes(&self, id: u32) -> &'static [Mode] {
        match self.mode(id) {
            Some(Mode::Auto) if self.parent == Some(id) => &[Mode::Hint, Mode::Auto],
            Some(Mode::Auto) => &[Mode::Auto],
            Some(Mode::Hint) => &[Mode::Hint],
            Some(Mode::Manual) | None => &[],
        }
    }
    fn remove(&mut self, id: u32) -> Option<Shown> {
        let at = self.shown.iter().position(|own| own.id == id)?;
        let own = self.shown.remove(at);
        if self.parent == Some(id) || self.all(Mode::Hint).is_empty() {
            self.parent = None;
        }
        Some(own)
    }
}

impl Dom {
    pub fn is_shown(&self, id: u32) -> bool {
        self.popovers.mode(id).is_some()
    }
    /// The kind that the attribute says. None if the element is no popover.
    fn mode(&self, id: u32) -> Answer<Option<Mode>> {
        if !self.element(id)?.is_html() {
            return Ok(None);
        }
        let word = self.attribute(id, "popover")?.map(str::to_ascii_lowercase);
        Ok(word.map(|word| match word.as_str() {
            "" | "auto" => Mode::Auto,
            "hint" => Mode::Hint,
            _ => Mode::Manual,
        }))
    }
    /// Whether a popover can be hidden, or shown.
    fn can_change(&self, id: u32, is_open: bool) -> Answer<bool> {
        if self.mode(id)?.is_none() {
            return Err("NotSupportedError: The element does not have a popover attribute.".into());
        }
        if self.is_shown(id) != is_open {
            return Ok(false);
        }
        if !is_open && !self.is_connected(id) {
            return Err("InvalidStateError: The popover element is not connected.".into());
        }
        Ok(true)
    }
    /// The last open popover around this one or around the button that opens it.
    fn anchor(&self, id: u32, source: Option<u32>) -> Option<u32> {
        let inside = |node: u32, own: u32| {
            successors(self.around(node), |id| self.around(*id)).any(|id| id == own)
        };
        let mut all = [Mode::Hint, Mode::Auto]
            .into_iter()
            .flat_map(|mode| self.popovers.all(mode));
        all.find(|own| inside(id, *own) || source.is_some_and(|node| inside(node, *own)))
    }
    /// A removed popover closes without an event, and so do the ones over it.
    pub fn hide_removed(&mut self, node: u32) {
        let shown = self.popovers.shown.iter().map(|own| own.id);
        let removed: Vec<_> = shown
            .filter(|own| self.outside(*own).any(|id| id == node))
            .collect();
        for id in removed {
            for mode in self.popovers.closes(id) {
                let over = self.popovers.all(*mode);
                for other in over.into_iter().take_while(|own| *own != id) {
                    self.popovers.remove(other);
                }
            }
            self.popovers.remove(id);
        }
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

/// Notes a change while it runs.
fn running(change: Option<u32>, run: impl FnOnce() -> Answer<()>) -> Answer<()> {
    dom(|dom| dom.popovers.running.push(change));
    let answer = run();
    dom(|dom| dom.popovers.running.pop());
    answer
}
/// Nobody called a method that could throw what a listener made impossible.
fn quiet(answer: Answer<()>) -> Answer<()> {
    let is_quiet = |error: &String| {
        error.starts_with("InvalidStateError") || error.starts_with("NotSupportedError")
    };
    answer.or_else(|error| if is_quiet(&error) { Ok(()) } else { Err(error) })
}
/// Closes the popovers of a kind that are over `end`, or all of them. What a listener opened
/// meanwhile closes as well, and hears nothing.
fn close(mode: Mode, end: Option<u32>, back: bool, tells: bool) -> Answer<()> {
    let mut over = dom(|dom| dom.popovers.all(mode));
    let count = over.iter().position(|id| Some(*id) == end);
    let kept = over.split_off(count.unwrap_or(over.len()));
    for id in over {
        quiet(hide(id, back, tells))?;
    }
    for id in dom(|dom| dom.popovers.all(mode)) {
        if !kept.contains(&id) {
            quiet(hide(id, back, false))?;
        }
    }
    Ok(())
}

fn show(id: u32, source: Option<u32>) -> Answer<()> {
    if dom(|dom| !dom.popovers.running.is_empty()) {
        let error = "InvalidStateError: A popover is already being shown or hidden.";
        return Err(error.into());
    }
    running(None, || open(id, source))
}
fn open(id: u32, source: Option<u32>) -> Answer<()> {
    if !dom(|dom| dom.can_change(id, false))? {
        return Ok(());
    }
    let change = Change {
        id,
        was_open: false,
        is_open: true,
        source,
    };
    if !change.tell("beforetoggle")? || !dom(|dom| dom.can_change(id, false))? {
        return Ok(());
    }
    let asked = dom(|dom| dom.mode(id))?;
    let mut mode = asked.unwrap_or(Mode::Manual);
    let mut below = None;
    if mode != Mode::Manual {
        below = dom(|dom| dom.anchor(id, source));
        if below.and_then(|id| dom(|dom| dom.popovers.mode(id))) == Some(Mode::Hint) {
            mode = Mode::Hint;
        }
        close(Mode::Hint, below, false, true)?;
        if mode == Mode::Auto {
            close(Mode::Auto, below, false, true)?;
        }
        if dom(|dom| dom.mode(id))? != asked {
            let error = "InvalidStateError: \
                         The popover attribute changed while the popover was being shown.";
            return Err(error.into());
        }
        if !dom(|dom| dom.can_change(id, false))? {
            return Ok(());
        }
    }
    let target = dom(|dom| {
        let own = &mut dom.popovers;
        let is_first = [Mode::Auto, Mode::Hint]
            .iter()
            .all(|mode| own.all(*mode).is_empty());
        let previous = dom.focused.filter(|_| is_first && mode != Mode::Manual);
        if mode == Mode::Hint
            && let Some(below) = below.filter(|id| own.mode(*id) == Some(Mode::Auto))
        {
            own.parent = Some(below);
        }
        own.shown.push(Shown { id, mode, previous });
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
    if !dom(|dom| dom.can_change(id, true))? {
        return Ok(());
    }
    // One that closes already has told of it.
    let tells = tells && dom(|dom| !dom.popovers.running.contains(&Some(id)));
    running(Some(id), || shut(id, back, tells))
}
fn shut(id: u32, back: bool, tells: bool) -> Answer<()> {
    for mode in dom(|dom| dom.popovers.closes(id)) {
        close(*mode, Some(id), back, tells)?;
    }
    if !dom(|dom| dom.can_change(id, true))? {
        return Ok(());
    }
    let change = Change {
        id,
        was_open: true,
        is_open: false,
        source: None,
    };
    if tells {
        change.tell("beforetoggle")?;
        if !dom(|dom| dom.can_change(id, true))? {
            return Ok(());
        }
    }
    let previous = dom(|dom| {
        let Some(own) = dom.popovers.remove(id) else {
            return Ok(None);
        };
        dom.version += 1;
        if tells {
            dom.toggled(change)?;
        }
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
        let is_open = dom.is_shown(id);
        let changes = match dom.action(button)? {
            "show" => !is_open,
            "hide" => is_open,
            _ => true,
        };
        let is_popover = dom.mode(id)?.is_some();
        Ok::<_, String>((changes && is_popover).then_some((id, is_open)))
    })?;
    let answer = match found {
        Some((id, true)) => hide(id, true, true),
        Some((id, false)) => show(id, Some(button)),
        None => Ok(()),
    };
    quiet(answer)
}
impl Dom {
    fn popover_of(&self, button: u32) -> Option<u32> {
        let name = self.attribute(button, "popovertarget").ok()??;
        // A script that names an element empties the attribute. A later name wins.
        let own = self.popovers.targets.get(&button);
        if let Some(own) = own.filter(|_| name.is_empty()) {
            let root = self.root(*own);
            return self.outside(button).any(|id| id == root).then_some(*own);
        }
        let mut all = self.elements_below(self.root(button));
        all.find(|id| self.attribute(*id, "id") == Ok(Some(name)))
    }
    fn action(&self, button: u32) -> Answer<&'static str> {
        let word = self.attribute(button, "popovertargetaction")?;
        let is = |own: &&str| word.is_some_and(|word| word.eq_ignore_ascii_case(own));
        Ok(["show", "hide"].into_iter().find(is).unwrap_or("toggle"))
    }
}
fn set_target(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let Some(target) = a[0].object() else {
            dom.popovers.targets.remove(&this);
            dom.remove_attribute(this, "popovertarget")?;
            return Ok(Value::Undefined);
        };
        if !dom.is_element(target) {
            return Err("TypeError: popoverTargetElement is an element or null.".into());
        }
        dom.set_attribute(this, "popovertarget", String::new())?;
        dom.popovers.targets.insert(this, target);
        Ok(Value::Undefined)
    })
}

/// The `source` of the options of a method.
fn source(options: &Value) -> Answer<Option<u32>> {
    let Value::Held(given) = options else {
        return Ok(None);
    };
    let source = host()?.property(*given, "source", 'O')?;
    if source == Value::Undefined {
        return Ok(None);
    }
    let id = source.object();
    let is_html = |id: u32| dom(|dom| dom.element(id).is_ok_and(super::tree::Element::is_html));
    if !id.is_some_and(is_html) {
        return Err("TypeError: The source of a popover is an HTML element.".into());
    }
    Ok(id)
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
        hide(this, true, true)?;
    } else if !is_open && force != Some(false) {
        show(this, source(&a[0])?)?;
    } else {
        dom(|dom| dom.can_change(this, is_open))?;
    }
    Ok(dom(|dom| dom.is_shown(this)).into())
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("HTMLElement", "popover", "", Get, |this, _| dom(|dom| Ok(dom.mode(this)?.map_or(Value::Null, |mode| mode.word().into())))),
    Member("HTMLElement", "popover", "n", Set, |this, a| dom(|dom| {
        if a[0] == Value::Null { dom.remove_attribute(this, "popover")?; } else { dom.set_attribute(this, "popover", a[0].text().to_owned())?; }
        Ok(Value::Undefined)
    })),
    Member("HTMLElement", "showPopover", "D", Call, |this, a| show(this, source(&a[0])?).map(|()| Value::Undefined)),
    Member("HTMLElement", "hidePopover", "", Call, |this, _| hide(this, true, true).map(|()| Value::Undefined)),
    Member("HTMLElement", "togglePopover", "*", Call, toggle),
    Member("HTMLButtonElement|HTMLInputElement", "popoverTargetElement", "", Get, |this, _| dom(|dom| Ok(dom.popover_of(this).into()))),
    Member("HTMLButtonElement|HTMLInputElement", "popoverTargetElement", "o", Set, set_target),
    Member("HTMLButtonElement|HTMLInputElement", "popoverTargetAction", "", Get, |this, _| dom(|dom| dom.action(this)).map(Value::from)),
    Member("HTMLButtonElement|HTMLInputElement", "popoverTargetAction", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "popovertargetaction", a[0].text().to_owned())).map(|_| Value::Undefined)),
];
