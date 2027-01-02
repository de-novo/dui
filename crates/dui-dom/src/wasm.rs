//! The WebAssembly form of the document. The JavaScript side is `adapters/rust-dom`.
use crate::dom;
use crate::value::{Answer, Host, Value};
use crate::{abort, events, focus, fonts, lists, media, members, observers, window};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The most arguments of one call. A list goes in one of them.
const SLOTS: usize = 256;
const NOTHING: u32 = u32::MAX;
/// The room for texts that stays between two calls. `objects.mts` has it too.
const LARGE: usize = 1 << 16;

// Each function finds its values in the slots, and answers in slot 0.
#[link(wasm_import_module = "host")]
unsafe extern "C" {
    /// `this` is a handle, or `NOTHING`.
    fn call(function: u32, this: u32, count: usize);
    fn construct(class: u32);
    fn compile_handler();
    fn promise();
    /// Slot 0 has the name.
    fn property(object: u32, kind: u32);
    /// Slot 0 has the names with a space between them. The answer is a number with two bits for
    /// each: whether it is given, and whether it says yes.
    fn flags(object: u32);
    fn report();
    fn microtask(own: bool);
    /// Slot 0 has the address.
    fn leave(replace: bool);
    fn reload();
    fn traverse(delta: i32);
    fn now() -> f64;
    fn date() -> f64;
    fn scroll(axis: u32) -> f64;
    fn activate(element: u32, event: u32);
    fn matches_pattern() -> bool;
    /// Slot 0 has the bytes.
    fn buffer();
    /// Slot 0 has the encoding. The host reads the bytes only during this call.
    fn decode(bytes: *const u8, len: usize);
    fn used_size(element: u32, border_box: bool);
    fn supports(element: u32);
    /// Slot 0 has the address, slot 1 its base and slots 2 and 3 a part and its new text.
    fn address();
    fn queue(task: usize, delay: f64);
    fn throw();
    fn not_implemented();
    fn lose_focus();
    /// Frees what nobody uses, soon and outside of any call.
    fn collect();
    /// There is no more memory. Does not come back.
    fn full();
}

/// Counts the bytes that the document uses. The memory of WebAssembly only grows, so its size
/// would also count what was given back.
struct Counting;
static USED: AtomicUsize = AtomicUsize::new(0);
/// A document that uses less frees nothing between two checkpoints of the worker. The first screens
/// of the pinned apps stay below. What waits for a collection fills memory that WebAssembly never
/// gives back.
const COLLECT: usize = 8 << 20;
/// Above it the document asks for a collection. That depends only on what the page does, so two
/// runs collect at the same moments.
static LIMIT: AtomicUsize = AtomicUsize::new(COLLECT);
#[global_allocator]
static MEMORY: Counting = Counting;

impl Counting {
    /// Without memory the document would stop in the middle of a change and the page go on.
    fn checked(place: *mut u8, size: usize) -> *mut u8 {
        if place.is_null() {
            unsafe { full() }
        }
        USED.fetch_add(size, Relaxed);
        place
    }
}
// SAFETY: every call goes to the allocator of the system as it is.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::checked(unsafe { System.alloc(layout) }, layout.size())
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::checked(unsafe { System.alloc_zeroed(layout) }, layout.size())
    }
    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(place, layout) }
    }
    unsafe fn realloc(&self, place: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let place = Self::checked(unsafe { System.realloc(place, layout, size) }, size);
        USED.fetch_sub(layout.size(), Relaxed);
        place
    }
}
/// The bytes that the document uses now. V8 does not know them.
#[unsafe(no_mangle)]
extern "C" fn used() -> usize {
    USED.load(Relaxed)
}

struct Page {
    slots: Vec<[u32; 3]>,
    numbers: Vec<f64>,
    /// Texts and lists from the host.
    units: Vec<u16>,
    /// Texts and lists for the host.
    out: Vec<u16>,
}
thread_local! {
    static PAGE: RefCell<Page> = const { RefCell::new(Page { slots: Vec::new(), numbers: Vec::new(), units: Vec::new(), out: Vec::new() }) };
}

