//! IDL attributes that only show a content attribute (HTML standard, section 2.6.1).
use super::value::{Answer, Value};
use super::{address, dom, missing};

pub struct Rule {
    interface: &'static str,
    property: &'static str,
    pub attribute: &'static str,
    form: Form,
}
#[derive(Clone, Copy)]
enum Form {
    Text,
    /// Null without the attribute.
    Nullable,
    Flag,
    Address,
    /// The default of a signed integer.
    Integer(i32),
    /// The default of an integer that is not negative.
    Unsigned(u32),
    /// The answers without the attribute and for another word, and the known words.
    Words(&'static str, &'static str, &'static str),
}
use Form::{Address, Flag, Integer, Nullable, Text, Unsigned, Words};

/// `property=attribute` where the names differ.
const RULES: &[(&str, Form, &str)] = &[
    ("Element", Text, "id className=class slot"),
    (
        "Element",
        Nullable,
        "role ariaAtomic ariaAutoComplete ariaBrailleLabel ariaBrailleRoleDescription ariaBusy ariaChecked ariaColCount ariaColIndex ariaColIndexText ariaColSpan ariaCurrent ariaDescription ariaDisabled ariaExpanded ariaHasPopup ariaHidden ariaInvalid ariaKeyShortcuts ariaLabel ariaLevel ariaLive ariaModal ariaMultiLine ariaMultiSelectable ariaOrientation ariaPlaceholder ariaPosInSet ariaPressed ariaReadOnly ariaRelevant ariaRequired ariaRoleDescription ariaRowCount ariaRowIndex ariaRowIndexText ariaRowSpan ariaSelected ariaSetSize ariaSort ariaValueMax ariaValueMin ariaValueNow ariaValueText",
    ),
    ("HTMLElement", Text, "title lang accessKey=accesskey"),
    ("HTMLElement", Words("", "", "ltr rtl auto"), "dir"),
    (
        "HTMLAnchorElement",
        Text,
        "target download rel hreflang type charset coords name rev shape",
    ),
    (
        "HTMLAreaElement",
        Text,
        "alt coords shape target download rel",
    ),
    ("HTMLBaseElement", Text, "target"),
    (
        "HTMLBodyElement",
        Text,
        "link vLink=vlink aLink=alink background",
    ),
    ("HTMLBRElement", Text, "clear"),
    (
        "HTMLButtonElement",
        Text,
        "name value formTarget=formtarget",
    ),
    (
        "HTMLButtonElement",
        Flag,
        "autofocus disabled formNoValidate=formnovalidate",
    ),
    (
        "HTMLButtonElement",
        Words("submit", "submit", "submit reset button"),
        "type",
    ),
    ("HTMLCanvasElement", Unsigned(300), "width"),
    ("HTMLCanvasElement", Unsigned(150), "height"),
    ("HTMLDataElement", Text, "value"),
    ("HTMLDetailsElement", Flag, "open"),
    ("HTMLDetailsElement", Text, "name"),
    ("HTMLDialogElement", Flag, "open"),
    (
        "HTMLDivElement|HTMLParagraphElement|HTMLHeadingElement|HTMLLegendElement|HTMLTableCaptionElement",
        Text,
        "align",
    ),
    ("HTMLFieldSetElement", Flag, "disabled"),
    ("HTMLFieldSetElement", Text, "name"),
    ("HTMLFontElement", Text, "color face size"),
    (
        "HTMLFormElement",
        Text,
        "name target acceptCharset=accept-charset",
    ),
    ("HTMLFormElement", Flag, "noValidate=novalidate"),
    (
        "HTMLFormElement",
        Words("get", "get", "get post dialog"),
        "method",
    ),
    (
        "HTMLFormElement",
        Words(
            "application/x-www-form-urlencoded",
            "application/x-www-form-urlencoded",
            "application/x-www-form-urlencoded multipart/form-data text/plain",
        ),
        "enctype",
    ),
    ("HTMLHRElement", Text, "align color size width"),
    ("HTMLHRElement", Flag, "noShade=noshade"),
    ("HTMLHtmlElement", Text, "version"),
    (
        "HTMLIFrameElement",
        Text,
        "name srcdoc align scrolling frameBorder=frameborder width height allow",
    ),
    ("HTMLIFrameElement", Address, "src longDesc=longdesc"),
    ("HTMLIFrameElement", Flag, "allowFullscreen=allowfullscreen"),
    (
        "HTMLImageElement",
        Text,
        "alt srcset sizes useMap=usemap name align border",
    ),
    ("HTMLImageElement", Address, "src longDesc=longdesc lowsrc"),
    ("HTMLImageElement", Flag, "isMap=ismap"),
    ("HTMLImageElement", Unsigned(0), "hspace vspace"),
    (
        "HTMLImageElement|HTMLLinkElement|HTMLScriptElement|HTMLMediaElement",
        Words("\0", "anonymous", "anonymous use-credentials"),
        "crossOrigin=crossorigin",
    ),
    (
        "HTMLInputElement",
        Text,
        "accept align alt autocomplete dirName=dirname inputMode=inputmode max min name pattern placeholder step formTarget=formtarget useMap=usemap defaultValue=value",
    ),
    (
        "HTMLInputElement",
        Flag,
        "autofocus defaultChecked=checked disabled formNoValidate=formnovalidate multiple readOnly=readonly required",
    ),
    ("HTMLInputElement", Address, "src"),
    (
        "HTMLInputElement|HTMLTextAreaElement",
        Integer(-1),
        "maxLength=maxlength minLength=minlength",
    ),
    ("HTMLInputElement", Unsigned(20), "size"),
    (
        "HTMLInputElement",
        Words(
            "text",
            "text",
            "hidden text search tel url email password date month week time datetime-local number range color checkbox radio file submit image reset button",
        ),
        "type",
    ),
    ("HTMLLabelElement|HTMLOutputElement", Text, "htmlFor=for"),
    ("HTMLLIElement", Integer(0), "value"),
    ("HTMLLIElement", Text, "type"),
    (
        "HTMLLinkElement",
        Text,
        "rel media hreflang type charset rev target",
    ),
    ("HTMLLinkElement", Address, "href"),
    (
        "HTMLMapElement|HTMLSlotElement|HTMLParamElement|HTMLOutputElement",
        Text,
        "name",
    ),
    (
        "HTMLMediaElement",
        Flag,
        "autoplay controls loop defaultMuted=muted",
    ),
    ("HTMLMediaElement", Address, "src"),
    ("HTMLMediaElement", Text, "preload"),
    (
        "HTMLMetaElement",
        Text,
        "name content httpEquiv=http-equiv scheme",
    ),
    ("HTMLModElement|HTMLQuoteElement", Address, "cite"),
    ("HTMLModElement|HTMLTimeElement", Text, "dateTime=datetime"),
    ("HTMLOListElement", Flag, "reversed compact"),
    ("HTMLOListElement", Integer(1), "start"),
    ("HTMLOListElement|HTMLUListElement", Text, "type"),
    (
        "HTMLUListElement|HTMLDListElement|HTMLMenuElement",
        Flag,
        "compact",
    ),
    ("HTMLOptGroupElement", Flag, "disabled"),
    ("HTMLOptGroupElement", Text, "label"),
    (
        "HTMLOptionElement",
        Flag,
        "disabled defaultSelected=selected",
    ),
    ("HTMLParamElement", Text, "value type"),
    ("HTMLScriptElement", Address, "src"),
    ("HTMLScriptElement", Text, "type charset event htmlFor=for"),
    ("HTMLScriptElement", Flag, "defer"),
    ("HTMLSelectElement", Text, "name"),
    (
        "HTMLSelectElement",
        Flag,
        "autofocus disabled multiple required",
    ),
    ("HTMLSelectElement", Unsigned(0), "size"),
    ("HTMLSourceElement", Address, "src"),
    ("HTMLSourceElement", Text, "type srcset sizes media"),
    ("HTMLStyleElement", Text, "media type"),
    (
        "HTMLTableElement",
        Text,
        "align border frame rules summary width bgColor=bgcolor cellPadding=cellpadding cellSpacing=cellspacing",
    ),
    (
        "HTMLTableRowElement|HTMLTableSectionElement|HTMLTableColElement|HTMLTableCellElement",
        Text,
        "align ch=char chOff=charoff vAlign=valign",
    ),
    (
        "HTMLTableCellElement",
        Text,
        "axis height width headers bgColor=bgcolor abbr",
    ),
    ("HTMLTableCellElement", Flag, "noWrap=nowrap"),
    (
        "HTMLTableCellElement",
        Words("", "", "row col rowgroup colgroup"),
        "scope",
    ),
    (
        "HTMLTableCellElement",
        Unsigned(1),
        "colSpan=colspan rowSpan=rowspan",
    ),
    ("HTMLTableColElement", Unsigned(1), "span"),
    ("HTMLTableColElement", Text, "width"),
    ("HTMLTableRowElement", Text, "bgColor=bgcolor"),
    (
        "HTMLTextAreaElement",
        Text,
        "autocomplete dirName=dirname name placeholder wrap inputMode=inputmode",
    ),
    (
        "HTMLTextAreaElement",
        Flag,
        "autofocus disabled readOnly=readonly required",
    ),
    ("HTMLTextAreaElement", Unsigned(20), "cols"),
    ("HTMLTextAreaElement", Unsigned(2), "rows"),
    ("HTMLTrackElement", Address, "src"),
    ("HTMLTrackElement", Text, "srclang label"),
    ("HTMLTrackElement", Flag, "default"),
    ("HTMLVideoElement", Address, "poster"),
    ("HTMLVideoElement", Unsigned(0), "width height"),
    ("HTMLVideoElement", Flag, "playsInline=playsinline"),
];

thread_local! {
    static ALL: &'static [Rule] = Box::leak(all().into_boxed_slice());
}
fn all() -> Vec<Rule> {
    let mut all = Vec::new();
    for (interfaces, form, names) in RULES {
        for interface in interfaces.split('|') {
            for name in names.split(' ') {
                let (property, attribute) = name.split_once('=').unwrap_or((name, name));
                // `ariaLabel` shows `aria-label`.
                let attribute = match attribute.strip_prefix("aria") {
                    Some(rest) => format!("aria-{}", rest.to_ascii_lowercase()).leak(),
                    None => attribute,
                };
                all.push(Rule {
                    interface,
                    property,
                    attribute,
                    form: *form,
                });
            }
        }
    }
    all
}
pub fn rule(interface: &str, property: &str) -> Option<&'static Rule> {
    let own = |rule: &&Rule| rule.interface == interface && rule.property == property;
    ALL.with(|all| all.iter().find(own))
}

