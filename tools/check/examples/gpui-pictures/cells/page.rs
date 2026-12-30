//! The reference and the baseline of a cell in Chrome.

use super::{STAGE, View, stage};
use crate::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use dui_chromium::Chrome;
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::Path};

/// What the elements of a reference have in a browser but not in a model.
const NEUTRAL: &str = ":where(ul, ol, menu, dl, dd, p, h1, h2, h3, h4, h5, h6, pre, blockquote, figure, hr, fieldset),
:where(button, input, textarea, select, legend) { margin: 0; padding: 0 }
:where(button, select, input) { box-sizing: content-box; text-align: inherit }
:where(table) { border-spacing: 0 }
:where(td, th) { padding: 0 }
:where(thead, tbody, tfoot, tr, td, th) { vertical-align: baseline }
:where(th) { font-weight: inherit; text-align: inherit }
:where(:root) { caret-animation: manual }";

/// Waits for fonts and pictures and stops the animations of scripts at their start.
const SETTLE: &str = "(async () => {
  await document.fonts.ready;
  for (const image of document.images) await image.decode().catch(() => 0);
  for (const animation of document.getAnimations()) {
    if (animation instanceof CSSTransition || animation instanceof CSSAnimation) continue;
    animation.pause();
    animation.currentTime = 0;
  }
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  return [...document.querySelectorAll('[style]')].map((node) => node.getAttribute('style'));
})()";

/// Text is grey on both sides: dui paints no subpixel text.
const ARGS: [&str; 5] = [
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--allow-file-access-from-files",
    "--mute-audio",
    "--disable-lcd-text",
];
const HIDDEN: &str = "--hide-scrollbars";
const CLASSIC: &str = "--disable-features=OverlayScrollbar";

/// PNGs of the stage, and the declarations of the reference that Chrome does not take.
#[derive(Clone, Debug)]
pub struct Shot {
    pub reference: Vec<u8>,
    pub baseline: Vec<u8>,
    pub dropped: Vec<String>,
}

#[derive(Clone)]
struct Picture {
    png: Vec<u8>,
    dropped: Vec<String>,
}

pub struct Browser {
    program: String,
    /// A page beside `assets`, so that a reference finds them where it names them.
    home: String,
    tabs: HashMap<bool, Tab>,
    /// Many cells share a baseline.
    taken: HashMap<(String, Setting), Picture>,
}

struct Tab {
    chrome: Chrome,
    session: String,
    frame: String,
    setting: Option<Setting>,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Setting {
    size: (u64, u64),
    dark: bool,
    classic: bool,
    normal_lines: bool,
}

impl Browser {
    pub fn start(program: &Path, out: &Path) -> Result<Self> {
        let pages = out.join("pages");
        fs::create_dir_all(&pages)?;
        let home = pages.join("home.html");
        fs::write(&home, "<!doctype html>")?;
        Ok(Self {
            program: program.to_str().ok_or("unreadable path of Chrome")?.into(),
            home: url::Url::from_file_path(&home)
                .map_err(|()| "the output folder has no address")?
                .into(),
            tabs: HashMap::new(),
            taken: HashMap::new(),
        })
    }

    pub fn shoot_all(&mut self, views: &[View]) -> Vec<std::result::Result<Shot, String>> {
        let shoot = |view| self.shoot(view).map_err(|error| error.to_string());
        views.iter().map(shoot).collect()
    }

    fn shoot(&mut self, view: &View) -> Result<Shot> {
        let setting = Setting {
            size: view.size,
            dark: view.spec["input"]["colorScheme"] == "dark",
            classic: view.spec["classic"] == true,
            normal_lines: view.normal_lines(),
        };
        let html = |key: &str| {
            let html = view.spec[key].as_str();
            html.ok_or_else(|| format!("missing {key}"))
        };
        let reference = self.picture(html("referenceHtml")?, setting)?;
        let baseline = self.picture(html("baselineHtml")?, setting)?;
        Ok(Shot {
            reference: reference.png,
            baseline: baseline.png,
            dropped: reference.dropped,
        })
    }

    fn picture(&mut self, html: &str, setting: Setting) -> Result<Picture> {
        let key = (page(html, setting.normal_lines), setting);
        if let Some(picture) = self.taken.get(&key) {
            return Ok(picture.clone());
        }
        // Chrome can end while it draws. The page then gets a second one.
        let picture = match self.take(&key.0, setting) {
            Err(_) => {
                self.tabs.remove(&setting.classic);
                self.take(&key.0, setting)?
            }
            Ok(picture) => picture,
        };
        self.taken.insert(key, picture.clone());
        Ok(picture)
    }

