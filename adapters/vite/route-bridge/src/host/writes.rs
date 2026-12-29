//! The project's build runs in the project's folder, and leaves nothing there.
//!
//! Build plugins write files of their own, such as declarations or reports. This wraps the
//! functions of `node:fs` before a plugin loads. A write outside the temporary folder goes to a
//! copy of the path inside it, and a later read of that path finds it.
use crate::{call, get, js_string, object, set};
use js_sys::{Array, Function, Reflect, Uint8Array};
use std::cell::Cell;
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

    /// Replaces the paths in the arguments of a call.
    fn apply(&self, usage: Use, args: &Array) -> Result<(), JsValue> {
        let replace = |at: u32, change: &dyn Fn(&str) -> Result<Option<String>, JsValue>| {
            let given = args.get(at);
            let is_url = given.is_object() && get(&given, "href")?.is_string();
            // A number is a file that is already open.
            if !given.is_string() && !is_url && !given.is_instance_of::<Uint8Array>() {
                return Ok(());
            }
            let given = if is_url {
                self.from_url.call1(&JsValue::NULL, &given)?
            } else {
                js_string(&given)?.into()
            };
            if let Some(place) = change(&self.text("resolve", &[given])?)? {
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
            Use::Options(at, key) => by_flags(&crate::optional(&args.get(at), key)?, "w"),
            Use::Copy => replace(0, &read).and_then(|()| replace(1, &write)),
            Use::Move => replace(0, &change).and_then(|()| replace(1, &write)),
            Use::Link => replace(1, &write),
        }
    }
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
    let guard = std::rc::Rc::new(Guard {
        path,
        from_url: function(modules, "fileURLToPath")?,
        exists,
        stat: function(&fs, "statSync")?,
        mkdir: function(&fs, "mkdirSync")?,
        copy: function(&fs, "copyFileSync")?,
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
    Ok(())
}
