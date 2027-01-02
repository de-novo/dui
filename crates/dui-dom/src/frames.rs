//! Initial blank documents share the page's object table and task queue.
use super::value::{Answer, Value};
use super::{DOCUMENT, Dom, Object, WINDOW, dom, missing, tree};

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub element: u32,
    pub window: u32,
    pub document: u32,
}

impl Dom {
    pub(super) fn view(&self, document: u32) -> Option<u32> {
        if document == DOCUMENT {
            return Some(WINDOW);
        }
        self.views.get(&document).map(|frame| frame.window)
    }

    fn document_of(&self, window: u32) -> Answer<u32> {
        if window == WINDOW {
            return Ok(DOCUMENT);
        }
        self.views
            .get(&window)
            .map(|frame| frame.document)
            .ok_or_else(|| "the Rust DOM has no detached frame window".into())
    }

    pub(super) fn frame(&mut self, element: u32) -> Answer<Option<Frame>> {
        if !self.is(element, "iframe") {
            return missing("legacy frame window");
        }
        if self.view(self.top(element)).is_none() {
            return Ok(None);
        }
        let src = self.attribute(element, "src")?.unwrap_or_default().trim();
        if self.has(element, "srcdoc")
            || self.has(element, "sandbox")
            || !(src.is_empty() || src.eq_ignore_ascii_case("about:blank"))
        {
            return missing("frame navigation or sandbox");
        }
        if let Some(frame) = self.views.get(&element) {
            return Ok(Some(*frame));
        }
        let document = self.objects.len();
        self.make(tree::Kind::Document(tree::Document::default()), document);
        self.parse(document, "<html><head></head><body></body></html>")?;
        if let tree::Kind::Document(parent) = &self.node(self.top(element))?.kind {
            self.set_mode(document, parent.mode);
        }
        let window = self.add(Object::Plain("Window"));
        let frame = Frame {
            element,
            window,
            document,
        };
        for key in [element, window, document] {
            self.views.insert(key, frame);
        }
        Ok(Some(frame))
    }

    pub(super) fn discard_frames(&mut self, root: u32) {
        if self.views.is_empty() {
            return;
        }
        let mut pending = self.whole(root);
        while let Some(id) = pending.pop() {
            if let Some(frame) = self.views.get(&id).copied()
                && frame.element == id
            {
                self.views.remove(&id);
                self.views.remove(&frame.window);
                self.views.remove(&frame.document);
                pending.extend(self.whole(frame.document));
            }
        }
    }

    pub(super) fn indexed_frame(&mut self, window: u32, index: usize) -> Answer {
        let document = self.document_of(window)?;
        let element = self.frames(document).nth(index);
        let Some(element) = element else {
            return Ok(Value::Undefined);
        };
        Ok(self.frame(element)?.map(|frame| frame.window).into())
    }
}

pub(super) fn document(window: u32, _: &[Value]) -> Answer {
    dom(|dom| dom.document_of(window).map(Value::Object))
}

pub(super) fn length(window: u32, _: &[Value]) -> Answer {
    dom(|dom| Ok((dom.frames(dom.document_of(window)?).count() as f64).into()))
}

pub(super) fn parent(window: u32, _: &[Value]) -> Answer {
    dom(|dom| {
        let Some(frame) = dom.views.get(&window) else {
            return Ok(Value::Object(window));
        };
        Ok(dom.view(dom.top(frame.element)).into())
    })
}
