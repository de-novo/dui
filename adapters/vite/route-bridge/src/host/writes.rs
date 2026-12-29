//! The project's build runs in the project's folder, and leaves nothing there.
//!
//! Build plugins write files of their own, such as declarations or reports. This wraps the
//! functions of `node:fs` before a plugin loads. A write outside the temporary folder goes to a
//! copy of the path inside it, and a later read of that path finds it.
use crate::{call, get, js_string, object, set};
use js_sys::{Array, Function, Reflect, Uint8Array};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// The order in which Vite tries the ends of a name.
const EXTENSIONS: [&str; 7] = [".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];

thread_local! {
    static GUARD: RefCell<Option<Rc<Guard>>> = const { RefCell::new(None) };
}
use wasm_bindgen::prelude::*;

/// What a function does with the path in its first argument.
#[derive(Clone, Copy)]
enum Use {
    Read,
    /// Makes a new file or folder.
    Write,
    /// Changes or removes what is there.
    Change,
    /// The flags decide. They are the second argument.
    Open,
    /// The same, with the flags in the options at this place, and a new file without them.
    Options(u32, &'static str),
    /// Reads the first path and writes the second.
    Copy,
    /// Removes the first path and writes the second.
    Move,
    /// Writes the second path. The first is only text.
    Link,
}

const FUNCTIONS: [(&str, Use); 27] = [
    ("access", Use::Read),
    ("exists", Use::Read),
    ("lstat", Use::Read),
    ("readFile", Use::Read),
    ("readdir", Use::Read),
    ("stat", Use::Read),
    ("createReadStream", Use::Read),
    ("mkdir", Use::Write),
    ("mkdtemp", Use::Write),
    ("appendFile", Use::Change),
    ("chmod", Use::Change),
    ("chown", Use::Change),
    ("lchown", Use::Change),
    ("lutimes", Use::Change),
    ("rm", Use::Change),
    ("rmdir", Use::Change),
    ("truncate", Use::Change),
    ("unlink", Use::Change),
    ("utimes", Use::Change),
    ("open", Use::Open),
    ("createWriteStream", Use::Options(1, "flags")),
    ("writeFile", Use::Options(2, "flag")),
    ("copyFile", Use::Copy),
    ("cp", Use::Copy),
    ("link", Use::Copy),
    ("rename", Use::Move),
    ("symlink", Use::Link),
];

/// The unwrapped functions, and the folders.
struct Guard {
    path: JsValue,
    from_url: Function,
    exists: Function,
    stat: Function,
    mkdir: Function,
    copy: Function,
    read_file: Function,
    scratch: String,
    project: [String; 2],
    temporary: String,
    /// Whether a file was written to the temporary folder instead. Until then a read is free.
    is_used: Cell<bool>,
}

impl Guard {
    fn text(&self, function: &str, args: &[JsValue]) -> Result<String, JsValue> {
        js_string(&call(&self.path, function, args)?)
    }

    fn is_inside(&self, folder: &str, path: &str) -> Result<bool, JsValue> {
        let way = self.text("relative", &[folder.into(), path.into()])?;
        let is_absolute = call(&self.path, "isAbsolute", &[way.as_str().into()])?.is_truthy();
        let leaves = way == ".." || way.starts_with("../") || way.starts_with("..\\");
        Ok(!is_absolute && !leaves)
    }

    /// The place in the temporary folder that stands for `path`. None when the path may be used.
    fn place(&self, path: &str) -> Result<Option<String>, JsValue> {
        if self.is_inside(&self.scratch, path)? {
            return Ok(None);
        }
        let mut is_project = false;
        for folder in &self.project {
            is_project |= self.is_inside(folder, path)?;
        }
        // Vite puts its bundled configuration here, loads it as a module and removes it.
        let is_vite = path.replace('\\', "/").contains("/node_modules/.vite-temp");
        let is_free = path.starts_with("/dev/") || self.is_inside(&self.temporary, path)?;
        if is_vite || !is_project && is_free {
            return Ok(None);
        }
        let name = path.replace(':', "");
        let place = [&self.scratch, "written", &name].map(JsValue::from);
        self.text("join", &place).map(Some)
    }

    fn is_there(&self, path: &str) -> Result<bool, JsValue> {
        Ok(self.exists.call1(&JsValue::NULL, &path.into())?.is_truthy())
    }

    fn is_folder(&self, path: &str) -> Result<bool, JsValue> {
        let facts = self.stat.call1(&JsValue::NULL, &path.into())?;
        Ok(call(&facts, "isDirectory", &[])?.is_truthy())
    }

    fn make_folder(&self, path: &str) -> Result<(), JsValue> {
        let options = object(&[("recursive", JsValue::TRUE)])?;
        self.mkdir.call2(&JsValue::NULL, &path.into(), &options)?;
        Ok(())
    }

    fn read(&self, path: &str) -> Result<Option<String>, JsValue> {
        if !self.is_used.get() {
            return Ok(None);
        }
        let Some(place) = self.place(path)? else {
            return Ok(None);
        };
        // A folder with a written file in it does not hide the other files of the project.
        let is_used =
            self.is_there(&place)? && (!self.is_folder(&place)? || !self.is_there(path)?);
        Ok(is_used.then_some(place))
    }

    fn write(&self, path: &str, keeps_content: bool) -> Result<Option<String>, JsValue> {
        let Some(place) = self.place(path)? else {
            return Ok(None);
        };
        self.is_used.set(true);
        self.make_folder(&self.text("dirname", &[place.as_str().into()])?)?;
        if keeps_content && !self.is_there(&place)? && self.is_there(path)? {
            if self.is_folder(path)? {
                self.make_folder(&place)?;
            } else {
                self.copy
                    .call2(&JsValue::NULL, &path.into(), &place.as_str().into())?;
            }
        }
        Ok(Some(place))
    }

    /// The redirected file that stands for `path`.
    fn file(&self, path: &str) -> Result<Option<String>, JsValue> {
        if !self.is_used.get() {
            return Ok(None);
        }
        let place = self.place(path)?;
        let is_file =
            |place: &String| Ok::<_, JsValue>(self.is_there(place)? && !self.is_folder(place)?);
        place
            .map(|place| Ok(is_file(&place)?.then_some(place)))
            .transpose()
            .map(Option::flatten)
    }

    fn find(&self, id: &str, importer: Option<&str>) -> Result<Option<String>, JsValue> {
        if !self.is_used.get() {
            return Ok(None);
        }
        let (name, query) = id.split_at(id.find('?').unwrap_or(id.len()));
        let mut starts = Vec::new();
        if name.starts_with('.') {
            let Some(importer) = importer else {
                return Ok(None);
            };
            let importer = importer.split('?').next().unwrap_or(importer);
            let folder = self.text("dirname", &[importer.into()])?;
            starts.push(self.text("resolve", &[folder.into(), name.into()])?);
        } else if call(&self.path, "isAbsolute", &[name.into()])?.is_truthy() {
            // Vite also takes `/src/a.ts` as a path from the root of the project.
            let below = self.text("join", &[self.project[0].as_str().into(), name.into()])?;
            starts.extend([name.to_owned(), below]);
        }
        for start in starts {
            for middle in ["", "/index"] {
                for end in std::iter::once("").chain(EXTENSIONS) {
                    let path = format!("{start}{middle}{end}");
                    if self.is_there(&path)? && !self.is_folder(&path)? {
                        return Ok(None);
                    }
                    if self.file(&path)?.is_some() {
                        return Ok(Some(path + query));
                    }
                }
            }
        }
        Ok(None)
    }

    fn source(&self, id: &str) -> Result<Option<String>, JsValue> {
        // Vite reads other files, such as pictures, through `node:fs`.
        if !EXTENSIONS
            .iter()
            .chain(&[".css"])
            .any(|end| id.ends_with(end))
        {
            return Ok(None);
        }
        let Some(place) = self.file(id)? else {
            return Ok(None);
        };
        let text = self
            .read_file
            .call2(&JsValue::NULL, &place.into(), &"utf8".into())?;
        Ok(text.as_string())
    }

    /// The absolute path in an argument. A number is a file that is already open.
    fn path_of(&self, given: &JsValue) -> Result<Option<String>, JsValue> {
        let is_url = given.is_object() && get(given, "href")?.is_string();
        let given = if is_url {
            self.from_url.call1(&JsValue::NULL, given)?
        } else if given.is_string() || given.is_instance_of::<Uint8Array>() {
            js_string(given)?.into()
        } else {
            return Ok(None);
        };
        self.text("resolve", &[given]).map(Some)
    }

    /// Replaces the paths in the arguments of a call.
    fn apply(&self, usage: Use, args: &Array) -> Result<(), JsValue> {
        let replace = |at: u32, change: &dyn Fn(&str) -> Result<Option<String>, JsValue>| {
            if let Some(path) = self.path_of(&args.get(at))?
                && let Some(place) = change(&path)?
            {
                args.set(at, place.into());
            }
            Ok::<(), JsValue>(())
        };
        let read = |path: &str| self.read(path);
        let write = |path: &str| self.write(path, false);
        let change = |path: &str| self.write(path, true);
        let by_flags = |flags: &JsValue, without: &str| {
            let flags = flags.as_string().or_else(|| {
                // Numbers have other names on each system. Only 0 surely reads and nothing else.
                let number = flags.as_f64()?;
                Some(if number == 0.0 { "r" } else { "r+" }.into())
            });
            match flags.as_deref().unwrap_or(without) {
                "r" | "rs" | "sr" => replace(0, &read),
                "w" | "wx" | "xw" => replace(0, &write),
                _ => replace(0, &change),
            }
        };
        match usage {
            Use::Read => replace(0, &read),
            Use::Write => replace(0, &write),
            Use::Change => replace(0, &change),
            Use::Open => by_flags(&args.get(1), "r"),
            Use::Options(at, key) => {
                // Text here is an encoding.
                let options = args.get(at);
                let options = if options.is_object() {
                    get(&options, key)?
                } else {
                    JsValue::UNDEFINED
                };
                by_flags(&options, "w")
            }
            Use::Copy => replace(0, &read).and_then(|()| replace(1, &write)),
            Use::Move => replace(0, &change).and_then(|()| replace(1, &write)),
            Use::Link => replace(1, &write),
        }
    }
}

/// The path that an import means when only the build wrote the file.
pub(crate) fn find(id: &str, importer: Option<&str>) -> Result<Option<String>, JsValue> {
    let guard = GUARD.with_borrow(Clone::clone);
    guard.map_or(Ok(None), |guard| guard.find(id, importer))
}

/// The text of a source that the build wrote.
pub(crate) fn source(id: &str) -> Result<Option<String>, JsValue> {
    let guard = GUARD.with_borrow(Clone::clone);
    guard.map_or(Ok(None), |guard| guard.source(id))
}

/// Keeps what the build writes inside `scratch`. The caller then updates the named exports of
/// `node:fs`, before it loads anything of the project.
#[wasm_bindgen(js_name=keepWrites)]
pub fn keep_writes(modules: &JsValue, project: &str, scratch: &str) -> Result<(), JsValue> {
    let fs = get(modules, "fs")?;
    let promises = get(&fs, "promises")?;
    let function = |owner: &JsValue, key: &str| get(owner, key)?.dyn_into::<Function>();
    let real = js_string(&call(&fs, "realpathSync", &[project.into()])?)?;
    let exists = function(&fs, "existsSync")?;
    let path = get(modules, "path")?;
    let written = call(&path, "join", &[scratch.into(), "written".into()])?;
    let is_used = exists.call1(&JsValue::NULL, &written)?.is_truthy();
    let guard = Rc::new(Guard {
        path,
        from_url: function(modules, "fileURLToPath")?,
        exists,
        stat: function(&fs, "statSync")?,
        mkdir: function(&fs, "mkdirSync")?,
        copy: function(&fs, "copyFileSync")?,
        read_file: function(&fs, "readFileSync")?,
        scratch: scratch.into(),
        project: [project.into(), real],
        temporary: js_string(&call(modules, "tmpdir", &[])?)?,
        is_used: Cell::new(is_used),
    });
    let wrap = Function::new_with_args(
        "original, place",
        "return Object.defineProperties(function (...given) {
            place(given);
            return Reflect.apply(original, this, given);
        }, Object.getOwnPropertyDescriptors(original));",
    );
    for (name, usage) in FUNCTIONS {
        let guard = guard.clone();
        let place = Closure::<dyn Fn(Array) -> Result<(), JsValue>>::own(move |given: Array| {
            guard.apply(usage, &given)
        })
        .into_js_value();
        for (owner, key) in [
            (&fs, name.to_owned()),
            (&fs, format!("{name}Sync")),
            (&promises, name.to_owned()),
        ] {
            let original = Reflect::get(owner, &key.as_str().into())?;
            if original.is_function() {
                let wrapped = wrap.call2(&JsValue::NULL, &original, &place)?;
                set(owner, &key, &wrapped)?;
            }
        }
    }
    GUARD.set(Some(guard));
    Ok(())
}
