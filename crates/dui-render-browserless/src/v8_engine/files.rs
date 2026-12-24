//! The files a worker may read and write: only below the folders its own arguments name. Every
//! other path is refused with `EACCES`, so a page can reach no file of the machine by accident.

use super::bind::{Thrown, set_function, set_value, string, text, throw, uint8_array};
use super::state::host;
use std::{
    fs,
    io::{ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Files {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
}

impl Files {
    pub fn new(read: Vec<PathBuf>, write: Vec<PathBuf>) -> Self {
        let real = |paths: Vec<PathBuf>| {
            paths
                .into_iter()
                .filter_map(|path| path.canonicalize().ok())
                .collect()
        };
        Self {
            read: real(read),
            write: real(write),
        }
    }

    fn allows(roots: &[PathBuf], path: &Path) -> bool {
        let real = path.canonicalize().ok().or_else(|| {
            let parent = path.parent()?.canonicalize().ok()?;
            Some(parent.join(path.file_name()?))
        });
        real.is_some_and(|real| roots.iter().any(|root| real.starts_with(root)))
    }

    fn readable(&self, path: &Path) -> bool {
        Self::allows(&self.read, path) || Self::allows(&self.write, path)
    }

    fn writable(&self, path: &Path) -> bool {
        Self::allows(&self.write, path)
    }
}

/// Throws the error Node would, with its `code`, so that callers that look at `code` behave the
/// same.
fn throw_io(scope: &mut v8::PinScope<'_, '_>, error: &std::io::Error, path: &str) {
    let code = match error.kind() {
        ErrorKind::NotFound => "ENOENT",
        ErrorKind::PermissionDenied => "EACCES",
        ErrorKind::AlreadyExists => "EEXIST",
        ErrorKind::NotADirectory => "ENOTDIR",
        ErrorKind::IsADirectory => "EISDIR",
        ErrorKind::DirectoryNotEmpty => "ENOTEMPTY",
        _ => "EIO",
    };
    throw(
        scope,
        Thrown::Error,
        &format!("{code}: {error}, '{path}'"),
        Some(code),
    );
}

fn refuse(scope: &mut v8::PinScope<'_, '_>, path: &str) {
    throw(
        scope,
        Thrown::Error,
        &format!("EACCES: dui's sandbox allows no access to '{path}'"),
        Some("EACCES"),
    );
}

/// The path argument, if the sandbox lets the worker read it.
fn readable_path(
    scope: &mut v8::PinScope<'_, '_>,
    args: &v8::FunctionCallbackArguments<'_>,
) -> Option<String> {
    let path = text(scope, args.get(0));
    let allowed = host(scope).is_some_and(|host| host.files.readable(Path::new(&path)));
    if !allowed {
        refuse(scope, &path);
        return None;
    }
    Some(path)
}

fn read_file<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(path) = readable_path(scope, &args) else {
        return;
    };
    match fs::read(&path) {
        Ok(bytes) => {
            if let Some(array) = uint8_array(scope, bytes) {
                rv.set(array.into());
            }
        }
        Err(error) => throw_io(scope, &error, &path),
    }
}

/// `stat(path, follow)`: an object with the kind, size and times, or undefined when nothing is
/// there.
fn stat<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(path) = readable_path(scope, &args) else {
        return;
    };
    let follow = args.get(1).boolean_value(scope);
    let metadata = if follow {
        fs::metadata(&path)
    } else {
        fs::symlink_metadata(&path)
    };
    let metadata = match metadata {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return,
        Err(error) => return throw_io(scope, &error, &path),
    };
    let object = v8::Object::new(scope);
    let kind = if metadata.is_symlink() {
        "symlink"
    } else if metadata.is_dir() {
        "directory"
    } else if metadata.is_file() {
        "file"
    } else {
        "other"
    };
    let kind = string(scope, kind);
    set_value(scope, object, "kind", kind.into());
    let size = v8::Number::new(scope, metadata.len() as f64);
    set_value(scope, object, "size", size.into());
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |duration| duration.as_secs_f64() * 1000.0);
    let modified = v8::Number::new(scope, modified);
    set_value(scope, object, "mtimeMs", modified.into());
    rv.set(object.into());
}

