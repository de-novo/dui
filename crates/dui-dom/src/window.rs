//! The window, its address and its history (HTML standard, sections 7.2 and 7.4).
use super::address::{self, Address};
use super::free::Names;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{
    DOCUMENT, Dom, HISTORY, LOCAL, LOCATION, NAVIGATOR, PERFORMANCE, SCREEN, SESSION, WINDOW,
};
use super::{abort, dom, events, host, missing};

/// What runs later, in a task of its own.
pub enum Task {
    /// The target, the name and whether the event bubbles.
    Fire(u32, &'static str, bool),
    Traverse(i32),
    Moved(Move),
    Timeout(u32),
    Toggle(super::popover::Change),
    /// A step of the read with this number.
    Read(u32, u32, super::reader::Step),
}
/// What a page hears of a move in its history.
pub struct Move {
    state: Option<Value>,
    hash: Option<[String; 2]>,
}
impl Task {
    pub fn names(&self, names: &mut Names) {
        match self {
            Self::Fire(target, ..) | Self::Timeout(target) | Self::Read(target, ..) => {
                names.objects.push(*target);
            }
            Self::Moved(Move { state, hash: _ }) => {
                names.value(state.as_ref().unwrap_or(&Value::Null));
            }
            Self::Toggle(change) => {
                names.objects.push(change.id);
                names.objects.extend(change.source);
            }
            Self::Traverse(_) => {}
        }
    }
}
#[derive(Clone)]
struct Entry {
    /// Whether the page itself scrolls when it comes back.
    manual: bool,
    address: Address,
    state: Value,
    number: u64,
}
#[derive(Default)]
pub struct History {
    entries: Vec<Entry>,
    current: usize,
    /// The entry that the page heard of last.
    latest: u64,
    count: u64,
}
impl History {
    pub fn names(&self, names: &mut Names) {
        for entry in &self.entries {
            names.value(&entry.state);
        }
    }
    fn add(&mut self, address: Address, state: Value) {
        if self.entries.is_empty() {
            self.entries.push(Entry {
                address: address.clone(),
                state: Value::Null,
                number: 0,
                manual: false,
            });
        }
        self.entries.truncate(self.current + 1);
        self.count += 1;
        let manual = self.entries[self.current].manual;
        self.entries.push(Entry {
            address,
            state,
            number: self.count,
            manual,
        });
        self.current = self.entries.len() - 1;
    }
}

impl Dom {
    pub fn later(&mut self, task: Task) -> Answer<()> {
        self.after(task, 0.0)
    }
    pub fn after(&mut self, task: Task, delay: f64) -> Answer<()> {
        self.tasks.push(Some(task));
        host()?.queue(self.tasks.len() - 1, delay);
        Ok(())
    }
    pub fn frames(&self, document: u32) -> impl Iterator<Item = u32> + '_ {
        self.elements_below(document)
            .filter(|id| self.is(*id, "iframe") || self.is(*id, "frame"))
    }
    /// The entry that the page is at. The first one comes with the page.
    fn entry(&mut self) -> &mut Entry {
        if self.history.entries.is_empty() {
            let address = self.address.clone();
            self.history.entries.push(Entry {
                address,
                state: Value::Null,
                number: 0,
                manual: false,
            });
        }
        let at = self.history.current.min(self.history.entries.len() - 1);
        &mut self.history.entries[at]
    }
    /// Goes to the current entry of the history and says what the page hears of it.
    fn arrive(&mut self) -> Move {
        let old = self.address.clone();
        let entry = self.entry().clone();
        self.address = entry.address.clone();
        let changed = std::mem::replace(&mut self.history.latest, entry.number) != entry.number;
        let hash = old.part("hash") != entry.address.part("hash");
        Move {
            state: changed.then_some(entry.state),
            hash: hash.then(|| [old.href().to_owned(), entry.address.href().to_owned()]),
        }
    }
}
fn tell(moved: Move) -> Answer<()> {
    if let Some(state) = moved.state {
        events::fire(
            WINDOW,
            "PopStateEvent",
            "popstate",
            false,
            false,
            &[("state", state)],
        )?;
    }
    if let Some([old, new]) = moved.hash {
        let fields = [("oldURL", old.into()), ("newURL", new.into())];
        events::fire(
            WINDOW,
            "HashChangeEvent",
            "hashchange",
            false,
            false,
            &fields,
        )?;
    }
    Ok(())
}
/// Runs a task that the host queued.
pub fn run(number: usize) -> Answer {
    let task = dom(|dom| dom.tasks.get_mut(number).and_then(Option::take));
    match task {
        Some(Task::Fire(target, name, bubbles)) => {
            events::fire(target, "Event", name, bubbles, false, &[])?;
        }
        Some(Task::Traverse(delta)) => {
            let moved = dom(|dom| {
                dom.entry();
                let at = dom.history.current as i64 + i64::from(delta);
                let at = usize::try_from(at)
                    .ok()
                    .filter(|at| *at < dom.history.entries.len())?;
                dom.history.current = at;
                Some(dom.arrive())
            });
            moved.map_or(Ok(()), tell)?;
        }
        Some(Task::Moved(moved)) => tell(moved)?,
        Some(Task::Timeout(signal)) => abort::time_out(signal)?,
        Some(Task::Read(reader, count, step)) => super::reader::run(reader, count, step)?,
        Some(Task::Toggle(change)) => {
            change.tell("toggle")?;
        }
        None => {}
    }
    Ok(Value::Undefined)
}

