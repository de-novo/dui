//! The document itself and the elements that it makes.
use super::attributes::qualified;
use super::lists::What;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, Dom, Object, WINDOW, custom, dom, tree};
use super::{
    missing,
    tree::{Element, HTML, Kind},
};

/// The interfaces of the HTML elements that have their own one, with their names.
const INTERFACES: &str = "Anchor:a Area:area Audio:audio Base:base Body:body BR:br Button:button \
    Canvas:canvas Data:data DataList:datalist Details:details Dialog:dialog Directory:dir Div:div \
    DList:dl Embed:embed FieldSet:fieldset Font:font Form:form Frame:frame FrameSet:frameset \
    Heading:h1,h2,h3,h4,h5,h6 Head:head HR:hr Html:html IFrame:iframe Image:img Input:input \
    Label:label Legend:legend LI:li Link:link Map:map Marquee:marquee Menu:menu Meta:meta \
    Meter:meter Mod:del,ins Object:object OList:ol OptGroup:optgroup Option:option Output:output \
    Paragraph:p Param:param Picture:picture Pre:listing,pre,xmp Progress:progress \
    Quote:blockquote,q Script:script Select:select Slot:slot Source:source Span:span Style:style \
    TableCaption:caption TableCell:th,td TableCol:col,colgroup Table:table Time:time \
    TableRow:tr TableSection:thead,tbody,tfoot Template:template TextArea:textarea Title:title \
    Track:track UList:ul Video:video";
/// HTML elements without members of their own.
const PLAIN: &str = " abbr acronym address article aside b basefont bdi bdo big center cite code \
    dd dfn dt em figcaption figure footer header hgroup i kbd main mark nav nobr noembed noframes \
    noscript plaintext rb rp rt rtc ruby s samp search section small strike strong sub summary sup \
    tt u var wbr ";

thread_local! {
    static NAMES: Vec<(&'static str, &'static str)> = INTERFACES
        .split_ascii_whitespace()
        .filter_map(|entry| entry.split_once(':'))
        .flat_map(|(interface, names)| {
            let interface: &'static str = format!("HTML{interface}Element").leak();
            names.split(',').map(move |name| (name, interface))
        })
        .collect();
}

pub fn interface(namespace: &str, name: &str) -> &'static str {
    match namespace {
        HTML => NAMES.with(|all| {
            let own = all.iter().find(|(own, _)| *own == name);
            own.map_or_else(
                || {
                    // A custom element is one without a definition.
                    if name.contains('-') || PLAIN.contains(&format!(" {name} ")) {
                        "HTMLElement"
                    } else {
                        "HTMLUnknownElement"
                    }
                },
                |(_, interface)| interface,
            )
        }),
        tree::SVG => svg(name),
        _ => "Element",
    }
}
/// jsdom has only some of the SVG interfaces. The others are `SVGElement` there and here.
fn svg(name: &str) -> &'static str {
    let mut chars = name.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    let wanted = match name {
        "svg" => "SVGSVGElement".to_owned(),
        _ => format!("SVG{}{}Element", first.unwrap_or_default(), chars.as_str()),
    };
    super::members::known(&wanted).unwrap_or("SVGElement")
}