impl Rule {
    /// How the host converts a new value. See `members::Member`.
    pub fn argument(&self) -> &'static str {
        match self.form {
            Text | Address => "s",
            Words("\0", ..) | Nullable => "n",
            Words(..) => "s",
            Flag => "b",
            Integer(_) => "i",
            Unsigned(_) => "u",
        }
    }
    /// The number that an attribute with this rule gives.
    pub fn unsigned(&self, text: Option<&str>) -> Option<f64> {
        let Unsigned(other) = self.form else {
            return None;
        };
        let found = integer(text.unwrap_or_default());
        let found = found.filter(|n| (0.0..=f64::from(i32::MAX)).contains(n));
        // Canvas dimensions allow zero even though the defaults are positive.
        let zero = other == 0 || self.interface == "HTMLCanvasElement";
        Some((found.filter(|n| zero || *n > 0.0)).unwrap_or(f64::from(other)))
    }
}

impl Rule {
    /// The keyword that an attribute with this text stands for.
    pub fn word(&self, text: Option<&str>) -> String {
        let Words(absent, unknown, known) = self.form else {
            return String::new();
        };
        let Some(text) = text else {
            return absent.to_owned();
        };
        let text = text.to_ascii_lowercase();
        let own = known.split(' ').find(|word| *word == text);
        own.unwrap_or(unknown).to_owned()
    }
}

