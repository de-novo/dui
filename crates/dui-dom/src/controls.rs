//! What a user can change in form controls (HTML standard, sections 4.10.5 to 4.10.11).
use super::document::collapsed;
use super::lists::What;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::window::Task;
use super::{DOCUMENT, Dom, dom, events, reflect};
use super::{
    missing,
    tree::{Element, HTML, Kind},
};

#[path = "../../../adapters/browserless-execute/rules/protocol.rs"]
mod protocol;
#[path = "../../../adapters/browserless-execute/rules/range_input.rs"]
mod range_input;

/// The state of one control. Without a value of its own, the attributes answer.
#[derive(Default)]
pub struct Control {
    value: Option<String>,
    // Sanitization can change a clean value without setting its dirty flag.
    dirty: bool,
    pub validity: Option<u32>,
    /// Only on a form, during synchronous formdata dispatch.
    pub constructing_entries: bool,
    error: String,
    checked: Option<bool>,
    indeterminate: bool,
    /// Whether an option is selected.
    selected: Option<bool>,
    /// The page took every option of a select away from the selection.
    cleared: bool,
    pub selection: Option<(usize, usize, &'static str)>,
}

impl Clone for Control {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            dirty: self.dirty,
            checked: self.checked,
            indeterminate: self.indeterminate,
            selected: self.selected,
            cleared: self.cleared,
            selection: self.selection,
            ..Self::default()
        }
    }
}

const CONTROLS: [&str; 6] = ["button", "fieldset", "input", "object", "output", "select"];
const LABELED: [&str; 7] = [
    "button", "input", "meter", "output", "progress", "select", "textarea",
];