fn node(value: &Value) -> u32 {
    value.object().unwrap_or_default()
}
impl Dom {
    pub fn make_element(&mut self, element: Element, owner: u32) -> u32 {
        self.make(Kind::Element(Box::new(element)), owner)
    }
    pub fn set_mode(&mut self, document: u32, mode: &'static str) {
        if let Some(Object::Node(node)) = self.objects.get_mut(document as usize)
            && let Kind::Document(own) = &mut node.kind
        {
            own.mode = mode;
        }
    }
    pub fn is_quirky(&self, node: u32) -> bool {
        let owner = self.node(node).map_or(DOCUMENT, |node| node.owner);
        matches!(self.node(owner).map(|n| &n.kind), Ok(Kind::Document(own)) if own.mode == "quirks")
    }
    pub fn head(&self, document: u32) -> Option<u32> {
        let root = self
            .root_element(document)
            .filter(|id| self.is(*id, "html"))?;
        self.elements(root).find(|id| self.is(*id, "head"))
    }
    pub fn body(&self, document: u32) -> Option<u32> {
        let root = self
            .root_element(document)
            .filter(|id| self.is(*id, "html"))?;
        self.elements(root)
            .find(|id| self.is(*id, "body") || self.is(*id, "frameset"))
    }
    fn title(&self, document: u32) -> Option<u32> {
        let root = self.root_element(document)?;
        if self.element(root).is_ok_and(|e| e.namespace == tree::SVG) {
            return self
                .elements(root)
                .find(|id| self.element(*id).is_ok_and(|e| e.name == "title"));
        }
        self.elements_below(document)
            .find(|id| self.is(*id, "title"))
    }
    fn adopt(&mut self, id: u32, owner: u32) -> Answer {
        if matches!(self.node(id)?.kind, Kind::Document(_)) {
            return Err("NotSupportedError: A document cannot be adopted.".into());
        }
        self.detach(id)?;
        self.own(id, owner)?;
        Ok(Value::Object(id))
    }
}
/// One text with its spaces joined, as titles and option texts show it.
pub fn collapsed(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

fn create(this: u32, a: &[Value]) -> Answer {
    let name = a[0].text();
    let first = name.chars().next().unwrap_or(' ');
    if !(first.is_ascii_alphabetic() || first == '_' || first == ':' || !first.is_ascii())
        || name.contains(|c: char| c.is_ascii_whitespace() || "/>\0".contains(c))
    {
        return Err(format!(
            "InvalidCharacterError: '{name}' is not a valid element name."
        ));
    }
    let name = name.to_ascii_lowercase();
    if let Some(made) = custom::make(&name, this)? {
        return Ok(Value::Object(made));
    }
    let element = Element::new(HTML, None, &name);
    dom(|dom| Ok(Value::Object(dom.make_element(element, this))))
}
fn create_ns(this: u32, a: &[Value]) -> Answer {
    let (namespace, prefix) = qualified(Some(a[0].text()), a[1].text())?;
    let local = a[1].text();
    let local = prefix
        .as_ref()
        .map_or(local, |prefix| &local[prefix.len() + 1..]);
    if namespace.as_deref() == Some(HTML)
        && prefix.is_none()
        && let Some(made) = custom::make(local, this)?
    {
        return Ok(Value::Object(made));
    }
    let element = Element::new(namespace.as_deref().unwrap_or_default(), prefix, local);
    dom(|dom| Ok(Value::Object(dom.make_element(element, this))))
}
fn make(this: u32, kind: Kind) -> Answer {
    dom(|dom| Ok(Value::Object(dom.make(kind, this))))
}
fn see(this: u32, read: fn(&Dom, u32) -> Option<u32>) -> Answer {
    dom(|dom| Ok(read(dom, this).into()))
}
fn live(this: u32, names: &'static [&'static str], attribute: &'static str) -> Answer {
    dom(|dom| Ok(Value::Object(dom.live(this, What::Html(names, attribute)))))
}
fn set_title(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let title = match (dom.title(this), dom.head(this)) {
            (Some(title), _) => title,
            (None, Some(head)) => {
                let title = dom.make_element(Element::new(HTML, None, "title"), this);
                dom.insert(head, title, None)?;
                title
            }
            (None, None) => return Ok(Value::Undefined),
        };
        let text =
            (!a[0].text().is_empty()).then(|| dom.make(Kind::Text(a[0].text().into()), this));
        dom.replace_all(title, text)?;
        Ok(Value::Undefined)
    })
}
fn set_body(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let new = node(&a[0]);
        if !(dom.is(new, "body") || dom.is(new, "frameset")) {
            return Err("HierarchyRequestError: The new body is no body element.".into());
        }
        match (dom.body(this), dom.root_element(this)) {
            (Some(old), _) if old == new => {}
            (Some(old), Some(root)) => dom.replace_child(root, new, old)?,
            (_, Some(root)) => dom.insert(root, new, None)?,
            (_, None) => {
                return Err("HierarchyRequestError: The document has no root element.".into());
            }
        }
        Ok(Value::Undefined)
    })
}
fn new_document(title: Option<&str>) -> Answer {
    dom(|dom| {
        let kind = Kind::Document(tree::Document::default());
        let id = dom.objects.len();
        dom.make(kind, id);
        dom.parse(id, "<!DOCTYPE html><html><head></head><body></body></html>")?;
        if let (Some(title), Some(head)) = (title, dom.head(id)) {
            let element = dom.make_element(Element::new(HTML, None, "title"), id);
            let text = dom.make(Kind::Text(title.to_owned()), id);
            dom.append_parsed(element, text)?;
            dom.append_parsed(head, element)?;
        }
        Ok(Value::Object(id))
    })
}
fn implementation(this: u32) -> Answer {
    dom(|dom| {
        let own = match dom.implementations.get(&this) {
            Some(own) => *own,
            None => dom.add(Object::Implementation(this)),
        };
        dom.implementations.insert(this, own);
        Ok(Value::Object(own))
    })
}
fn doctype(a: &[Value]) -> Answer {
    qualified(None, a[0].text())?;
    let parts = [0, 1, 2].map(|at| a[at].text().to_owned());
    make(DOCUMENT, Kind::Doctype(parts))
}