fn go(delta: f64) -> Answer {
    let host = host()?;
    if delta == 0.0 {
        host.reload()
    } else {
        host.traverse(delta as i32)
    }
    .map(|()| Value::Undefined)
}
pub fn traverse(delta: i32) -> Answer {
    dom(|dom| dom.later(Task::Traverse(delta))).map(|()| Value::Undefined)
}
pub fn entry() -> f64 {
    dom(|dom| dom.entry().number as f64)
}
fn save(a: &[Value], push: bool) -> Answer {
    let (own, base) = dom(|dom| (dom.address.clone(), dom.base(DOCUMENT)));
    let text = a[2].text();
    let new = if text.is_empty() {
        own.clone()
    } else {
        let wrong = || format!("SecurityError: The history cannot show the address '{text}'.");
        let new = Address::parse(text, &base).map_err(|_| wrong())?;
        let same = |names: &[&str]| names.iter().all(|name| new.part(name) == own.part(name));
        let web = new.part("protocol").starts_with("http");
        if !same(&["protocol", "username", "password", "host"])
            || !(web
                || same(&["pathname"]) && (new.part("protocol") == "file:" || same(&["search"])))
        {
            return Err(wrong());
        }
        new
    };
    dom(|dom| {
        dom.entry();
        if push {
            // A move that waits belongs to the entries that go away.
            for task in &mut dom.tasks {
                task.take_if(|task| matches!(task, Task::Traverse(_)));
            }
            dom.history.add(new.clone(), a[0].clone());
        } else {
            let entry = dom.entry();
            (entry.address, entry.state) = (new.clone(), a[0].clone());
        }
        dom.history.latest = dom.entry().number;
        dom.address = new;
        dom.version += 1;
    });
    Ok(Value::Undefined)
}