/// The integer that a text starts with (HTML standard, "rules for parsing integers").
pub fn integer(text: &str) -> Option<f64> {
    let text = text.trim_ascii_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit());
    let digits = &digits[..end.unwrap_or(digits.len())];
    Some(sign * digits.parse::<f64>().ok()?)
}

pub fn read(this: u32, rule: &Rule) -> Answer {
    let (value, base) = dom(|dom| {
        let value = dom.attribute(this, rule.attribute)?.map(str::to_owned);
        Ok::<_, String>((value, dom.base(this)))
    })?;
    let text = || value.clone().unwrap_or_default();
    Ok(match rule.form {
        Text => text().into(),
        Nullable => value.into(),
        Flag => value.is_some().into(),
        Address => match value.as_deref() {
            None | Some("") => "".into(),
            Some(text) => address::resolve(text, &base)?
                .unwrap_or_else(|| text.to_owned())
                .into(),
        },
        Integer(other) => {
            let found = integer(&text()).filter(|n| n.abs() <= f64::from(i32::MAX));
            found
                .filter(|n| other >= 0 || *n >= 0.0)
                .unwrap_or(f64::from(other))
                .into()
        }
        Unsigned(_) => rule.unsigned(value.as_deref()).unwrap_or_default().into(),
        Words("\0", ..) if value.is_none() => Value::Null,
        Words(..) => rule.word(value.as_deref()).into(),
    })
}

pub fn write(this: u32, rule: &Rule, value: &Value) -> Answer {
    let text = match (rule.form, value) {
        (Flag, Value::Bool(true)) => Some(String::new()),
        (Flag, _) | (_, Value::Null) => None,
        (Integer(-1), Value::Number(n)) if *n < 0.0 => {
            return Err("IndexSizeError: The value cannot be negative.".into());
        }
        (Unsigned(_), Value::Number(n)) if *n > f64::from(i32::MAX) => {
            return missing("a reflected number above 2147483647");
        }
        (_, Value::Number(n)) => Some(format!("{n}")),
        (_, other) => Some(other.text().to_owned()),
    };
    dom(|dom| {
        match text {
            Some(text) => dom.set_attribute(this, rule.attribute, text)?,
            None => dom.remove_attribute(this, rule.attribute)?,
        }
        Ok(Value::Undefined)
    })
}