/// HTML standard, "limited to only non-negative numbers": a greater number counts as 0.
fn set_size(image: u32, name: &str, value: &Value) -> Answer {
    let value = value.number();
    let value = if value > f64::from(i32::MAX) {
        0.0
    } else {
        value
    };
    dom(|dom| dom.set_attribute(image, name, value.to_string()))?;
    Ok(Value::Undefined)
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Document", "createElement", "s*", Call, create),
    Member("Document", "createElementNS", "ns*", Call, create_ns),
    Member("Document", "createTextNode", "s", Call, |this, a| make(this, Kind::Text(a[0].text().into()))),
    Member("Document", "createComment", "s", Call, |this, a| make(this, Kind::Comment(a[0].text().into()))),
    Member("Document", "createDocumentFragment", "", Call, |this, _| make(this, Kind::Fragment)),
    Member("Document", "importNode", "oB", Call, |this, a| dom(|dom| Ok(Value::Object(dom.clone_node(node(&a[0]), a[1].is_true(), this)?)))),
    Member("Document", "adoptNode", "o", Call, |this, a| dom(|dom| dom.adopt(node(&a[0]), this))),
    Member("Document", "documentElement", "", Get, |this, _| see(this, Dom::root_element)),
    Member("Document", "head", "", Get, |this, _| see(this, Dom::head)),
    Member("Document", "body", "", Get, |this, _| see(this, Dom::body)),
    Member("Document", "body", "o", Set, set_body),
    Member("Document", "doctype", "", Get, |this, _| see(this, |dom, id| dom.children(id).find(|id| matches!(dom.node(*id).map(|n| &n.kind), Ok(Kind::Doctype(_)))))),
    Member("Document", "defaultView", "", Get, |this, _| Ok((this == DOCUMENT).then_some(WINDOW).into())),
    Member("Document", "title", "", Get, |this, _| dom(|dom| Ok(dom.title(this).map_or(String::new(), |id| collapsed(&dom.own_text(id))).into()))),
    Member("Document", "title", "s", Set, set_title),
    Member("Document", "dir", "", Get, |this, _| dom(|dom| Ok(dom.root_element(this).and_then(|id| dom.attribute(id, "dir").ok()?).unwrap_or_default().into()))),
    Member("Document", "adoptedStyleSheets", "", Get, super::rules::adopted),
    Member("Document", "adoptedStyleSheets", "l", Set, super::rules::adopt),
    Member("Document", "readyState", "", Get, |_, _| Ok("complete".into())),
    Member("Document", "currentScript", "", Get, |_, _| Ok(Value::Null)),
    Member("Document", "compatMode", "", Get, |this, _| dom(|dom| Ok(if dom.is_quirky(this) { "BackCompat" } else { "CSS1Compat" }.into()))),
    Member("Document", "contentType", "", Get, |_, _| Ok("text/html".into())),
    Member("Document", "characterSet", "", Get, |_, _| Ok("UTF-8".into())),
    Member("Document", "charset", "", Get, |_, _| Ok("UTF-8".into())),
    Member("Document", "inputEncoding", "", Get, |_, _| Ok("UTF-8".into())),
    Member("Document", "URL", "", Get, |this, _| dom(|dom| Ok(if this == DOCUMENT { dom.address.href() } else { "about:blank" }.into()))),
    Member("Document", "documentURI", "", Get, |this, _| dom(|dom| Ok(if this == DOCUMENT { dom.address.href() } else { "about:blank" }.into()))),
    Member("Document", "referrer", "", Get, |_, _| Ok("".into())),
    Member("Document", "hidden", "", Get, |this, _| Ok((this != DOCUMENT).into())),
    Member("Document", "visibilityState", "", Get, |this, _| Ok(if this == DOCUMENT { "visible" } else { "hidden" }.into())),
    Member("Document", "implementation", "", Get, |this, _| implementation(this)),
    Member("Document", "forms", "", Get, |this, _| live(this, &["form"], "")),
    Member("Document", "images", "", Get, |this, _| live(this, &["img"], "")),
    Member("Document", "scripts", "", Get, |this, _| live(this, &["script"], "")),
    Member("Document", "embeds", "", Get, |this, _| live(this, &["embed"], "")),
    Member("Document", "plugins", "", Get, |this, _| live(this, &["embed"], "")),
    Member("Document", "links", "", Get, |this, _| live(this, &["a", "area"], "href")),
    Member("Document", "anchors", "", Get, |this, _| live(this, &["a"], "name")),
    Member("Document", "styleSheets", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Sheets))))),
    Member("Document", "getElementsByName", "s", Call, |this, a| dom(|dom| Ok(Value::Object(dom.live(this, What::Name(a[0].text().to_owned())))))),
    Member("Document", "clear", "", Call, |_, _| Ok(Value::Undefined)),
    Member("Document", "", "", New, |_, _| missing("Document constructor")),
    Member("DOMImplementation", "createHTMLDocument", "S", Call, |_, a| new_document(if let Value::Text(title) = &a[0] { Some(title) } else { None })),
    Member("DOMImplementation", "createDocumentType", "sss", Call, |_, a| doctype(a)),
    Member("DOMImplementation", "hasFeature", "", Call, |_, _| Ok(true.into())),
    Member("DOMParser", "", "", New, |_, _| dom(|dom| Ok(Value::Object(dom.add(Object::Plain("DOMParser")))))),
    Member("DOMParser", "parseFromString", "ss", Call, |_, a| {
        if a[1].text() != "text/html" { return missing(&format!("DOMParser for {}", a[1].text())); }
        dom(|dom| {
            let id = dom.objects.len();
            dom.make(Kind::Document(tree::Document::default()), id);
            dom.parse(id, a[0].text())?;
            Ok(Value::Object(id))
        })
    }),
    // Nothing plays here, so no element has an error, and no page can make one.
    Member("HTMLMediaElement", "error", "", Get, |_, _| Ok(Value::Null)),
    Member("MediaError", "", "", New, |_, _| Err("TypeError: Illegal constructor".into())),
    Member("HTMLImageElement", "width", "u", Set, |this, a| set_size(this, "width", &a[0])),
    Member("HTMLImageElement", "height", "u", Set, |this, a| set_size(this, "height", &a[0])),
    Member("Image", "", "UU", New, |_, a| dom(|dom| {
        let id = dom.make_element(Element::new(HTML, None, "img"), DOCUMENT);
        for (name, value) in ["width", "height"].iter().zip(a) {
            if let Value::Number(value) = value { dom.set_attribute(id, name, value.to_string())?; }
        }
        Ok(Value::Object(id))
    })),
];