impl Dom {
    pub fn input_type(&self, id: u32) -> String {
        let rule = reflect::rule("HTMLInputElement", "type");
        let text = self.attribute(id, "type").ok().flatten().unwrap_or("text");
        rule.map_or(String::new(), |rule| rule.word(Some(text)))
    }
    pub fn is_checkable(&self, id: u32) -> bool {
        self.is(id, "input") && ["checkbox", "radio"].contains(&self.input_type(id).as_str())
    }
    pub fn value_of(&self, id: u32) -> Answer<String> {
        let element = self.element(id)?;
        let attribute = |name| Ok::<_, String>(self.attribute(id, name)?.map(str::to_owned));
        Ok(match element.name.as_str() {
            "input" => match self.input_type(id).as_str() {
                "hidden" | "submit" | "image" | "reset" | "button" => {
                    attribute("value")?.unwrap_or_default()
                }
                "checkbox" | "radio" => attribute("value")?.unwrap_or_else(|| "on".into()),
                "file" => String::new(),
                kind => {
                    let own = match &element.control.value {
                        Some(value) => value.clone(),
                        None => attribute("value")?.unwrap_or_default(),
                    };
                    self.sanitized(id, kind, own)
                }
            },
            "textarea" => {
                let own = element.control.value.clone();
                own.unwrap_or_else(|| self.own_text(id))
                    .replace("\r\n", "\n")
                    .replace('\r', "\n")
            }
            "option" => match attribute("value")? {
                Some(value) => value,
                None => self.option_text(id),
            },
            "select" => {
                let first = self
                    .options(id)
                    .into_iter()
                    .find(|id| self.is_selected(*id));
                first.map_or(Ok(String::new()), |id| self.value_of(id))?
            }
            "output" => self.text_of(id),
            _ => attribute("value")?.unwrap_or_default(),
        })
    }
    /// HTML standard, "value sanitization algorithm".
    fn sanitized(&self, id: u32, kind: &str, text: String) -> String {
        let line = || text.replace(['\n', '\r'], "");
        let digits = |text: &str, form: &str| {
            text.len() >= form.len()
                && text.chars().zip(form.chars()).all(|(c, f)| match f {
                    '0' => c.is_ascii_digit(),
                    _ => c == f,
                })
        };
        let kept = |keep: bool| if keep { text.clone() } else { String::new() };
        match kind {
            "number" => kept(number(&text).is_some()),
            "range" => self.range(id, "SANITIZE", &text, 0).to_string(),
            "color" => {
                let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6);
                let hex = hex.filter(|hex| hex.chars().all(|c| c.is_ascii_hexdigit()));
                hex.map_or("#000000".into(), |hex| {
                    format!("#{}", hex.to_ascii_lowercase())
                })
            }
            "url" => line().trim_ascii().to_owned(),
            "email" => email_value(&text, self.has(id, "multiple")),
            "date" => kept(text.len() == 10 && digits(&text, "0000-00-00")),
            "month" => kept(text.len() == 7 && digits(&text, "0000-00")),
            "week" => kept(text.len() == 8 && digits(&text, "0000-W00")),
            "time" => kept(digits(&text, "00:00")),
            "datetime-local" => {
                let text = text.replacen(' ', "T", 1);
                if digits(&text, "0000-00-00T00:00") {
                    text
                } else {
                    String::new()
                }
            }
            _ => line(),
        }
    }
    pub fn set_value(&mut self, id: u32, text: &str) -> Answer<()> {
        match self.element(id)?.name.as_str() {
            "select" => return self.select_value(id, text),
            "input" => match self.input_type(id).as_str() {
                "hidden" | "submit" | "image" | "reset" | "button" | "checkbox" | "radio" => {
                    return self.set_attribute(id, "value", text.to_owned());
                }
                "file" if text.is_empty() => return Ok(()),
                "file" => {
                    return Err("InvalidStateError: A page cannot name a file.".into());
                }
                _ => {}
            },
            "textarea" => {}
            _ => return self.set_attribute(id, "value", text.to_owned()),
        }
        let old = self.value_of(id)?;
        let control = &mut self.element_mut(id)?.control;
        control.dirty = true;
        control.value = Some(text.to_owned());
        let new = self.value_of(id)?;
        self.element_mut(id)?.control.value = Some(new.clone());
        if new != old {
            let end = new.encode_utf16().count();
            self.element_mut(id)?.control.selection = Some((end, end, "none"));
        }
        self.version += 1;
        Ok(())
    }

    pub fn is_indeterminate(&self, id: u32) -> bool {
        self.is_checkable(id) && self.element(id).is_ok_and(|e| e.control.indeterminate)
    }
    pub fn is_checked(&self, id: u32) -> bool {
        let own = self.element(id).ok().and_then(|e| e.control.checked);
        own.unwrap_or_else(|| self.has(id, "checked"))
    }
    /// Checks a control and takes the check from the others of its radio group.
    pub fn check(&mut self, id: u32, checked: bool) -> Answer<()> {
        if checked && self.input_type(id) == "radio" {
            for other in self.radio_group(id)? {
                self.element_mut(other)?.control.checked = Some(false);
            }
        }
        self.element_mut(id)?.control.checked = Some(checked);
        self.version += 1;
        Ok(())
    }
    /// The other radio buttons with the same name and form.
    pub fn radio_group(&self, id: u32) -> Answer<Vec<u32>> {
        let name = self.attribute(id, "name")?.filter(|name| !name.is_empty());
        if name.is_none() {
            return Ok(Vec::new());
        }
        let form = self.form_of(id);
        let same = |other: &u32| {
            *other != id
                && self.is(*other, "input")
                && self.input_type(*other) == "radio"
                && self.attribute(*other, "name") == Ok(name)
                && self.form_of(*other) == form
        };
        Ok(self.elements_below(self.root(id)).filter(same).collect())
    }

    pub fn options(&self, select: u32) -> Vec<u32> {
        let mut all = Vec::new();
        for child in self.elements(select) {
            if self.is(child, "option") {
                all.push(child);
            } else if self.is(child, "optgroup") {
                all.extend(self.elements(child).filter(|id| self.is(*id, "option")));
            }
        }
        all
    }
    fn select_of(&self, option: u32) -> Option<u32> {
        let parent = self.parent(option)?;
        let parent = if self.is(parent, "optgroup") {
            self.parent(parent)?
        } else {
            parent
        };
        self.is(parent, "select").then_some(parent)
    }
    fn is_disabled_option(&self, id: u32) -> bool {
        let group = self.parent(id).filter(|id| self.is(*id, "optgroup"));
        self.has(id, "disabled") || group.is_some_and(|id| self.has(id, "disabled"))
    }
    fn is_picked(&self, id: u32) -> bool {
        let own = self.element(id).ok().and_then(|e| e.control.selected);
        own.unwrap_or_else(|| self.has(id, "selected"))
    }
    /// A select that shows one option always has one, unless the page cleared it.
    pub fn is_selected(&self, id: u32) -> bool {
        let Some(select) = self.select_of(id) else {
            return self.is_picked(id);
        };
        if self.has(select, "multiple") {
            return self.is_picked(id);
        }
        let all = self.options(select);
        if let Some(last) = all.iter().rfind(|id| self.is_picked(**id)) {
            return *last == id;
        }
        let size = self
            .attribute(select, "size")
            .ok()
            .flatten()
            .and_then(reflect::integer);
        let cleared = self.element(select).is_ok_and(|e| e.control.cleared);
        !cleared
            && size.is_none_or(|size| size <= 1.0)
            && all.into_iter().find(|id| !self.is_disabled_option(*id)) == Some(id)
    }
    /// Selects one option of a select, or none.
    fn pick(&mut self, select: u32, option: Option<u32>) -> Answer<()> {
        for id in self.options(select) {
            self.element_mut(id)?.control.selected = Some(Some(id) == option);
        }
        self.element_mut(select)?.control.cleared = option.is_none();
        self.version += 1;
        Ok(())
    }
    fn select_value(&mut self, select: u32, text: &str) -> Answer<()> {
        let mut found = None;
        for id in self.options(select) {
            if found.is_none() && self.value_of(id)? == text {
                found = Some(id);
            }
        }
        self.pick(select, found)
    }
    fn option_text(&self, id: u32) -> String {
        let mut text = String::new();
        let mut at = self.first(id);
        while let Some(node) = at {
            if self.is(node, "script") {
                at = self.following_all(id, node);
                continue;
            }
            if self.node(node).is_ok_and(|node| node.number() == 3) {
                text += &self.text_of(node);
            }
            at = self.following(id, node);
        }
        collapsed(&text)
    }

    /// The form that a control belongs to.
    pub fn form_of(&self, id: u32) -> Option<u32> {
        if let Some(form) = self.attribute(id, "form").ok()?
            && self.is_connected(id)
        {
            let mut all = self.elements_below(self.root(id));
            let own = all.find(|id| self.attribute(*id, "id") == Ok(Some(form)));
            return own.filter(|id| self.is(*id, "form"));
        }
        self.ancestors(id).skip(1).find(|id| self.is(*id, "form"))
    }
    /// The controls of a form or a field set.
    pub fn controls(&self, owner: u32) -> Vec<u32> {
        let listed = |id: &u32| {
            self.element(*id).is_ok_and(|e| {
                e.is_html()
                    && (CONTROLS.contains(&e.name.as_str()) || e.name == "textarea")
                    && !(e.name == "input" && self.input_type(*id) == "image")
            })
        };
        if self.is(owner, "form") {
            let all = self.elements_below(self.root(owner));
            all.filter(|id| listed(id) && self.form_of(*id) == Some(owner))
                .collect()
        } else {
            self.elements_below(owner).filter(listed).collect()
        }
    }
    pub fn labeled(&self, label: u32) -> Option<u32> {
        let labelable = |id: &u32| {
            self.element(*id).is_ok_and(|e| {
                e.is_html()
                    && LABELED.contains(&e.name.as_str())
                    && !(e.name == "input" && self.input_type(*id) == "hidden")
            })
        };
        if let Some(wanted) = self.attribute(label, "for").ok()? {
            let mut all = self.elements_below(self.root(label));
            let own = all.find(|id| self.attribute(*id, "id") == Ok(Some(wanted)));
            return own.filter(labelable);
        }
        self.elements_below(label).find(labelable)
    }
    /// Whether a control is disabled, by itself or by a field set around it.
    pub fn is_disabled(&self, id: u32) -> bool {
        let Ok(element) = self.element(id) else {
            return false;
        };
        if !element.is_html()
            || !["button", "input", "select", "textarea", "fieldset"]
                .contains(&element.name.as_str())
        {
            return element.is("option") && self.is_disabled_option(id);
        }
        if self.has(id, "disabled") {
            return true;
        }
        let mut inner = id;
        for outer in self.ancestors(id).skip(1) {
            if self.is(outer, "fieldset") && self.has(outer, "disabled") {
                let legend = self.elements(outer).find(|id| self.is(*id, "legend"));
                if legend != Some(inner) {
                    return true;
                }
            }
            inner = outer;
        }
        false
    }
    pub fn reset(&mut self, form: u32) -> Answer<()> {
        for id in self.controls(form) {
            for option in self.options(id) {
                self.element_mut(option)?.control = Control::default();
            }
            let control = &mut self.element_mut(id)?.control;
            *control = Control {
                validity: control.validity,
                error: std::mem::take(&mut control.error),
                ..Control::default()
            };
        }
        self.version += 1;
        Ok(())
    }
    /// The type of an input was `old`. HTML standard, "input type change". What the value stands for
    /// can change, and then the attribute and the value of the control take over from each other.
    pub fn type_changed(&mut self, id: u32, old: Option<&str>) -> Answer<()> {
        let Some(rule) = reflect::rule("HTMLInputElement", "type") else {
            return Ok(());
        };
        let (old, new) = (rule.word(old), self.input_type(id));
        if !self.is(id, "input") || old == new {
            return Ok(());
        }
        let has_value = |kind: &str| {
            !["hidden", "submit", "image", "reset", "button"].contains(&kind)
                && !["checkbox", "radio", "file"].contains(&kind)
        };
        if has_value(&old) && !has_value(&new) && new != "file" {
            let own = match &self.element(id)?.control.value {
                Some(value) => value.clone(),
                None => self.attribute(id, "value")?.unwrap_or_default().to_owned(),
            };
            let value = self.sanitized(id, &old, own);
            if !value.is_empty() {
                self.set_attribute(id, "value", value)?;
            }
        } else if !has_value(&old) && has_value(&new) {
            let control = &mut self.element_mut(id)?.control;
            (control.value, control.dirty) = (None, false);
        } else if has_value(&new) && self.element(id)?.control.dirty {
            let value = self.value_of(id)?;
            self.element_mut(id)?.control.value = Some(value);
        }
        Ok(())
    }
    /// An attribute of an element is another one now.
    pub fn attribute_changed(&mut self, id: u32, name: &str, old: Option<&str>) -> Answer<()> {
        match name {
            "value" if self.is(id, "input") && !self.element(id)?.control.dirty => {
                self.element_mut(id)?.control.value = None;
            }
            "multiple" | "min" | "max" | "step" if self.is(id, "input") => {
                let kind = self.input_type(id);
                let control = &self.element(id)?.control;
                if name == "multiple" && kind == "email" && old.is_some() != self.has(id, name) {
                    let raw = control
                        .value
                        .as_deref()
                        .or(self.attribute(id, "value")?)
                        .unwrap_or_default();
                    let before = email_value(raw, old.is_some());
                    self.element_mut(id)?.control.value =
                        Some(email_value(&before, self.has(id, name)));
                } else if control.dirty && kind == "range" {
                    let value = self.value_of(id)?;
                    self.element_mut(id)?.control.value = Some(value);
                }
            }
            // A new default counts only while the user or the page chose nothing.
            "checked" if self.is_checkable(id) && self.has(id, "checked") => {
                if self.element(id)?.control.checked.is_none() && self.input_type(id) == "radio" {
                    for other in self.radio_group(id)? {
                        self.element_mut(other)?.control.checked = Some(false);
                    }
                }
            }
            "selected" if self.is(id, "option") && self.element(id)?.control.selected.is_none() => {
                if let Some(select) = self.select_of(id)
                    && self.has(id, "selected")
                    && !self.has(select, "multiple")
                {
                    self.pick(select, Some(id))?;
                    self.element_mut(id)?.control.selected = None;
                }
            }
            "open" if self.is(id, "details") && old.is_some() != self.has(id, "open") => {
                self.later(Task::Fire(id, "toggle", false))?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn read<T: Into<Value>>(this: u32, read: impl Fn(&Dom, u32) -> T) -> Answer {
    dom(|dom| Ok(read(dom, this).into()))
}
fn done(result: Answer<()>) -> Answer {
    result.map(|()| Value::Undefined)
}
fn selected_index(this: u32) -> Answer {
    read(this, |dom, id| {
        let at = dom
            .options(id)
            .into_iter()
            .position(|id| dom.is_selected(id));
        at.map_or(-1.0, |at| at as f64)
    })
}
fn set_selected_index(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let option = dom.options(this).get(a[0].number() as usize).copied();
        done(dom.pick(this, option.filter(|_| a[0].number() >= 0.0)))
    })
}
fn set_selected(this: u32, a: &[Value]) -> Answer {
    let wanted = a[0].is_true();
    dom(|dom| {
        match dom.select_of(this) {
            Some(select) if !dom.has(select, "multiple") => {
                if wanted {
                    dom.pick(select, Some(this))?;
                } else {
                    dom.element_mut(this)?.control.selected = Some(false);
                    dom.element_mut(select)?.control.cleared = false;
                }
            }
            _ => dom.element_mut(this)?.control.selected = Some(wanted),
        }
        dom.version += 1;
        Ok(Value::Undefined)
    })
}
fn add_option(select: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let before = match a[1] {
            Value::Object(id) => Some(id),
            Value::Number(at) if at >= 0.0 => dom.options(select).get(at as usize).copied(),
            _ => None,
        };
        let parent = before.and_then(|id| dom.parent(id)).unwrap_or(select);
        done(dom.insert(parent, a[0].object().unwrap_or_default(), before))
    })
}
fn remove_option(select: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        if a[0] == Value::Undefined {
            return done(dom.detach(select));
        }
        let at = a[0].number();
        match dom.options(select).get(at as usize) {
            Some(id) if at >= 0.0 => done(dom.detach(*id)),
            _ => Ok(Value::Undefined),
        }
    })
}
fn set_length(select: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let (all, wanted) = (dom.options(select), a[0].number() as usize);
        for id in all.iter().skip(wanted) {
            dom.detach(*id)?;
        }
        let owner = dom.node(select)?.owner;
        for _ in all.len()..wanted.min(100_000) {
            let id = dom.make_element(Element::new(HTML, None, "option"), owner);
            dom.insert(select, id, None)?;
        }
        Ok(Value::Undefined)
    })
}
fn labels(this: u32) -> Answer {
    dom(|dom| {
        if dom.is(this, "input") && dom.input_type(this) == "hidden" {
            return Ok(Value::Null);
        }
        let all = dom.elements_below(dom.root(this));
        let own = all.filter(|id| dom.is(*id, "label") && dom.labeled(*id) == Some(this));
        let own = own.collect();
        Ok(Value::Object(dom.nodes(own)))
    })
}
fn new_option(_: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let id = dom.make_element(Element::new(HTML, None, "option"), DOCUMENT);
        if !a[0].text().is_empty() {
            let text = dom.make(Kind::Text(a[0].text().to_owned()), DOCUMENT);
            dom.append_parsed(id, text)?;
        }
        if let Value::Text(value) = &a[1] {
            dom.set_attribute(id, "value", value.clone())?;
        }
        if a[2].is_true() {
            dom.set_attribute(id, "selected", String::new())?;
        }
        dom.element_mut(id)?.control.selected = Some(a[3].is_true());
        Ok(Value::Object(id))
    })
}
fn set_own_text(this: u32, text: &str) -> Answer {
    dom(|dom| {
        let owner = dom.node(this)?.owner;
        let text = (!text.is_empty()).then(|| dom.make(Kind::Text(text.to_owned()), owner));
        done(dom.replace_all(this, text))
    })
}