fn read_dir<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(path) = readable_path(scope, &args) else {
        return;
    };
    let entries = match fs::read_dir(&path) {
        Ok(entries) => entries,
        Err(error) => return throw_io(scope, &error, &path),
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = match entry.file_type() {
            Ok(kind) if kind.is_symlink() => "symlink",
            Ok(kind) if kind.is_dir() => "directory",
            Ok(kind) if kind.is_file() => "file",
            _ => "other",
        };
        let pair = [string(scope, &name).into(), string(scope, kind).into()];
        names.push(v8::Array::new_with_elements(scope, &pair).into());
    }
    rv.set(v8::Array::new_with_elements(scope, &names).into());
}

fn real_path<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(path) = readable_path(scope, &args) else {
        return;
    };
    match fs::canonicalize(&path) {
        Ok(real) => rv.set(string(scope, &real.to_string_lossy()).into()),
        Err(error) => throw_io(scope, &error, &path),
    }
}

fn writable_path(
    scope: &mut v8::PinScope<'_, '_>,
    args: &v8::FunctionCallbackArguments<'_>,
) -> Option<String> {
    let path = text(scope, args.get(0));
    let allowed = host(scope).is_some_and(|host| host.files.writable(Path::new(&path)));
    if !allowed {
        refuse(scope, &path);
        return None;
    }
    Some(path)
}

fn write_file<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let Some(path) = writable_path(scope, &args) else {
        return;
    };
    let bytes =
        super::bind::bytes_of(args.get(1)).unwrap_or_else(|| text(scope, args.get(1)).into_bytes());
    if let Err(error) = fs::write(&path, bytes) {
        throw_io(scope, &error, &path);
    }
}

fn make_dir<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let Some(path) = writable_path(scope, &args) else {
        return;
    };
    let made = if args.get(1).boolean_value(scope) {
        fs::create_dir_all(&path)
    } else {
        fs::create_dir(&path)
    };
    if let Err(error) = made {
        throw_io(scope, &error, &path);
    }
}

fn rename<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let Some(from) = writable_path(scope, &args) else {
        return;
    };
    let to = text(scope, args.get(1));
    let allowed = host(scope).is_some_and(|host| host.files.writable(Path::new(&to)));
    if !allowed {
        return refuse(scope, &to);
    }
    if let Err(error) = fs::rename(&from, &to) {
        throw_io(scope, &error, &from);
    }
}

/// `write(fd, text or bytes)` to the process's own standard output or error.
fn write_stream<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let fd = super::bind::whole(args.get(0));
    let bytes =
        super::bind::bytes_of(args.get(1)).unwrap_or_else(|| text(scope, args.get(1)).into_bytes());
    let written = match fd {
        Some(1) => std::io::stdout()
            .write_all(&bytes)
            .and_then(|()| std::io::stdout().flush()),
        Some(2) => std::io::stderr().write_all(&bytes),
        _ => {
            return throw(
                scope,
                Thrown::Error,
                "EBADF: only standard output and error",
                Some("EBADF"),
            );
        }
    };
    if let Err(error) = written {
        throw_io(scope, &error, "stdout");
    }
}

/// `readInput(size)`: up to `size` bytes of standard input, blocking; empty at its end.
fn read_input<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let size = super::bind::whole(args.get(0))
        .unwrap_or(65_536)
        .min(1 << 24) as usize;
    let mut bytes = vec![0; size];
    match std::io::stdin().read(&mut bytes) {
        Ok(read) => {
            bytes.truncate(read);
            if let Some(array) = uint8_array(scope, bytes) {
                rv.set(array.into());
            }
        }
        Err(error) => throw_io(scope, &error, "stdin"),
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "readFile", read_file);
    set_function(scope, object, "stat", stat);
    set_function(scope, object, "readDir", read_dir);
    set_function(scope, object, "realPath", real_path);
    set_function(scope, object, "writeFile", write_file);
    set_function(scope, object, "makeDir", make_dir);
    set_function(scope, object, "rename", rename);
    set_function(scope, object, "write", write_stream);
    set_function(scope, object, "readInput", read_input);
}