/// Goes to an address. Only a move inside the document can happen here.
pub fn navigate(address: &str, replace: bool) -> Answer {
    move_to(Address::parse(address, "")?, replace).map(|()| Value::Undefined)
}
fn move_to(new: Address, replace: bool) -> Answer<()> {
    let own = dom(|dom| dom.address.clone());
    let page = |address: &Address| {
        let href = address.href();
        href.split_once('#')
            .map_or(href, |(page, _)| page)
            .to_owned()
    };
    if page(&new) != page(&own) {
        if new.part("protocol") == "javascript:" {
            return missing("address with a script");
        }
        host()?.not_implemented("navigation to another Document");
        return Ok(());
    }
    if new.href() == own.href() {
        return Ok(());
    }
    dom(|dom| {
        dom.entry();
        dom.history.add(new, Value::Null);
        if replace {
            let at = dom.history.current - 1;
            dom.history.entries.remove(at);
            dom.history.current = at;
        }
        let moved = dom.arrive();
        dom.version += 1;
        dom.later(Task::Moved(moved))
    })
}
fn go_to(text: &str, replace: bool, error: &str) -> Answer {
    let base = dom(|dom| dom.base(DOCUMENT));
    let new = Address::parse(text, &base);
    let new = new.map_err(|_| format!("{error}: '{text}' is not a valid URL."))?;
    host()?
        .leave(new.href(), replace)
        .map(|()| Value::Undefined)
}
/// What a click on a link does.
pub fn follow(link: u32) -> Answer<()> {
    let (href, base, target) = dom(|dom| {
        let own = |name| dom.attribute(link, name).ok().flatten().map(str::to_owned);
        (
            own("href").or(own("xlink:href")),
            dom.base(link),
            own("target"),
        )
    });
    let Ok(new) = Address::parse(&href.unwrap_or_default(), &base) else {
        return Ok(());
    };
    let target = target.unwrap_or_default().to_ascii_lowercase();
    if !["", "_self", "_top", "_parent"].contains(&target.as_str()) {
        host()?.not_implemented("navigation to another Document");
        return Ok(());
    }
    move_to(new, false)
}

fn part(name: &str) -> Answer {
    dom(|dom| Ok(dom.address.part(name).into()))
}
fn set_part(name: &str, a: &[Value]) -> Answer {
    let own = dom(|dom| dom.address.href().to_owned());
    let new = host()?.address(&own, "", Some((name, a[0].text())));
    new.map_or(Ok(()), |parts| {
        host()?.leave(Address::of(parts).href(), false)
    })?;
    Ok(Value::Undefined)
}

/// The address of a link. Its parts are empty if it is no address.
fn link(this: u32) -> Answer<Option<Address>> {
    let (href, base) = dom(|dom| {
        Ok::<_, String>((
            dom.attribute(this, "href")?.map(str::to_owned),
            dom.base(this),
        ))
    })?;
    Ok(href.and_then(|href| Address::parse(&href, &base).ok()))
}
fn link_part(this: u32, name: &str) -> Answer {
    let own = link(this)?;
    let other = if name == "protocol" { ":" } else { "" };
    Ok(own.map_or(other.into(), |own| own.part(name).into()))
}
fn set_link_part(this: u32, name: &str, a: &[Value]) -> Answer {
    if let Some(own) = link(this)?
        && let Some(parts) = host()?.address(own.href(), "", Some((name, a[0].text())))
    {
        let new = Address::of(parts).href().to_owned();
        dom(|dom| dom.set_attribute(this, "href", new))?;
    }
    Ok(Value::Undefined)
}
fn link_href(this: u32) -> Answer {
    let (href, base) = dom(|dom| {
        Ok::<_, String>((
            dom.attribute(this, "href")?.map(str::to_owned),
            dom.base(this),
        ))
    })?;
    let href = href.unwrap_or_default();
    Ok(address::resolve(&href, &base)?.unwrap_or(href).into())
}
fn size(read: fn(&Dom) -> f64) -> Answer {
    dom(|dom| Ok(read(dom).into()))
}
fn own(id: u32) -> Answer {
    Ok(Value::Object(id))
}

