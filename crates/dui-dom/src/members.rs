//! Every API that a page finds, and what of it is built. The host defines them from `describe`.
use super::value::{Answer, Value};
use super::{
    abort, attributes, blob, controls, cookies, css, custom, document, dom, events, focus, illegal,
    lists, markup, missing, nodes, observers, popover, reader, reflect, rules, selection, shadow,
    storage, style, walker, window,
};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Get,
    Set,
    Call,
    New,
    /// A function of the interface object.
    Static,
}
type Run = fn(u32, &[Value]) -> Answer;
/// The interfaces, the name and the arguments of one member. The host converts each argument as
/// its letter says and then calls the function:
///
/// `s` a text, `z` a text or an empty one for null, `n` a text or null, `b` a boolean, `i` a
/// signed and `u` an unsigned integer, `d` a finite number, `e` a number that can also be NaN or infinite,
/// `x` a Blob or otherwise a text, `p` the parts of a Blob (see `blob::join`), `o` an object of this DOM, `f` a
/// function or an object that listens, `D` an optional dictionary, `m` an object of this DOM or
/// else a text, `v` an object of this DOM, a number or null, `l` a list of objects of
/// this DOM, `*` any value. A capital letter allows `undefined`. After `+` the last letter
/// goes for all other arguments. A constructor
/// with `T` gets the class that `new` was called on.
pub struct Member(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Kind,
    pub Run,
);

