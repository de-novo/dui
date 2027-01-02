//! HTML event handlers. A content attribute takes its place at mutation time.
//! The page compiles it only on a getter or when a dispatch reaches that slot.
use super::{Answer, DOCUMENT, Dom, Listener, THROWN, Value, dom, host};

impl Dom {
    pub(crate) fn reserve_formdata_handler(&mut self, id: u32) {
        if !self.element(id).is_ok_and(|element| element.is_html()) {
            return;
        }
        let all = self.listeners.entry(id).or_default();
        if let Some(slot) = all.iter_mut().find(|l| l.handler && l.event == "formdata") {
            slot.function = None;
            return;
        }
        let number = self.next_listener();
        self.listeners.entry(id).or_default().push(Listener {
            number,
            event: "formdata".into(),
            function: None,
            capture: false,
            once: false,
            passive: false,
            handler: true,
            signal: None,
        });
    }
}

impl Listener {
    pub(super) fn resolve(&self, target: u32) -> Answer<Option<u32>> {
        if self.function.is_some() {
            return Ok(self.function);
        }
        let source = dom(|dom| {
            if dom.node(target)?.owner != DOCUMENT || dom.node(dom.root(target))?.template_contents
            {
                return Ok::<_, String>(None);
            }
            let attributes = &dom.element(target)?.attributes;
            Ok(attributes
                .iter()
                .find(|a| a.namespace.is_none() && a.name == "onformdata")
                .map(|a| a.value.clone()))
        })?;
        let Some(source) = source else {
            return Ok(None);
        };
        // The host may report an error to the page. Clear the old slot first so
        // an error handler can install another one without losing it.
        let compiled = host()?.compile_handler(&source);
        let function = match &compiled {
            Ok(Value::Held(function)) => Some(*function),
            Err(error) if error == THROWN => None,
            Err(error) => return Err(error.clone()),
            _ => return Err("expected a compiled event handler".into()),
        };
        dom(|dom| {
            if let Some(all) = dom.listeners.get_mut(&target)
                && let Some(at) = all
                    .iter()
                    .position(|l| l.number == self.number && l.function.is_none())
            {
                if function.is_some() {
                    all[at].function = function;
                } else {
                    all.remove(at);
                }
            }
        });
        if function.is_none() {
            host()?.report();
        }
        Ok(function)
    }
}
