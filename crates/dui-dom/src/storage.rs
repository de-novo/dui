//! `localStorage` and `sessionStorage` (HTML standard, section 12.2).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, illegal};

/// What browsers allow one origin, in UTF-16 units.
const LIMIT: usize = 5_000_000;

impl Dom {
    fn entries(&mut self, id: u32) -> Answer<&mut Vec<(String, String)>> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Storage(entries)) => Ok(entries),
            _ => illegal(),
        }
    }
    pub fn store(&mut self, id: u32, key: &str, value: &str) -> Answer<()> {
        let units = |text: &str| text.encode_utf16().count();
        let entries = self.entries(id)?;
        let others = entries.iter().filter(|(own, _)| own != key);
        let used: usize = others.map(|(key, value)| units(key) + units(value)).sum();
        if used + units(key) + units(value) > LIMIT {
            return Err("QuotaExceededError: The storage is full.".into());
        }
        match entries.iter_mut().find(|(own, _)| own == key) {
            Some((_, own)) => value.clone_into(own),
            None => entries.push((key.to_owned(), value.to_owned())),
        }
        Ok(())
    }
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Storage", "getItem", "s", Call, |this, a| dom(|dom| Ok(dom.entries(this)?.iter().find(|(key, _)| key == a[0].text()).map(|(_, value)| value.clone()).into()))),
    Member("Storage", "setItem", "ss", Call, |this, a| dom(|dom| dom.store(this, a[0].text(), a[1].text()).map(|()| Value::Undefined))),
    Member("Storage", "removeItem", "s", Call, |this, a| dom(|dom| { dom.entries(this)?.retain(|(key, _)| key != a[0].text()); Ok(Value::Undefined) })),
    Member("Storage", "key", "u", Call, |this, a| dom(|dom| Ok(dom.entries(this)?.get(a[0].number() as usize).map(|(key, _)| key.clone()).into()))),
    Member("Storage", "clear", "", Call, |this, _| dom(|dom| { dom.entries(this)?.clear(); Ok(Value::Undefined) })),
];