/// What an API does here.
#[derive(Clone, Copy)]
enum Action {
    Run(Run),
    Frame(fn(super::frames::Frame) -> u32),
    Reflect(&'static reflect::Rule, bool),
    /// The handler of the event with this name.
    Handler(&'static str, bool),
    /// A field that the constructor of an event takes.
    Field(usize),
    Style(&'static str, bool),
    /// A role or an ARIA property that only the class of an element knows.
    Word(&'static str, bool),
    /// The constructor of an event with this interface.
    Event(&'static str),
}

const TABLES: &[&[Member]] = &[
    abort::MEMBERS,
    attributes::MEMBERS,
    blob::MEMBERS,
    controls::MEMBERS,
    custom::MEMBERS,
    document::MEMBERS,
    events::MEMBERS,
    focus::MEMBERS,
    super::forms::MEMBERS,
    lists::MEMBERS,
    markup::MEMBERS,
    nodes::MEMBERS,
    observers::MEMBERS,
    popover::MEMBERS,
    reader::MEMBERS,
    storage::MEMBERS,
    cookies::MEMBERS,
    css::MEMBERS,
    rules::MEMBERS,
    selection::MEMBERS,
    shadow::MEMBERS,
    style::MEMBERS,
    walker::MEMBERS,
    window::MEMBERS,
    window::PARTS,
];

/// What a page finds on jsdom, by interface. `rust-dom names` writes the file and says its form.
const NAMES: &str = include_str!("names.txt");
/// What a browser has beside the names of jsdom. jsdom defines the first on each event.
const MORE: &[(&str, &str)] = &[
    ("CSSStyleProperties", "WebkitClipPath= webkitClipPath="),
    ("Event", "isTrusted"),
    ("History", "scrollRestoration="),
    (
        "ElementInternals",
        "checkValidity/0 form reportValidity/0 setFormValue/1 setValidity/0 states validationMessage validity willValidate",
    ),
    (
        "HTMLElement",
        "popover= hidePopover/0 showPopover/0 togglePopover/0",
    ),
    ("HTMLMediaElement", "error"),
    (
        "HTMLButtonElement",
        "popoverTargetAction= popoverTargetElement=",
    ),
    (
        "HTMLInputElement",
        "popoverTargetAction= popoverTargetElement=",
    ),
];

/// The interfaces that jsdom does not have, in the form of the names.
const NEW: &[&str] = &[
    "FormDataEvent:Event formData",
    "ToggleEvent:Event newState oldState source",
    "MediaError: MEDIA_ERR_ABORTED:1 MEDIA_ERR_NETWORK:2 MEDIA_ERR_DECODE:3 MEDIA_ERR_SRC_NOT_SUPPORTED:4",
];

/// The page gets these from the host's own platform.
pub const GIVEN: &[&str] = &[
    "Headers",
    "TextDecoder",
    "TextEncoder",
    "URL",
    "URLSearchParams",
];

struct Table {
    /// The place of each interface, and its parents up to the first.
    interfaces: BTreeMap<&'static str, (u32, Vec<&'static str>)>,
    actions: Vec<(&'static str, &'static str, Action)>,
    lines: String,
}

thread_local! {
    static TABLE: Table = Table::new();
}

impl Table {
    fn new() -> Self {
        let mut rows = BTreeMap::new();
        for Member(interfaces, name, arguments, kind, run) in TABLES.iter().copied().flatten() {
            for interface in interfaces.split('|') {
                rows.insert((interface, *name, *kind), (*arguments, Action::Run(*run)));
            }
        }
        rows.insert(
            ("HTMLIFrameElement", "contentWindow", Kind::Get),
            ("", Action::Frame(|frame| frame.window)),
        );
        rows.insert(
            ("HTMLIFrameElement", "contentDocument", Kind::Get),
            ("", Action::Frame(|frame| frame.document)),
        );
        let mut table = Self {
            interfaces: BTreeMap::new(),
            actions: Vec::new(),
            lines: String::new(),
        };
        for line in NAMES.lines().chain(NEW.iter().copied()) {
            let Some((head, members)) = line.split_once(' ') else {
                if let Some((name, interface)) = line.split_once('=') {
                    let new = table.add(interface, name, rows.get(&(name, "", Kind::New)));
                    let _ = writeln!(table.lines, "A\t{name}\t{interface}\t{}\t{}", new.0, new.1);
                }
                continue;
            };
            let (interface, parent) = head.split_once(':').unwrap_or((head, ""));
            if GIVEN.contains(&interface) {
                continue;
            }
            let place = table.interfaces.len() as u32;
            table.interfaces.insert(interface, (place, vec![parent]));
            let row = rows.get(&(interface, "", Kind::New));
            let (new, arguments) = if events::is_event(interface) {
                (table.action(interface, "", Action::Event(interface)), "sD")
            } else {
                table.add(interface, "", row)
            };
            let _ = writeln!(table.lines, "I\t{interface}\t{parent}\t{new}\t{arguments}");
            let more = MORE.iter().filter(|(name, _)| *name == interface);
            for member in members
                .split(' ')
                .chain(more.flat_map(|(_, names)| names.split(' ')))
            {
                table.member(interface, member, &rows);
            }
        }
        table.follow();
        table
    }
    /// The number of an action and its arguments. -1 if it is not built.
    fn add(
        &mut self,
        interface: &'static str,
        name: &'static str,
        row: Option<&(&'static str, Action)>,
    ) -> (i32, &'static str) {
        row.map_or((-1, ""), |(arguments, action)| {
            (self.action(interface, name, *action), *arguments)
        })
    }
    fn action(&mut self, interface: &'static str, name: &'static str, action: Action) -> i32 {
        self.actions.push((interface, name, action));
        self.actions.len() as i32 - 1
    }
    fn member(
        &mut self,
        interface: &'static str,
        member: &'static str,
        rows: &BTreeMap<(&str, &str, Kind), (&'static str, Action)>,
    ) {
        if member.is_empty() {
            return;
        }
        let row = |name, kind| rows.get(&(interface, name, kind));
        if let Some((name, value)) = member.split_once(':') {
            let _ = writeln!(self.lines, "C\t{interface}\t{name}\t{value}");
            return;
        }
        if let Some((name, length)) = member.split_once('/') {
            let (kind, own) = match name.strip_prefix('^') {
                Some(own) => (Kind::Static, own),
                None => (Kind::Call, name),
            };
            let (call, arguments) = self.add(interface, own, row(own, kind));
            let _ = writeln!(
                self.lines,
                "F\t{interface}\t{name}\t{call}\t{arguments}\t{length}"
            );
            return;
        }
        let (name, writable) = match member.strip_suffix('=') {
            Some(name) => (name, true),
            None => (member, false),
        };
        let get = row(name, Kind::Get).map(|(_, action)| *action);
        let set = row(name, Kind::Set).map(|(_, action)| *action);
        let handler = name.strip_prefix("on").filter(|_| writable);
        let rule = reflect::rule(interface, name);
        let field = events::position(interface, name);
        let (other_get, other_set, arguments) = if let Some(rule) = rule {
            let set = Action::Reflect(rule, true);
            (
                Some(Action::Reflect(rule, false)),
                Some(set),
                rule.argument(),
            )
        } else if let Some(event) = handler {
            let set = Action::Handler(event, true);
            (Some(Action::Handler(event, false)), Some(set), "*")
        } else if interface == "CSSStyleProperties" {
            let set = Action::Style(name, true);
            (Some(Action::Style(name, false)), Some(set), "z")
        } else if interface == "ElementInternals"
            && writable
            && reflect::rule("Element", name).is_some()
        {
            let set = Action::Word(name, true);
            (Some(Action::Word(name, false)), Some(set), "n")
        } else {
            (field.map(Action::Field), None, "")
        };
        let arguments = row(name, Kind::Set).map_or(arguments, |(arguments, _)| arguments);
        let mut number = |action: Option<Action>| {
            action.map_or(-1, |action| self.action(interface, name, action))
        };
        let get = number(get.or(other_get));
        let set = number(set.or(other_set).filter(|_| writable));
        let writable = u32::from(writable);
        let _ = writeln!(
            self.lines,
            "G\t{interface}\t{name}\t{get}\t{set}\t{arguments}\t{writable}"
        );
    }
    /// Follows the parents of each interface.
    fn follow(&mut self) {
        let parent = |name: &str| self.interfaces.get(name)?.1.first().copied();
        let follow = |name: &&'static str| std::iter::successors(parent(name), |one| parent(one));
        let all: Vec<Vec<_>> = self
            .interfaces
            .keys()
            .map(|n| follow(n).collect())
            .collect();
        for ((_, parents), all) in self.interfaces.values_mut().zip(all) {
            *parents = all;
        }
    }
}

/// The interfaces and their members, for the host to define. A number of -1 names one that is not
/// built. The host defines it as well, so a page sees what a browser has, and its use fails.
pub fn describe() -> String {
    TABLE.with(|table| table.lines.clone())
}
pub fn position(interface: &str) -> u32 {
    TABLE.with(|table| {
        table
            .interfaces
            .get(interface)
            .map_or(0, |(place, _)| *place)
    })
}
/// The interface with this name, if there is one.
pub fn known(interface: &str) -> Option<&'static str> {
    TABLE.with(|table| {
        table
            .interfaces
            .get_key_value(interface)
            .map(|(own, _)| *own)
    })
}
/// Whether an object of `interface` also has the members of `parent`.
pub fn inherits(interface: &str, parent: &str) -> bool {
    let parents = |table: &Table| Some(table.interfaces.get(interface)?.1.contains(&parent));
    interface == parent || TABLE.with(parents).unwrap_or_default()
}

/// Calls the API with this number.
pub fn invoke(number: usize, this: u32, arguments: &[Value]) -> Answer {
    dispatch(number, this, arguments, false)
}

#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn invoke_page(number: usize, this: u32, arguments: &[Value]) -> Answer {
    dispatch(number, this, arguments, true)
}

fn dispatch(number: usize, this: u32, arguments: &[Value], page: bool) -> Answer {
    let (interface, name, action) = TABLE
        .with(|table| table.actions.get(number).copied())
        .ok_or("no such member")?;
    let own = dom(|dom| dom.interface(this));
    // A constructor and a function of the interface object have no object of their own.
    if !name.is_empty() && this != u32::MAX && !inherits(own, interface) {
        return illegal();
    }
    let answer =
        custom::reacting(|| act(action, this, arguments, page.then_some((interface, name))));
    focus::check()?;
    answer
}
fn act(action: Action, this: u32, arguments: &[Value], api: Option<(&str, &str)>) -> Answer {
    match action {
        Action::Run(run) => run(this, arguments),
        Action::Frame(select) => dom(|d| d.frame(this)?.read(select, api)),
        Action::Reflect(rule, false) => reflect::read(this, rule),
        Action::Reflect(rule, true) => reflect::write(this, rule, &arguments[0]),
        Action::Handler(event, false) => events::handler(this, event),
        Action::Handler(event, true) => events::set_handler(this, event, &arguments[0]),
        Action::Event(interface) => events::create(interface, arguments),
        Action::Field(field) => events::field(this, field),
        Action::Style(name, false) => style::read(this, name),
        Action::Style(name, true) => style::write(this, name, arguments[0].text()),
        Action::Word(name, false) => custom::word(this, name),
        Action::Word(name, true) => custom::set_word(this, name, &arguments[0]),
    }
}

/// A member that the DOM engine of the worker reaches without the page's prototypes. `name=` is
/// what writes the attribute.
pub fn find(interface: &str, name: &str) -> Answer {
    TABLE.with(|table| {
        // Reading comes before writing.
        let (own, writes) = name.strip_suffix('=').map_or((name, 0), |own| (own, 1));
        let rows = table.actions.iter().enumerate();
        let mut rows = rows.filter(|(_, (i, n, _))| *i == interface && *n == own);
        let at = rows.nth(writes).map(|(at, _)| at);
        at.map_or_else(
            || missing(&format!("{interface}.{name}")),
            |at| Ok(at.into()),
        )
    })
}