/// The kinds of input whose text a user can select.
fn selection(this: u32) -> Answer<Option<(usize, usize, &'static str)>> {
    dom(|dom| {
        let texts = ["text", "search", "url", "tel", "password"];
        if dom.is(this, "input") && !texts.contains(&dom.input_type(this).as_str()) {
            return Ok(None);
        }
        let end = dom.value_of(this)?.encode_utf16().count();
        let (from, to, direction) = dom
            .element(this)?
            .control
            .selection
            .unwrap_or((0, 0, "none"));
        Ok(Some((from.min(end), to.min(end), direction)))
    })
}
fn select_text(this: u32, from: f64, to: f64, direction: &str) -> Answer {
    let Some(before) = selection(this)? else {
        return Err("InvalidStateError: This input has no text selection.".into());
    };
    let new = dom(|dom| {
        let end = dom.value_of(this)?.encode_utf16().count();
        let to = (to as usize).min(end);
        let direction = ["forward", "backward"]
            .into_iter()
            .find(|own| *own == direction);
        let new = ((from as usize).min(to), to, direction.unwrap_or("none"));
        dom.element_mut(this)?.control.selection = Some(new);
        Ok::<_, String>(new)
    })?;
    if new != before {
        // A browser queues this event, so the page's script ends first.
        dom(|dom| dom.later(Task::Fire(this, "select", true)))?;
    }
    Ok(Value::Undefined)
}
fn set_edge(this: u32, a: &[Value], start: bool) -> Answer {
    let (from, to, direction) = selection(this)?.unwrap_or((0, 0, "none"));
    let new = a[0].number();
    if start {
        select_text(this, new, new.max(to as f64), direction)
    } else {
        select_text(this, (from as f64).min(new), new, direction)
    }
}
fn edge(this: u32, read: fn((usize, usize, &'static str)) -> Value) -> Answer {
    Ok(selection(this)?.map_or(Value::Null, read))
}

const FORM: &str = "HTMLButtonElement|HTMLFieldSetElement|HTMLInputElement|HTMLObjectElement|HTMLOutputElement|HTMLSelectElement|HTMLTextAreaElement";
const TEXTS: &str = "HTMLInputElement|HTMLTextAreaElement";
const LABELS: &str = "HTMLButtonElement|HTMLInputElement|HTMLMeterElement|HTMLOutputElement|HTMLProgressElement|HTMLSelectElement|HTMLTextAreaElement";

fn email_value(raw: &str, multiple: bool) -> String {
    let line = raw.replace(['\r', '\n'], "");
    if multiple {
        line.split(',')
            .map(str::trim_ascii)
            .collect::<Vec<_>>()
            .join(",")
    } else {
        line.trim_ascii().to_owned()
    }
}

fn address_valid(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c))
        && domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

fn number(text: &str) -> Option<f64> {
    let value = range_input::parse(Some(text.as_bytes()), false);
    value.is_finite().then_some(value)
}

#[derive(Default)]
struct Validity {
    missing: bool,
    mismatch: bool,
    pattern: bool,
    constraint: Option<(String, String, bool)>,
    url: Option<String>,
    custom: bool,
    under: bool,
    over: bool,
    step: bool,
}

impl Validity {
    fn valid(&self) -> bool {
        !(self.missing
            || self.mismatch
            || self.pattern
            || self.custom
            || self.under
            || self.over
            || self.step)
    }
}

impl Dom {
    fn range(&self, id: u32, operation: &str, text: &str, count: i32) -> f64 {
        let mut attributes = ["min", "max", "step", "value"].map(|name| {
            let value = self.attribute(id, name).ok().flatten();
            range_input::parse(value.map(str::as_bytes), name == "step")
        });
        let number = self.input_type(id) == "number";
        if number {
            for (limit, none) in attributes
                .iter_mut()
                .zip([f64::NEG_INFINITY, f64::INFINITY])
            {
                *limit = if limit.is_nan() { none } else { *limit };
            }
        }
        let code = range_input::CODES
            .iter()
            .find(|(name, _)| *name == operation)
            .expect("range operation")
            .1;
        let value = range_input::parse(Some(text.as_bytes()), false);
        if number {
            range_input::select_input(code, attributes, value, count, true)
        } else {
            range_input::select(code, attributes, value, count)
        }
    }

    fn eligible(&self, id: u32) -> bool {
        if self.is_disabled(id) || self.ancestors(id).any(|node| self.is(node, "datalist")) {
            return false;
        }
        if self.is(id, "input") {
            return match self.input_type(id).as_str() {
                "hidden" | "reset" | "button" => false,
                "checkbox" | "radio" | "range" | "color" | "file" | "submit" | "image" => true,
                _ => !self.has(id, "readonly"),
            };
        }
        self.is(id, "select") || (self.is(id, "textarea") && !self.has(id, "readonly"))
    }

    fn validity(&self, id: u32) -> Answer<Validity> {
        let value = self.value_of(id)?;
        let mut state = Validity {
            custom: !self.element(id)?.control.error.is_empty(),
            ..Validity::default()
        };
        let kind = if self.is(id, "input") {
            self.input_type(id)
        } else {
            String::new()
        };
        let required = self.has(id, "required");
        state.missing = match kind.as_str() {
            "radio" => {
                let group = self.radio_group(id)?;
                (required || group.iter().any(|other| self.has(*other, "required")))
                    && !self.is_checked(id)
                    && !group.iter().any(|other| self.is_checked(*other))
            }
            "checkbox" => required && !self.is_checked(id),
            "hidden" | "range" | "color" | "button" | "submit" | "reset" | "image" => false,
            _ => required && value.is_empty(),
        };
        if value.is_empty() {
            return Ok(state);
        }
        let multiple = kind == "email" && self.has(id, "multiple");
        let items = || value.split(|c| multiple && c == ',');
        state.mismatch = match kind.as_str() {
            "email" => !items().all(address_valid),
            "url" => {
                state.url = Some(value.clone());
                false
            }
            _ => false,
        };
        if matches!(
            kind.as_str(),
            "text" | "search" | "tel" | "url" | "email" | "password"
        ) && let Some(pattern) = self.attribute(id, "pattern")?
        {
            state.constraint = Some((pattern.to_owned(), value.clone(), multiple));
        }
        if kind == "number"
            && let Some(numeric) = number(&value)
        {
            let attr = |name| self.attribute(id, name).ok().flatten().and_then(number);
            state.under = attr("min").is_some_and(|min| numeric < min);
            state.over = attr("max").is_some_and(|max| numeric > max);
            if !self
                .attribute(id, "step")?
                .is_some_and(|s| s.eq_ignore_ascii_case("any"))
            {
                let base = attr("min").or_else(|| attr("value")).unwrap_or_default();
                let step = attr("step").filter(|s| *s > 0.).unwrap_or(1.);
                let steps = (numeric - base) / step;
                state.step = (steps - steps.round()).abs() > f64::EPSILON * steps.abs();
            }
        }
        // Replay uses the same prototype value setter as a script (replay.mts).
        // Neither document receives a user edit flag for minlength or maxlength.
        Ok(state)
    }
}

// Run host operations only after releasing the document.
fn validity(id: u32) -> Answer<Validity> {
    let mut state = dom(|dom| dom.validity(id))?;
    if let Some(url) = state.url.take() {
        state.mismatch = super::Address::parse(&url, "").is_err();
    }
    if let Some((pattern, value, multiple)) = state.constraint.take() {
        let host = super::host()?;
        state.pattern = value
            .split(|c| multiple && c == ',')
            .any(|item| !item.is_empty() && !host.matches_pattern(&pattern, item));
    }
    Ok(state)
}

fn validity_object(this: u32, _: &[Value]) -> Answer {
    dom(|dom| {
        if let Some(id) = dom.element(this)?.control.validity {
            return Ok(Value::Object(id));
        }
        let id = dom.add(super::Object::Validity(this));
        dom.element_mut(this)?.control.validity = Some(id);
        Ok(Value::Object(id))
    })
}

fn flag(this: u32, read: fn(&Validity) -> bool) -> Answer {
    let id = dom(|dom| match dom.object(this) {
        Some(super::Object::Validity(id)) => Ok(*id),
        _ => super::illegal(),
    })?;
    Ok(read(&validity(id)?).into())
}

fn check_control(id: u32) -> Answer<bool> {
    let valid = !dom(|dom| dom.eligible(id)) || validity(id)?.valid();
    if !valid {
        events::fire(id, "Event", "invalid", false, true, &[])?;
    }
    Ok(valid)
}

pub(crate) fn validate_form(form: u32) -> Answer<bool> {
    let controls = dom(|dom| dom.controls(form));
    let mut valid = true;
    for id in controls {
        if dom(|dom| dom.form_of(id) == Some(form)) {
            valid &= check_control(id)?;
        }
    }
    Ok(valid)
}

fn step_input(this: u32, args: &[Value], operation: &str) -> Answer {
    dom(|dom| {
        let kind = dom.input_type(this);
        match kind.as_str() {
            "range" | "number" => {}
            "date" | "month" | "week" | "time" | "datetime-local" => {
                return missing(&format!("stepping of {kind}"));
            }
            _ => return Err("InvalidStateError: This input has no steps.".into()),
        }
        let count = if matches!(args[0], Value::Undefined) {
            1
        } else {
            args[0].number() as i32
        };
        let text = dom.value_of(this)?;
        let next = dom.range(this, operation, &text, count);
        if next.is_infinite() {
            return Err("InvalidStateError: No allowed value step.".into());
        }
        // A limit never moves the value against the direction of the step.
        let now = number(&text).unwrap_or_default();
        let up = (operation == "STEP_UP") == (count >= 0);
        if next.is_finite() && (next == now || (next > now) == up) {
            dom.set_value(this, &next.to_string())?;
        }
        Ok(Value::Undefined)
    })
}

const VALIDATED: &str = "HTMLInputElement|HTMLTextAreaElement|HTMLSelectElement";

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member(VALIDATED, "validity", "", Get, validity_object),
    Member(VALIDATED, "willValidate", "", Get, |this, _| read(this, Dom::eligible)),
    Member(VALIDATED, "setCustomValidity", "s", Call, |this, a| dom(|dom| {
        dom.element_mut(this)?.control.error = a[0].text().to_owned();
        dom.version += 1;
        Ok(Value::Undefined)
    })),
    Member(VALIDATED, "validationMessage", "", Get, |this, _| {
        if !dom(|dom| dom.eligible(this)) || validity(this)?.valid() { return Ok("".into()); }
        let error = dom(|dom| dom.element(this).map(|el| el.control.error.clone()))?;
        Ok(if error.is_empty() { "Constraints not satisfied".into() } else { error.into() })
    }),
    Member(VALIDATED, "checkValidity", "", Call, |this, _| Ok(check_control(this)?.into())),
    Member(VALIDATED, "reportValidity", "", Call, |this, _| Ok(check_control(this)?.into())),
    Member("HTMLFormElement", "checkValidity", "", Call, |this, _| Ok(validate_form(this)?.into())),
    Member("HTMLFormElement", "reportValidity", "", Call, |this, _| Ok(validate_form(this)?.into())),
    Member("HTMLInputElement", "valueAsNumber", "", Get, |this, _| dom(|dom| {
        let kind = dom.input_type(this);
        if matches!(kind.as_str(), "date" | "month" | "week" | "time" | "datetime-local") {
            return missing(&format!("valueAsNumber for {kind}"));
        }
        if !matches!(kind.as_str(), "number" | "range") { return Ok(Value::Number(f64::NAN)); }
        Ok(Value::Number(number(&dom.value_of(this)?).unwrap_or(f64::NAN)))
    })),
    Member("HTMLInputElement", "valueAsNumber", "e", Set, |this, a| dom(|dom| {
        if a[0].number().is_infinite() { return Err("TypeError: Infinite input value.".into()); }
        let kind = dom.input_type(this);
        if matches!(kind.as_str(), "date" | "month" | "week" | "time" | "datetime-local") {
            return missing(&format!("valueAsNumber for {kind}"));
        }
        if !matches!(kind.as_str(), "number" | "range") {
            return Err("InvalidStateError: This input does not take a number.".into());
        }
        done(dom.set_value(this, &a[0].number().to_string()))
    })),
    Member("HTMLInputElement", "stepUp", "I", Call, |this, a| step_input(this, a, "STEP_UP")),
    Member("HTMLInputElement", "stepDown", "I", Call, |this, a| step_input(this, a, "STEP_DOWN")),
    Member("ValidityState", "valueMissing", "", Get, |this, _| flag(this, |v| v.missing)),
    Member("ValidityState", "typeMismatch", "", Get, |this, _| flag(this, |v| v.mismatch)),
    Member("ValidityState", "patternMismatch", "", Get, |this, _| flag(this, |v| v.pattern)),
    Member("ValidityState", "customError", "", Get, |this, _| flag(this, |v| v.custom)),
    Member("ValidityState", "rangeUnderflow", "", Get, |this, _| flag(this, |v| v.under)),
    Member("ValidityState", "rangeOverflow", "", Get, |this, _| flag(this, |v| v.over)),
    Member("ValidityState", "stepMismatch", "", Get, |this, _| flag(this, |v| v.step)),
    Member("ValidityState", "valid", "", Get, |this, _| flag(this, |v| v.valid())),
    Member("ValidityState", "badInput", "", Get, |this, _| flag(this, |_| false)),
    Member("ValidityState", "tooLong", "", Get, |this, _| flag(this, |_| false)),
    Member("ValidityState", "tooShort", "", Get, |this, _| flag(this, |_| false)),
    Member("HTMLInputElement|HTMLTextAreaElement|HTMLSelectElement|HTMLOptionElement|HTMLOutputElement", "value", "", Get, |this, _| dom(|dom| Ok(dom.value_of(this)?.into()))),
    Member("HTMLInputElement|HTMLTextAreaElement", "value", "z", Set, |this, a| dom(|dom| done(dom.set_value(this, a[0].text())))),
    Member("HTMLSelectElement|HTMLOptionElement", "value", "s", Set, |this, a| dom(|dom| done(dom.set_value(this, a[0].text())))),
    Member("HTMLInputElement", "checked", "", Get, |this, _| read(this, Dom::is_checked)),
    Member("HTMLInputElement", "checked", "b", Set, |this, a| dom(|dom| done(dom.check(this, a[0].is_true())))),
    Member("HTMLInputElement", "indeterminate", "", Get, |this, _| read(this, |dom, id| dom.element(id).is_ok_and(|e| e.control.indeterminate))),
    Member("HTMLInputElement", "indeterminate", "b", Set, |this, a| dom(|dom| { dom.element_mut(this)?.control.indeterminate = a[0].is_true(); dom.version += 1; Ok(Value::Undefined) })),
    Member("HTMLInputElement", "files", "", Get, |this, _| dom(|dom| {
        if dom.input_type(this) == "file" {
            Ok(Value::Object(dom.live(this, What::Files)))
        } else {
            // Reading a non-file input ends the old list association, as in jsdom.
            dom.lists.remove(&(this, What::Files));
            Ok(Value::Null)
        }
    })),
    Member("HTMLInputElement", "files", "o", Set, |this, a| dom(|dom| {
        if let Some(list) = a[0].object() {
            if dom.interface(list) != "FileList" {
                return Err("TypeError: files must be a FileList or null.".into());
            }
            if dom.input_type(this) == "file" {
                dom.lists.insert((this, What::Files), list);
            }
        }
        Ok(Value::Undefined)
    })),
    Member("HTMLInputElement", "list", "", Get, |this, _| read(this, |dom, id| {
        let wanted = dom.attribute(id, "list").ok().flatten()?;
        let own = dom.elements_below(dom.root(id)).find(|id| dom.attribute(*id, "id") == Ok(Some(wanted)));
        own.filter(|id| dom.is(*id, "datalist"))
    })),
    Member("HTMLTextAreaElement", "defaultValue", "", Get, |this, _| read(this, |dom, id| dom.own_text(id))),
    Member("HTMLTextAreaElement", "defaultValue", "s", Set, |this, a| set_own_text(this, a[0].text())),
    Member("HTMLTextAreaElement", "textLength", "", Get, |this, _| dom(|dom| Ok(dom.value_of(this)?.encode_utf16().count().into()))),
    Member("HTMLTextAreaElement", "type", "", Get, |_, _| Ok("textarea".into())),
    Member("HTMLOutputElement", "type", "", Get, |_, _| Ok("output".into())),
    Member("HTMLFieldSetElement", "type", "", Get, |_, _| Ok("fieldset".into())),
    Member("HTMLSelectElement", "type", "", Get, |this, _| read(this, |dom, id| if dom.has(id, "multiple") { "select-multiple" } else { "select-one" })),
    Member("HTMLSelectElement", "options", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Options))))),
    Member("HTMLSelectElement", "selectedOptions", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Selected))))),
    Member("HTMLSelectElement", "selectedIndex", "", Get, |this, _| selected_index(this)),
    Member("HTMLSelectElement", "selectedIndex", "i", Set, set_selected_index),
    Member("HTMLSelectElement", "length", "", Get, |this, _| read(this, |dom, id| dom.options(id).len())),
    Member("HTMLSelectElement", "length", "u", Set, set_length),
    Member("HTMLSelectElement", "item", "u", Call, |this, a| read(this, |dom, id| dom.options(id).get(a[0].number() as usize).copied())),
    Member("HTMLSelectElement", "namedItem", "s", Call, |this, a| dom(|dom| { let list = dom.live(this, What::Options); dom.item_named(list, a[0].text()) })),
    Member("HTMLSelectElement", "add", "oV", Call, add_option),
    Member("HTMLSelectElement", "remove", "I", Call, remove_option),
    Member("HTMLOptionsCollection", "add", "oV", Call, |this, a| add_option(dom(|dom| dom.list_node(this))?, a)),
    Member("HTMLOptionsCollection", "remove", "i", Call, |this, a| remove_option(dom(|dom| dom.list_node(this))?, a)),
    Member("HTMLOptionsCollection", "length", "u", Set, |this, a| set_length(dom(|dom| dom.list_node(this))?, a)),
    Member("HTMLOptionsCollection", "length", "", Get, |this, _| super::lists::length(this).map(Value::from)),
    Member("HTMLOptionsCollection", "selectedIndex", "", Get, |this, _| selected_index(dom(|dom| dom.list_node(this))?)),
    Member("HTMLOptionsCollection", "selectedIndex", "i", Set, |this, a| set_selected_index(dom(|dom| dom.list_node(this))?, a)),
    Member("HTMLOptionElement", "", "SSBB", New, new_option),
    Member("HTMLOptionElement", "selected", "", Get, |this, _| read(this, Dom::is_selected)),
    Member("HTMLOptionElement", "selected", "b", Set, set_selected),
    Member("HTMLOptionElement", "index", "", Get, |this, _| read(this, |dom, id| dom.select_of(id).and_then(|select| dom.options(select).iter().position(|own| *own == id)).unwrap_or(0))),
    Member("HTMLOptionElement", "text", "", Get, |this, _| read(this, Dom::option_text)),
    Member("HTMLOptionElement", "text", "s", Set, |this, a| set_own_text(this, a[0].text())),
    Member("HTMLOptionElement", "label", "", Get, |this, _| read(this, |dom, id| dom.attribute(id, "label").ok().flatten().map_or_else(|| dom.option_text(id), str::to_owned))),
    Member("HTMLOptionElement", "label", "s", Set, |this, a| dom(|dom| done(dom.set_attribute(this, "label", a[0].text().to_owned())))),
    Member("HTMLOptionElement", "form", "", Get, |this, _| read(this, |dom, id| dom.select_of(id).and_then(|id| dom.form_of(id)))),
    Member("HTMLDataListElement", "options", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Html(&["option"], "")))))),
    Member(FORM, "form", "", Get, |this, _| read(this, Dom::form_of)),
    Member("HTMLLabelElement", "form", "", Get, |this, _| read(this, |dom, id| dom.labeled(id).and_then(|id| dom.form_of(id)))),
    Member("HTMLLabelElement", "control", "", Get, |this, _| read(this, Dom::labeled)),
    Member(LABELS, "labels", "", Get, |this, _| labels(this)),
    Member("HTMLFormElement|HTMLFieldSetElement", "elements", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Controls))))),
    Member("HTMLFormElement", "length", "", Get, |this, _| read(this, |dom, id| dom.controls(id).len())),
    Member("HTMLFormElement", "reset", "", Call, |this, _| events::reset(this)),
    Member(TEXTS, "selectionStart", "", Get, |this, _| edge(this, |own| own.0.into())),
    Member(TEXTS, "selectionEnd", "", Get, |this, _| edge(this, |own| own.1.into())),
    Member(TEXTS, "selectionDirection", "", Get, |this, _| edge(this, |own| own.2.into())),
    Member(TEXTS, "selectionStart", "u", Set, |this, a| set_edge(this, a, true)),
    Member(TEXTS, "selectionEnd", "u", Set, |this, a| set_edge(this, a, false)),
    Member(TEXTS, "setSelectionRange", "uuS", Call, |this, a| select_text(this, a[0].number(), a[1].number(), a[2].text())),
    Member(TEXTS, "select", "", Call, |this, _| if selection(this)?.is_some() { select_text(this, 0.0, f64::from(u32::MAX), "none") } else { Ok(Value::Undefined) }),
];