const UNDEFINED: u32 = 0;
const NULL: u32 = 1;
const BOOLEAN: u32 = 2;
const NUMBER: u32 = 3;
const TEXT: u32 = 4;
/// An object of this DOM: its handle and its interface.
const OBJECT: u32 = 5;
/// A JavaScript value that the host keeps.
const HELD: u32 = 6;
const FAILED: u32 = 7;
/// Handles with their interfaces, each as two units.
const OBJECTS: u32 = 8;
/// Texts, each after its length as two units.
const TEXTS: u32 = 9;
/// Bytes, two in each unit, with their number.
const BYTES: u32 = 10;
/// A text of ASCII only, with two characters in each unit.
const ASCII: u32 = 11;

fn double(units: &[u16]) -> usize {
    usize::from(units[0]) | usize::from(units[1]) << 16
}
fn read(slot: usize) -> Answer {
    let text = |units: &[u16]| {
        String::from_utf16(units)
            .map_err(|_| "the Rust DOM has no text with a lone surrogate".to_owned())
    };
    PAGE.with_borrow(|page| {
        let [tag, a, b] = page.slots[slot];
        let units = || &page.units[a as usize..];
        Ok(match tag {
            UNDEFINED => Value::Undefined,
            NULL => Value::Null,
            BOOLEAN => Value::Bool(a != 0),
            NUMBER => Value::Number(page.numbers[slot]),
            TEXT => Value::Text(text(&units()[..b as usize])?),
            OBJECT => Value::Object(a),
            FAILED => return Err(text(&units()[..b as usize])?),
            OBJECTS => {
                let ids = units().chunks(2).take(b as usize);
                Value::Objects(ids.map(|id| double(id) as u32).collect())
            }
            TEXTS => {
                let mut rest = units();
                let mut all = Vec::new();
                for _ in 0..b {
                    let (own, after) = rest[2..].split_at(double(rest));
                    all.push(text(own)?);
                    rest = after;
                }
                Value::Texts(all)
            }
            BYTES => {
                let all = units()[..(b as usize).div_ceil(2)].iter();
                let mut all: Vec<u8> = all.flat_map(|unit| unit.to_le_bytes()).collect();
                all.truncate(b as usize);
                Value::Bytes(all.into())
            }
            _ => Value::Held(a),
        })
    })
}
impl Page {
    /// The room of a large text goes back once the other side has read it. The host counts on
    /// that before each call.
    fn clear(&mut self) {
        self.out.clear();
        self.out.shrink_to(LARGE);
        if self.units.len() > LARGE {
            self.units = vec![0; LARGE];
        }
    }
}
/// Writes a text as UTF-16. Most texts are plain ASCII, where each byte is one unit.
fn widen(text: &str, out: &mut Vec<u16>) {
    if text.is_ascii() {
        out.extend(text.bytes().map(u16::from));
    } else {
        out.extend(text.encode_utf16());
    }
}
/// Writes bytes as they are, two in each unit.
fn pack(bytes: &[u8], out: &mut Vec<u16>) {
    let start = out.len();
    let units = bytes.len().div_ceil(2);
    out.reserve_exact(if units > LARGE { units } else { 0 });
    out.resize(start + units, 0);
    // SAFETY: each unit is two bytes, and all values of a byte are allowed.
    let (_, room, _) = unsafe { out[start..].align_to_mut::<u8>() };
    room[..bytes.len()].copy_from_slice(bytes);
}
/// Gives values to the host. It reads them before it calls again.
fn write(values: &[Answer]) {
    // An interface needs the document, which is free now.
    let interface = |id: &u32| crate::interface_of(*id);
    PAGE.with_borrow_mut(|page| {
        page.clear();
        for (slot, value) in values.iter().enumerate() {
            let start = page.out.len() as u32;
            let mut text = |tag, text: &str| {
                if tag == TEXT && text.is_ascii() {
                    pack(text.as_bytes(), &mut page.out);
                    return [ASCII, start, text.len() as u32];
                }
                page.out
                    .reserve_exact(if text.len() > LARGE { text.len() } else { 0 });
                widen(text, &mut page.out);
                [tag, start, page.out.len() as u32 - start]
            };
            page.slots[slot] = match value {
                Ok(Value::Undefined) => [UNDEFINED, 0, 0],
                Ok(Value::Null) => [NULL, 0, 0],
                Ok(Value::Bool(value)) => [BOOLEAN, u32::from(*value), 0],
                Ok(Value::Number(value)) => {
                    page.numbers[slot] = *value;
                    [NUMBER, 0, 0]
                }
                Ok(Value::Text(value)) => text(TEXT, value),
                Ok(Value::Object(id)) => [OBJECT, *id, interface(id)],
                Ok(Value::Held(id)) => [HELD, *id, 0],
                Ok(Value::Objects(ids)) => {
                    for number in ids.iter().flat_map(|id| [*id, interface(id)]) {
                        page.out.extend([number as u16, (number >> 16) as u16]);
                    }
                    [OBJECTS, start, ids.len() as u32]
                }
                Ok(Value::Texts(texts)) => {
                    for text in texts {
                        let start = page.out.len();
                        page.out.extend([0, 0]);
                        widen(text, &mut page.out);
                        let length = page.out.len() - start - 2;
                        page.out[start] = length as u16;
                        page.out[start + 1] = (length >> 16) as u16;
                    }
                    [TEXTS, start, texts.len() as u32]
                }
                Ok(Value::Bytes(all)) => {
                    pack(all, &mut page.out);
                    [BYTES, start, all.len() as u32]
                }
                Err(message) => text(FAILED, message),
            };
        }
    });
}
fn give(values: &[Value]) {
    let values: Vec<_> = values.iter().cloned().map(Ok).collect();
    write(&values);
}

