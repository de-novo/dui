//! The ordered text entries of a form action (HTML §4.10.22.4, XHR §4).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, illegal, missing};

/// None retains the position and name of a file control until its value is read.
pub(super) type Entries = Vec<(String, Option<String>)>;

fn entry(value: &Option<String>) -> Answer<String> {
    match value {
        Some(text) => Ok(text.clone()),
        None => missing("file entries in FormData"),
    }
}

impl Dom {
    fn submit_button(&self, id: u32) -> Answer<bool> {
        if self.is(id, "input") {
            return Ok(matches!(self.input_type(id).as_str(), "submit" | "image"));
        }
        if !self.is(id, "button") {
            return Ok(false);
        }
        let kind = self
            .attribute(id, "type")?
            .unwrap_or_default()
            .to_ascii_lowercase();
        Ok(match kind.as_str() {
            "submit" => true,
            "button" | "reset" => false,
            _ => !self.has(id, "command") && !self.has(id, "commandfor"),
        })
    }

    fn check_submitter(&self, form: u32, submitter: Option<u32>) -> Answer<()> {
        if !self.is(form, "form") {
            return Err("TypeError: Expected a form.".into());
        }
        if let Some(id) = submitter {
            if !self.submit_button(id)? {
                return Err("TypeError: Expected a submit button.".into());
            }
            if self.form_of(id) != Some(form) {
                return Err("NotFoundError: The submitter belongs to another form.".into());
            }
        }
        Ok(())
    }

    fn form_entries(&self, form: u32, submitter: Option<u32>) -> Answer<Entries> {
        let mut entries = Vec::new();
        // form.elements omits image buttons. Include the submitter in tree order.
        for id in self.elements_below(self.root(form)) {
            if !(self.is(id, "input")
                || self.is(id, "select")
                || self.is(id, "textarea")
                || self.is(id, "button"))
                || self.form_of(id) != Some(form)
                || self.is_disabled(id)
                || self.ancestors(id).any(|node| self.is(node, "datalist"))
            {
                continue;
            }
            let name = self.attribute(id, "name")?.unwrap_or_default();
            let input = self.is(id, "input");
            let kind = if input {
                self.input_type(id)
            } else {
                String::new()
            };
            if self.is(id, "button")
                || matches!(kind.as_str(), "submit" | "image" | "reset" | "button")
            {
                if Some(id) != submitter {
                    continue;
                }
                if kind == "image" {
                    let prefix = if name.is_empty() {
                        String::new()
                    } else {
                        format!("{name}.")
                    };
                    for axis in ["x", "y"] {
                        entries.push((format!("{prefix}{axis}"), Some("0".into())));
                    }
                    continue;
                }
            }
            if name.is_empty() || (self.is_checkable(id) && !self.is_checked(id)) {
                continue;
            }
            if self.is(id, "select") {
                for option in self.options(id) {
                    if self.is_selected(option) && !self.is_disabled(option) {
                        entries.push((name.to_owned(), Some(self.value_of(option)?)));
                    }
                }
            } else if kind == "file" {
                entries.push((name.to_owned(), None));
            } else {
                entries.push((name.to_owned(), Some(self.value_of(id)?)));
            }
        }
        Ok(entries)
    }

    fn form_data(&mut self, id: u32) -> Answer<&mut Entries> {
        match self.objects.get_mut(id as usize) {
            Some(Object::FormData(entries)) => Ok(entries),
            _ => illegal(),
        }
    }
}

pub fn can_submit(form: u32) -> Answer<bool> {
    dom(|dom| Ok(dom.is_connected(form) && !dom.element(form)?.control.constructing_entries))
}