    fn take(&mut self, html: &str, setting: Setting) -> Result<Picture> {
        if !self.tabs.contains_key(&setting.classic) {
            let tab = Tab::open(&self.program, &self.home, setting.classic)?;
            self.tabs.insert(setting.classic, tab);
        }
        let tab = self.tabs.get_mut(&setting.classic).ok_or("missing tab")?;
        tab.set(setting)?;
        tab.take(html)
    }
}

impl Tab {
    fn open(program: &str, home: &str, classic: bool) -> Result<Self> {
        let mut args = ARGS.to_vec();
        args.push(if classic { CLASSIC } else { HIDDEN });
        let mut chrome = Chrome::start(program, &args)?;
        let session = chrome.open_tab()?;
        chrome.call(Some(&session), "Page.enable", json!({}))?;
        let opened = chrome.call(Some(&session), "Page.navigate", json!({ "url": home }))?;
        let frame = opened["frameId"]
            .as_str()
            .ok_or("missing frame")?
            .to_owned();
        let arrived = format!(
            "new Promise((done) => {{ const look = () => location.href === {} && document.readyState === 'complete' ? done(true) : setTimeout(look, 10); look(); }})",
            json!(home)
        );
        chrome.evaluate(&session, &arrived)?;
        Ok(Self {
            chrome,
            session,
            frame,
            setting: None,
        })
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        // The events of a page would pile up over thousands of pictures.
        self.chrome.take_events();
        Ok(self.chrome.call(Some(&self.session), method, params)?)
    }

    fn set(&mut self, setting: Setting) -> Result<()> {
        if self.setting == Some(setting) {
            return Ok(());
        }
        let (width, height) = setting.size;
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": false }),
        )?;
        let scheme = if setting.dark { "dark" } else { "light" };
        self.call(
            "Emulation.setEmulatedMedia",
            json!({ "features": [{ "name": "prefers-color-scheme", "value": scheme }] }),
        )?;
        self.setting = Some(setting);
        Ok(())
    }

    fn take(&mut self, html: &str) -> Result<Picture> {
        let frame = self.frame.clone();
        self.call(
            "Page.setDocumentContent",
            json!({ "frameId": frame, "html": html }),
        )?;
        let styles = self.chrome.evaluate(&self.session, SETTLE)?;
        let dropped = self.dropped(&styles)?;
        let (width, height) = STAGE;
        let shot = self.call(
            "Page.captureScreenshot",
            json!({ "format": "png", "clip": { "x": 0, "y": 0, "width": width, "height": height, "scale": 1 } }),
        )?;
        let png = STANDARD.decode(shot["data"].as_str().ok_or("missing picture")?)?;
        Ok(Picture { png, dropped })
    }

    /// The declarations of the page's `style` attributes that Chrome does not support. They
    /// would make a reference prove nothing.
    fn dropped(&mut self, styles: &Value) -> Result<Vec<String>> {
        let written: Vec<(&str, &str)> = styles
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(declarations)
            .collect();
        let ask = format!(
            "{}.filter(([name, value]) => !CSS.supports(name, value)).map((pair) => pair.join(': '))",
            json!(written)
        );
        let dropped = self.chrome.evaluate(&self.session, &ask)?;
        Ok(serde_json::from_value(dropped)?)
    }
}

/// The names and values of a `style` attribute, without `!important`.
pub(super) fn declarations(style: &str) -> Vec<(&str, &str)> {
    let (mut found, mut start, mut depth, mut quote) = (Vec::new(), 0, 0_usize, None);
    let mut escaped = false;
    for (at, sign) in style.char_indices().chain([(style.len(), ';')]) {
        if at < style.len() {
            if std::mem::take(&mut escaped) {
                continue;
            }
            match (sign, quote) {
                ('\\', _) => escaped = true,
                (_, Some(open)) if sign == open => quote = None,
                (_, Some(_)) => {}
                ('"' | '\'', None) => quote = Some(sign),
                ('(' | '[' | '{', None) => depth += 1,
                (')' | ']' | '}', None) => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if at < style.len() && (sign != ';' || depth > 0 || quote.is_some()) {
            continue;
        }
        let declaration = style.get(start..at).unwrap_or_default();
        if let Some((name, value)) = declaration.split_once(':') {
            let value = value.trim();
            let value = value.strip_suffix("!important").unwrap_or(value);
            found.push((name.trim(), value.trim()));
        }
        start = at + 1;
    }
    found
}

pub(super) fn page(html: &str, normal_lines: bool) -> String {
    let (width, height) = STAGE;
    let sans = stage::SANS;
    let lines = if normal_lines { "normal" } else { "24px" };
    // The initial family is the reader's own choice. Here it is the one of the stage.
    let html = html.replace("font-family: initial", &format!("font-family: {sans}"));
    format!(
        "<!doctype html><html><head><meta charset=utf-8><style>{NEUTRAL}</style><style>html{{font-family:{sans};line-height:{lines}}}html,body{{margin:0;padding:0;background:#fff;width:100%;height:100%}}.dui-overlay>*{{grid-area:1/1}}</style></head><body><div style=\"position:absolute;left:0;top:0;width:{width}px;height:{height}px;overflow:hidden;margin:0;padding:0;border:0;font-family:{sans};font-size:16px;line-height:{lines};color:#000\">{html}</div></body></html>"
    )
}