const LINKS: &str = "HTMLAnchorElement|HTMLAreaElement";
macro_rules! parts {
    ($($name:literal)*) => { &[$(
        Member("Location", $name, "", Get, |_, _| part($name)),
        Member("Location", $name, "s", Set, |_, a| set_part($name, a)),
        Member(LINKS, $name, "", Get, |this, _| link_part(this, $name)),
        Member(LINKS, $name, "s", Set, |this, a| set_link_part(this, $name, a)),
    )*] };
}
pub const PARTS: &[Member] =
    parts!("protocol" "username" "password" "host" "hostname" "port" "pathname" "search" "hash");

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("HTMLIFrameElement", "contentWindow", "", Get, |this, _| dom(|dom| Ok(dom.frame(this)?.map(|frame| frame.window).into()))),
    Member("HTMLIFrameElement", "contentDocument", "", Get, |this, _| dom(|dom| Ok(dom.frame(this)?.map(|frame| frame.document).into()))),
    Member("Window", "document", "", Get, super::frames::document),
    Member("Window", "window", "", Get, |this, _| own(this)),
    Member("Window", "self", "", Get, |this, _| own(this)),
    Member("Window", "frames", "", Get, |this, _| own(this)),
    Member("Window", "parent", "", Get, super::frames::parent),
    Member("Window", "top", "", Get, |_, _| own(WINDOW)),
    Member("Window", "frameElement", "", Get, |this, _| dom(|dom| Ok(dom.views.get(&this).map(|frame| frame.element).into()))),
    Member("Window", "length", "", Get, super::frames::length),
    Member("Window|Document", "location", "", Get, |this, _| Ok((this <= DOCUMENT).then_some(LOCATION).into())),
    Member("Window|Document", "location", "s", Set, |_, a| go_to(a[0].text(), false, "SyntaxError")),
    Member("Window", "history", "", Get, |_, _| own(HISTORY)),
    Member("Window", "sessionStorage", "", Get, |_, _| own(SESSION)),
    Member("Window", "localStorage", "", Get, |_, _| own(LOCAL)),
    Member("Window", "performance", "", Get, |_, _| own(PERFORMANCE)),
    Member("Window", "navigator", "", Get, |_, _| own(NAVIGATOR)),
    Member("Window", "screen", "", Get, |_, _| own(SCREEN)),
    // A browser closes only a window that a script opened.
    Member("Window", "close", "", Call, |_, _| Ok(Value::Undefined)),
    Member("Window", "event", "", Get, |_, _| dom(|dom| Ok(dom.event.map_or(Value::Undefined, Value::Object)))),
    Member("Window", "origin", "", Get, |_, _| part("origin")),
    Member("Window", "name", "", Get, |_, _| dom(|dom| Ok(dom.name.as_str().into()))),
    Member("Window", "name", "s", Set, |_, a| dom(|dom| { dom.name = a[0].text().to_owned(); Ok(Value::Undefined) })),
    Member("Window", "innerWidth", "", Get, |_, _| size(|dom| dom.width)),
    Member("Window", "innerHeight", "", Get, |_, _| size(|dom| dom.height)),
    Member("Window", "outerWidth", "", Get, |_, _| size(|dom| dom.width)),
    Member("Window", "outerHeight", "", Get, |_, _| size(|dom| dom.height)),
    Member("Window", "devicePixelRatio", "", Get, |_, _| Ok(1.0.into())),
    Member("Window", "scrollX", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "scrollY", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "pageXOffset", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "pageYOffset", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "screenX", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "screenY", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "screenLeft", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "screenTop", "", Get, |_, _| Ok(0.0.into())),
    Member("Window", "status", "", Get, |_, _| Ok("".into())),
    Member("Screen", "width", "", Get, |_, _| size(|dom| dom.width)),
    Member("Screen", "availWidth", "", Get, |_, _| size(|dom| dom.width)),
    Member("Screen", "height", "", Get, |_, _| size(|dom| dom.height)),
    Member("Screen", "availHeight", "", Get, |_, _| size(|dom| dom.height)),
    Member("Screen", "colorDepth", "", Get, |_, _| Ok(24.0.into())),
    Member("Screen", "pixelDepth", "", Get, |_, _| Ok(24.0.into())),
    Member("Navigator", "appCodeName", "", Get, |_, _| Ok("Mozilla".into())),
    Member("Navigator", "appName", "", Get, |_, _| Ok("Netscape".into())),
    Member("Navigator", "appVersion", "", Get, |_, _| Ok("5.0".into())),
    Member("Navigator", "cookieEnabled", "", Get, |_, _| Ok(true.into())),
    Member("Navigator", "onLine", "", Get, |_, _| Ok(true.into())),
    Member("Navigator", "language", "", Get, |_, _| Ok("en-US".into())),
    Member("Navigator", "platform", "", Get, |_, _| Ok("".into())),
    Member("Navigator", "vendorSub", "", Get, |_, _| Ok("".into())),
    Member("Navigator", "product", "", Get, |_, _| Ok("Gecko".into())),
    Member("Navigator", "productSub", "", Get, |_, _| Ok("20030107".into())),
    Member("Navigator", "userAgent", "", Get, |_, _| Ok("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko)".into())),
    Member("Navigator", "vendor", "", Get, |_, _| Ok("Apple Computer, Inc.".into())),
    Member("Performance", "now", "", Call, |_, _| Ok(host()?.now().into())),
    Member("Location", "href", "", Get, |_, _| part("href")),
    Member("Location", "href", "s", Set, |_, a| go_to(a[0].text(), false, "TypeError")),
    Member("Location", "origin", "", Get, |_, _| part("origin")),
    Member("Location", "toString", "", Call, |_, _| part("href")),
    Member("Location", "assign", "s", Call, |_, a| go_to(a[0].text(), false, "SyntaxError")),
    Member("Location", "replace", "s", Call, |_, a| go_to(a[0].text(), true, "SyntaxError")),
    Member("Location", "reload", "", Call, |_, _| go(0.0)),
    Member("History", "length", "", Get, |_, _| dom(|dom| { dom.entry(); Ok(dom.history.entries.len().into()) })),
    Member("History", "state", "", Get, |_, _| dom(|dom| Ok(dom.entry().state.clone()))),
    Member("History", "scrollRestoration", "", Get, |_, _| dom(|dom| Ok(if dom.entry().manual { "manual" } else { "auto" }.into()))),
    Member("History", "scrollRestoration", "s", Set, |_, a| dom(|dom| {
        let word = a[0].text();
        if word == "auto" || word == "manual" { dom.entry().manual = word == "manual"; }
        Ok(Value::Undefined)
    })),
    Member("History", "back", "", Call, |_, _| go(-1.0)),
    Member("History", "forward", "", Call, |_, _| go(1.0)),
    Member("History", "go", "I", Call, |_, a| go(a[0].number())),
    Member("History", "pushState", "*sN", Call, |_, a| save(a, true)),
    Member("History", "replaceState", "*sN", Call, |_, a| save(a, false)),
    Member(LINKS, "href", "", Get, |this, _| link_href(this)),
    Member(LINKS, "href", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "href", a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member(LINKS, "toString", "", Call, |this, _| link_href(this)),
    Member(LINKS, "origin", "", Get, |this, _| link_part(this, "origin")),
    Member("HTMLAnchorElement", "text", "", Get, |this, _| dom(|dom| Ok(dom.text_of(this).into()))),
    Member("HTMLBaseElement", "href", "", Get, |this, _| {
        let (own, page) = dom(|dom| Ok::<_, String>((dom.attribute(this, "href")?.map(str::to_owned), dom.address.href().to_owned())))?;
        let own = own.unwrap_or_default();
        Ok(address::resolve(&own, &page)?.unwrap_or(own).into())
    }),
    Member("HTMLBaseElement", "href", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "href", a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member("HTMLFormElement", "action", "", Get, |this, _| {
        let (own, base, page) = dom(|dom| Ok::<_, String>((dom.attribute(this, "action")?.map(str::to_owned), dom.base(this), dom.address.href().to_owned())))?;
        let own = own.unwrap_or_default();
        Ok(if own.is_empty() { page } else { address::resolve(&own, &base)?.unwrap_or(own) }.into())
    }),
    Member("HTMLFormElement", "action", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "action", a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member("HTMLScriptElement|HTMLTitleElement", "text", "", Get, |this, _| dom(|dom| Ok(dom.own_text(this).into()))),
    Member("HTMLScriptElement", "async", "", Get, |this, _| dom(|dom| Ok(dom.has(this, "async").into()))),
    Member("HTMLScriptElement", "async", "b", Set, |this, a| dom(|dom| {
        if a[0].is_true() { dom.set_attribute(this, "async", String::new())?; } else { dom.remove_attribute(this, "async")?; }
        Ok(Value::Undefined)
    })),
];