/// Listeners see one live list. They can edit it and build lists for other forms.
pub fn dispatch_entries(form: u32, submitter: Option<u32>) -> Answer<u32> {
    // The worker does not compile this one attribute.
    let mut around = dom(|dom| dom.outside(form).collect::<Vec<_>>()).into_iter();
    if around.any(super::events::has_formdata_attribute) {
        return missing("onformdata attribute");
    }
    let live = dom(|dom| {
        if dom.element(form)?.control.constructing_entries {
            return Err("InvalidStateError: Already constructing this form's entries.".to_owned());
        }
        let entries = dom.form_entries(form, submitter)?;
        dom.element_mut(form)?.control.constructing_entries = true;
        Ok(dom.add(Object::FormData(entries)))
    })?;
    let sent = super::events::fire(
        form,
        "FormDataEvent",
        "formdata",
        true,
        false,
        &[("formData", Value::Object(live))],
    );
    dom(|dom| -> Answer<()> {
        dom.element_mut(form)?.control.constructing_entries = false;
        Ok(())
    })?;
    sent?;
    Ok(live)
}

fn construct(_: u32, args: &[Value]) -> Answer {
    let entries = match args[0] {
        Value::Undefined => Vec::new(),
        Value::Object(form) => {
            let submitter = args[1].object();
            dom(|dom| dom.check_submitter(form, submitter))?;
            let live = dispatch_entries(form, submitter)?;
            // The constructor copies the list after synchronous listener edits.
            dom(|dom| dom.form_data(live).cloned())?
        }
        _ => return Err("TypeError: Expected a form.".into()),
    };
    Ok(Value::Object(dom(|dom| dom.add(Object::FormData(entries)))))
}

/// Read the current entry for one step of a live iterator.
#[cfg(any(test, target_arch = "wasm32"))]
pub fn pair(id: u32, index: usize) -> Answer<Option<[Value; 2]>> {
    dom(|dom| {
        let Some((name, value)) = dom.form_data(id)?.get(index) else {
            return Ok(None);
        };
        Ok(Some([name.clone().into(), entry(value)?.into()]))
    })
}

fn text_value(args: &[Value]) -> Answer<String> {
    if matches!(args[1], Value::Held(_)) {
        return missing("FormData entry with a Blob");
    }
    if args.get(2).is_some_and(|v| !matches!(v, Value::Undefined)) {
        return Err("TypeError: A filename requires a Blob.".into());
    }
    Ok(args[1].text().to_owned())
}

fn set(id: u32, args: &[Value]) -> Answer {
    dom(|dom| {
        let list = dom.form_data(id)?;
        let (key, value) = (args[0].text(), text_value(args)?);
        let mut found = false;
        list.retain_mut(|(name, entry)| {
            if name != key {
                return true;
            }
            if found {
                return false;
            }
            found = true;
            *entry = Some(value.clone());
            true
        });
        if !found {
            list.push((key.to_owned(), Some(value)));
        }
        Ok(Value::Undefined)
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("FormData", "", "OO", New, construct),
    Member("FormData", "get", "s", Call, |id, a| dom(|dom| {
        Ok(dom.form_data(id)?.iter().find(|(name, _)| name == a[0].text()).map(|(_, value)| entry(value)).transpose()?.into())
    })),
    Member("FormData", "getAll", "s", Call, |id, a| dom(|dom| {
        Ok(Value::Texts(dom.form_data(id)?.iter().filter(|(name, _)| name == a[0].text()).map(|(_, value)| entry(value)).collect::<Answer<_>>()?))
    })),
    Member("FormData", "has", "s", Call, |id, a| dom(|dom| Ok(dom.form_data(id)?.iter().any(|(name, _)| name == a[0].text()).into()))),
    Member("FormData", "append", "sxS", Call, |id, a| dom(|dom| {
        dom.form_data(id)?.push((a[0].text().to_owned(), Some(text_value(a)?)));
        Ok(Value::Undefined)
    })),
    Member("FormData", "set", "sxS", Call, set),
    Member("FormData", "delete", "s", Call, |id, a| dom(|dom| {
        dom.form_data(id)?.retain(|(name, _)| name != a[0].text());
        Ok(Value::Undefined)
    })),
];