struct JavaScript;
impl Host for JavaScript {
    fn compile_handler(&self, source: &str) -> Answer {
        give(&[source.into()]);
        unsafe { compile_handler() }
        read(0)
    }
    fn call(&self, function: u32, this: Value, arguments: &[Value]) -> Answer {
        give(arguments);
        unsafe { call(function, this.object().unwrap_or(NOTHING), arguments.len()) }
        read(0)
    }
    fn construct(&self, class: u32) -> Answer {
        unsafe { construct(class) }
        read(0)
    }
    fn promise(&self) -> Answer {
        unsafe { promise() }
        read(0)
    }
    fn property(&self, object: u32, name: &str, kind: char) -> Answer {
        give(&[name.into()]);
        unsafe { property(object, u32::from(kind)) }
        read(0)
    }
    fn flags(&self, object: u32, names: &[&str]) -> Answer<Vec<Option<bool>>> {
        give(&[names.join(" ").into()]);
        unsafe { flags(object) }
        let all = read(0)?.number() as u32;
        let bits = (0..names.len()).map(|at| all >> (at * 2));
        Ok(bits
            .map(|two| (two & 1 == 1).then_some(two & 2 == 2))
            .collect())
    }
    fn report(&self) {
        unsafe { report() }
    }
    fn microtask(&self, own: bool) {
        unsafe { microtask(own) }
    }
    fn leave(&self, address: &str, replace: bool) -> Answer<()> {
        give(&[address.into()]);
        unsafe { leave(replace) }
        read(0).map(drop)
    }
    fn reload(&self) -> Answer<()> {
        unsafe { reload() }
        read(0).map(drop)
    }
    fn traverse(&self, delta: i32) -> Answer<()> {
        unsafe { traverse(delta) }
        read(0).map(drop)
    }
    fn now(&self) -> f64 {
        unsafe { now() }
    }
    fn date(&self) -> f64 {
        unsafe { date() }
    }
    fn scroll(&self, axis: u32) -> f64 {
        unsafe { scroll(axis) }
    }
    fn activate(&self, element: u32, event: u32) -> Answer<()> {
        unsafe { activate(element, event) }
        read(0).map(drop)
    }
    fn matches_pattern(&self, pattern: &str, text: &str) -> bool {
        give(&[pattern.into(), text.into()]);
        unsafe { matches_pattern() }
    }
    fn buffer(&self, bytes: Rc<[u8]>) -> Answer {
        give(&[Value::Bytes(bytes)]);
        unsafe { buffer() }
        read(0)
    }
    fn decode(&self, bytes: &[u8], label: &str) -> Answer<Option<Value>> {
        give(&[label.into()]);
        // SAFETY: the host decodes synchronously and never retains or mutates this slice.
        unsafe { decode(bytes.as_ptr(), bytes.len()) }
        match read(0)? {
            Value::Undefined => Ok(None),
            text @ Value::Text(_) => Ok(Some(text)),
            _ => crate::missing("decoded file text"),
        }
    }
    fn used_size(&self, element: u32, name: &str, border_box: bool) -> Answer<Option<f64>> {
        give(&[name.into()]);
        unsafe { used_size(element, border_box) }
        match read(0)? {
            Value::Number(value) => Ok(Some(value)),
            Value::Undefined => Ok(None),
            _ => crate::missing("a measured box dimension"),
        }
    }
    fn supports(&self, element: u32, attribute: &str, keyword: &str) -> Answer {
        give(&[attribute.into(), keyword.into()]);
        unsafe { supports(element) }
        read(0)
    }
    fn address(&self, text: &str, base: &str, change: Option<(&str, &str)>) -> Option<Vec<String>> {
        let (name, new) = change.unwrap_or_default();
        give(&[text.into(), base.into(), name.into(), new.into()]);
        unsafe { address() }
        if let Ok(Value::Texts(parts)) = read(0) {
            Some(parts)
        } else {
            None
        }
    }
    fn queue(&self, task: usize, delay: f64) {
        unsafe { queue(task, delay) }
    }
    fn throw(&self, value: &Value) {
        give(std::slice::from_ref(value));
        unsafe { throw() }
    }
    fn lose_focus(&self) {
        unsafe { lose_focus() }
    }
    fn not_implemented(&self, what: &str) {
        give(&[what.into()]);
        unsafe { not_implemented() }
    }
}

