//! The ordered text entries of a form action (HTML §4.10.22.4, XHR §4).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, illegal, missing};

type Entries = Vec<(String, String)>;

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

    fn form_entries(&self, form: u32, submitter: Option<u32>) -> Answer<Entries> {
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
                        entries.push((format!("{prefix}{axis}"), "0".into()));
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
                        entries.push((name.to_owned(), self.value_of(option)?));
                    }
                }
            } else if kind == "file" {
                return missing("file entries in FormData");
            } else {
                entries.push((name.to_owned(), self.value_of(id)?));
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

fn construct(_: u32, args: &[Value]) -> Answer {
    dom(|dom| {
        let entries = match args[0] {
            Value::Undefined => Vec::new(),
            Value::Object(form) => dom.form_entries(form, args[1].object())?,
            _ => return Err("TypeError: Expected a form.".into()),
        };
        Ok(Value::Object(dom.add(Object::FormData(entries))))
    })
}

/// Read the current entry for one step of a live iterator.
#[cfg(any(test, target_arch = "wasm32"))]
pub fn pair(id: u32, index: usize) -> Answer<Option<[Value; 2]>> {
    dom(|dom| {
        Ok(dom
            .form_data(id)?
            .get(index)
            .map(|(name, value)| [name.clone().into(), value.clone().into()]))
    })
}

fn set(id: u32, args: &[Value]) -> Answer {
    dom(|dom| {
        let list = dom.form_data(id)?;
        let (key, value) = (args[0].text(), args[1].text());
        let mut found = false;
        list.retain_mut(|(name, entry)| {
            if name != key {
                return true;
            }
            if found {
                return false;
            }
            found = true;
            value.clone_into(entry);
            true
        });
        if !found {
            list.push((key.to_owned(), value.to_owned()));
        }
        Ok(Value::Undefined)
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("FormData", "", "OO", New, construct),
    Member("FormData", "get", "s", Call, |id, a| dom(|dom| {
        Ok(dom.form_data(id)?.iter().find(|(name, _)| name == a[0].text()).map(|(_, value)| value.clone()).into())
    })),
    Member("FormData", "getAll", "s", Call, |id, a| dom(|dom| {
        Ok(Value::Texts(dom.form_data(id)?.iter().filter(|(name, _)| name == a[0].text()).map(|(_, value)| value.clone()).collect()))
    })),
    Member("FormData", "has", "s", Call, |id, a| dom(|dom| Ok(dom.form_data(id)?.iter().any(|(name, _)| name == a[0].text()).into()))),
    Member("FormData", "append", "ss", Call, |id, a| dom(|dom| {
        dom.form_data(id)?.push((a[0].text().to_owned(), a[1].text().to_owned()));
        Ok(Value::Undefined)
    })),
    Member("FormData", "set", "ss", Call, set),
    Member("FormData", "delete", "s", Call, |id, a| dom(|dom| {
        dom.form_data(id)?.retain(|(name, _)| name != a[0].text());
        Ok(Value::Undefined)
    })),
];