#[unsafe(no_mangle)]
extern "C" fn setup() {
    PAGE.set(Page {
        slots: vec![[0; 3]; SLOTS],
        numbers: vec![0.0; SLOTS],
        units: vec![0; LARGE],
        out: Vec::new(),
    });
    crate::use_host(&JavaScript);
}
#[unsafe(no_mangle)]
extern "C" fn slots() -> *const u32 {
    PAGE.with_borrow(|page| page.slots.as_ptr().cast())
}
#[unsafe(no_mangle)]
extern "C" fn numbers() -> *const f64 {
    PAGE.with_borrow(|page| page.numbers.as_ptr())
}
/// The place for texts of the host, with room for this many units. What it has stays.
#[unsafe(no_mangle)]
extern "C" fn units(count: usize) -> *const u16 {
    PAGE.with_borrow_mut(|page| {
        if page.units.len() < count {
            page.units.reserve_exact(count - page.units.len());
            page.units.resize(count, 0);
        }
        page.units.as_ptr()
    })
}
#[unsafe(no_mangle)]
extern "C" fn out() -> *const u16 {
    PAGE.with_borrow(|page| page.out.as_ptr())
}

fn answer(value: Answer) {
    let there = crate::free::check();
    write(&[there.and(value)]);
    if USED.load(Relaxed) > LIMIT.load(Relaxed) {
        // Asks once. `end` gives the next limit.
        LIMIT.store(usize::MAX, Relaxed);
        unsafe { collect() }
    }
}
/// Numbers for the host, each as two units. Answers how many.
fn numbers_out(all: &[u32]) -> usize {
    PAGE.with_borrow_mut(|page| {
        page.clear();
        for number in all {
            page.out.extend([*number as u16, (number >> 16) as u16]);
        }
    });
    all.len()
}
fn objects() -> Vec<u32> {
    match read(0) {
        Ok(Value::Objects(all)) => all,
        _ => Vec::new(),
    }
}
/// Slot 0 has what the page saw. See `Dom::part`.
#[unsafe(no_mangle)]
extern "C" fn part() -> usize {
    numbers_out(&crate::free::part(&objects()))
}
/// Slot 0 has what the page holds. See `Dom::end`.
#[unsafe(no_mangle)]
extern "C" fn end() -> usize {
    let ended = crate::free::end(&objects());
    LIMIT.store(COLLECT.max(USED.load(Relaxed) / 2 * 3), Relaxed);
    numbers_out(&ended)
}
fn text(slot: usize) -> Answer<String> {
    match read(slot)? {
        Value::Text(text) => Ok(text),
        _ => Err("a text expected".into()),
    }
}
/// The interfaces and members, for the host to define. See `members::describe`.
#[unsafe(no_mangle)]
extern "C" fn describe() {
    answer(Ok(members::describe().into()));
}
#[unsafe(no_mangle)]
extern "C" fn interface(id: u32) -> u32 {
    crate::interface_of(id)
}
/// Slot 0 has the document and slot 1 its address.
#[unsafe(no_mangle)]
extern "C" fn open(width: f64, height: f64) {
    let open = || crate::open(&text(0)?, &text(1)?, width, height);
    answer(open());
}
#[unsafe(no_mangle)]
extern "C" fn open_worker() {
    answer(crate::open_worker());
}
/// One call of the page. `this` is a handle, or `NOTHING` for a constructor.
#[unsafe(no_mangle)]
extern "C" fn invoke(member: usize, this: u32, count: usize) {
    let arguments: Answer<Vec<_>> = (0..count.min(SLOTS)).map(read).collect();
    answer(arguments.and_then(|arguments| members::invoke_page(member, this, &arguments)));
}
/// The number of a member, which slots 0 and 1 name.
#[unsafe(no_mangle)]
extern "C" fn find() {
    let find = || members::find(&text(0)?, &text(1)?);
    answer(find());
}
/// The bytes of a `Blob`.
#[unsafe(no_mangle)]
extern "C" fn bytes(id: u32) {
    answer(crate::blob::bytes(id));
}
#[unsafe(no_mangle)]
extern "C" fn place(id: u32) {
    answer(crate::place(id));
}
/// What the host asks of its own objects cannot be wrong for the page. Such an error is ours, and
/// without the name of an exception it ends the run.
fn own(value: Answer) -> Answer {
    value.map_err(|error| match error.strip_prefix("TypeError: ") {
        Some(error) => format!("indexes or names of an object: {error}"),
        None => error,
    })
}
#[unsafe(no_mangle)]
extern "C" fn length(id: u32) {
    answer(own(lists::length(id).map(Value::from)));
}
#[unsafe(no_mangle)]
extern "C" fn at(id: u32, index: usize) {
    answer(own(lists::at(id, index)));
}
/// All objects of a list, for a walk through it.
#[unsafe(no_mangle)]
extern "C" fn items(id: u32) {
    answer(own(lists::items(id)));
}
/// The names and values of all attributes of an element.
#[unsafe(no_mangle)]
extern "C" fn attributes(id: u32) {
    answer(dom(|dom| {
        let all = dom.element(id)?.attributes.iter();
        let texts = all.flat_map(|own| [own.name.clone(), own.value.clone()]);
        Ok(Value::Texts(texts.collect()))
    }));
}
/// Two equal answers say that no list changed in between.
#[unsafe(no_mangle)]
extern "C" fn version() -> f64 {
    crate::dom(|dom| dom.version as f64)
}
/// Slot 0 has the name of a property that is no member.
#[unsafe(no_mangle)]
extern "C" fn named(id: u32) {
    answer(own(text(0).and_then(|name| lists::named(id, &name))));
}
#[unsafe(no_mangle)]
extern "C" fn names(id: u32) {
    answer(own(lists::names(id)));
}
/// Slot 0 has the name and slot 1 the new value.
#[unsafe(no_mangle)]
extern "C" fn put(id: u32) {
    let put = || lists::put(id, &text(0)?, &text(1)?);
    answer(put().map(Value::from));
}
#[unsafe(no_mangle)]
extern "C" fn delete(id: u32) {
    answer(
        text(0)
            .and_then(|name| lists::delete(id, &name))
            .map(Value::from),
    );
}
#[unsafe(no_mangle)]
extern "C" fn notify(own: bool) {
    answer(observers::notify(own).map(|()| Value::Undefined));
}
#[unsafe(no_mangle)]
extern "C" fn own_observer(id: u32) {
    answer(observers::own(id));
}
/// Slot 0 has the names of the attributes, or nothing. See `observers::watch`.
#[unsafe(no_mangle)]
extern "C" fn watch(id: u32, target: u32, flags: u32) {
    answer(read(0).and_then(|names| observers::watch(id, target, flags, &names)));
}
thread_local! {
    static HEARD: RefCell<std::vec::IntoIter<[Value; 7]>> = RefCell::default();
}
/// How many records `heard` gives, one after the other. See `observers::heard`.
#[unsafe(no_mangle)]
extern "C" fn hear(id: u32) -> usize {
    let all = observers::heard(id).unwrap_or_default();
    let count = all.len();
    HEARD.set(all.into_iter());
    count
}
#[unsafe(no_mangle)]
extern "C" fn heard() {
    if let Some(record) = HEARD.with_borrow_mut(Iterator::next) {
        give(&record);
    }
}
/// Slot 0 has a function that runs when the signal aborts, before the page hears of it.
#[unsafe(no_mangle)]
extern "C" fn on_abort(signal: u32) {
    answer(read(0).and_then(|run| abort::then(signal, &run)));
}
/// Slot 0 has the reason.
#[unsafe(no_mangle)]
extern "C" fn abort(signal: u32) {
    let abort = || abort::abort(signal, read(0)?);
    answer(abort().map(|()| Value::Undefined));
}
/// A signal without a controller.
#[unsafe(no_mangle)]
extern "C" fn new_signal() {
    answer(Ok(abort::new()));
}
/// Slot 0 has an address.
#[unsafe(no_mangle)]
extern "C" fn navigate(replace: bool) {
    answer(text(0).and_then(|address| window::navigate(&address, replace)));
}
#[unsafe(no_mangle)]
extern "C" fn go_by(delta: i32) {
    answer(window::traverse(delta));
}
/// The number of the entry of the history that the page is at.
#[unsafe(no_mangle)]
extern "C" fn entry() {
    answer(Ok(window::entry().into()));
}
#[unsafe(no_mangle)]
extern "C" fn run(task: usize) {
    answer(window::run(task));
}
#[unsafe(no_mangle)]
extern "C" fn dispatch(target: u32, event: u32) {
    answer(events::dispatch(target, event, true).map(Value::from));
}
/// See `events::Delivery`.
#[unsafe(no_mangle)]
extern "C" fn begin_delivery(target: u32, event: u32) {
    answer(events::begin_delivery(target, event));
}
#[unsafe(no_mangle)]
extern "C" fn next_listener() {
    answer(events::next_listener().map(Value::from));
}
#[unsafe(no_mangle)]
extern "C" fn end_delivery() {
    answer(events::end_delivery().map(Value::from));
}
/// Fires an event with nothing but a name, which does not bubble.
#[unsafe(no_mangle)]
extern "C" fn tell(target: u32) {
    let tell = || events::fire(target, "Event", &text(0)?, false, false, &[]);
    answer(tell().map(Value::from));
}
/// Host-only geometry for the development server's update client.
#[unsafe(no_mangle)]
extern "C" fn client_style(element: u32) {
    answer(dom(|dom| dom.client_style(element)).map(Value::from));
}
#[unsafe(no_mangle)]
extern "C" fn animation_style(element: u32) {
    answer(Ok(
        dom(|dom| dom.animation_style(element)).map_or(Value::Undefined, Value::Text)
    ));
}
/// Slot 0 contains the linked sheet. Ask the same resource interceptor for its imports.
#[unsafe(no_mangle)]
extern "C" fn sheet_imports() {
    answer(text(0).map(|css| Value::Texts(crate::sheet::imports(&css))));
}
/// Slot 0 contains an absolute address that failed in this document.
#[unsafe(no_mangle)]
extern "C" fn failed_import() {
    answer(text(0).map(|url| {
        dom(|dom| {
            if dom.styles.failed_imports.insert(url) {
                dom.version += 1;
            }
        });
        Value::Undefined
    }));
}
/// The sheet of a link came with the text in slot 0, or it failed and there is none.
#[unsafe(no_mangle)]
extern "C" fn sheet_came(link: u32) {
    let keep = || {
        let text = match read(0)? {
            Value::Text(text) => Some(text),
            _ => None,
        };
        dom(|dom| {
            dom.styles.linked.insert(link, text);
            dom.renew_sheet(link);
            dom.version += 1;
        });
        Ok(Value::Undefined)
    };
    answer(keep());
}
/// Slot 0 has what `matches_media` gets as slot 1. The rules of the page use it from now on.
#[unsafe(no_mangle)]
extern "C" fn choose_media() {
    let keep = || {
        let chosen = facts(0)?;
        dom(|dom| {
            dom.styles.chosen = chosen;
            dom.version += 1;
        });
        Ok(Value::Undefined)
    };
    answer(keep());
}
fn facts(slot: usize) -> Answer<Vec<(String, String, bool)>> {
    let Value::Texts(facts) = read(slot)? else {
        return Err("texts expected".to_owned());
    };
    let facts = facts.as_chunks::<3>().0.iter();
    Ok(facts
        .map(|[name, word, bare]| (name.clone(), word.clone(), !bare.is_empty()))
        .collect())
}
/// Slot 0 has an interface, slot 1 one of its fields and slot 2 the new value.
#[unsafe(no_mangle)]
extern "C" fn set_field(event: u32) {
    let set = || events::set_field(event, &text(0)?, &text(1)?, read(2)?);
    answer(set());
}
#[unsafe(no_mangle)]
extern "C" fn act(element: u32, event: u32) {
    answer(events::activate(element, event));
}
#[unsafe(no_mangle)]
extern "C" fn focus_on(element: u32) {
    answer(focus::set((element != NOTHING).then_some(element)));
}
#[unsafe(no_mangle)]
extern "C" fn fix_focus() {
    answer(focus::fix());
}
#[unsafe(no_mangle)]
extern "C" fn mark_modal(dialog: u32, is_modal: bool) {
    dom(|dom| dom.mark_modal(dialog, is_modal));
    answer(Ok(Value::Undefined));
}
/// The root of the shadow tree of an element, also of a closed one.
#[unsafe(no_mangle)]
extern "C" fn shadow(id: u32) {
    answer(Ok(dom(|dom| dom.shadow(id)).into()));
}
#[unsafe(no_mangle)]
extern "C" fn listened(id: u32) {
    answer(events::listened(id));
}
/// Slot 0 has media queries. Slot 1 has the name of each chosen feature, its word, and a text that is
/// empty when its bare name does not match. Answers the queries in their normal form, and a text
/// that is empty when none matches.
#[unsafe(no_mangle)]
extern "C" fn matches_media(width: f64, height: f64) {
    let ask = || {
        let chosen = facts(1)?;
        let screen = media::Screen {
            width,
            height,
            chosen: &chosen,
        };
        let (own, matches) = media::matches(&text(0)?, &screen)?;
        Ok(Value::Texts(vec![
            own,
            if matches {
                "matches".into()
            } else {
                String::new()
            },
        ]))
    };
    answer(ask());
}

/// Slot 0 has the text. Answers for each source the local name, the address, the format, the
/// number of technologies and those.
#[unsafe(no_mangle)]
extern "C" fn font_sources() {
    let read = || {
        let mut all = Vec::new();
        for source in fonts::sources(&text(0)?)? {
            all.extend([source.local, source.url, source.format].map(Option::unwrap_or_default));
            all.push(source.tech.len().to_string());
            all.extend(source.tech);
        }
        Ok(Value::Texts(all))
    };
    answer(read());
}
/// Slot 0 has the text of a font. See `fonts::wanted`. Null means that it is not valid.
#[unsafe(no_mangle)]
extern "C" fn wanted_font() {
    let read = || Ok(fonts::wanted(&text(0)?)?.map_or(Value::Null, Value::Texts));
    answer(read());
}
/// Slot 0 has the grammar and slot 1 the value. Null means that the value is not valid.
#[unsafe(no_mangle)]
extern "C" fn font_descriptor() {
    let read = || fonts::descriptor(&text(0)?, &text(1)?).map(Value::from);
    answer(read());
}

/// Name and value in separate slots. Undefined marks the end.
#[unsafe(no_mangle)]
extern "C" fn pair(id: u32, index: usize) {
    match crate::forms::pair(id, index) {
        Ok(Some(entry)) => give(&entry),
        Ok(None) => give(&[Value::Undefined]),
        Err(error) => answer(Err(error)),
    }
}

/// The host asks before reading bytes, consulting a module cache or resolving a dependency.
#[unsafe(no_mangle)]
extern "C" fn blob_script_refusal() {
    let check = || {
        let reason = crate::blob_script::refusal(&text(0)?, &read(1)?);
        Ok(reason.map_or(Value::Null, Value::from))
    };
    answer(check());
}
