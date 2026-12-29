//! Regenerate the word dictionaries and automatic hyphenation patterns for dui-layout.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod hyphenation;
mod pins;
mod source;
mod words;

#[cfg(test)]
mod tests;

use source::Inputs;
use std::{
    env,
    ffi::OsString,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "usage: text-data (words | hyphenation) [--from DIR] [--check]";

// ECMAScript whitespace includes the BOM and excludes NEXT LINE.
fn whitespace(ch: char) -> bool {
    ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
}

#[derive(Debug, PartialEq)]
struct Options {
    group: Group,
    from: Option<PathBuf>,
    check: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    Words,
    Hyphenation,
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Options> {
    let group = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("words") => Group::Words,
        Some("hyphenation") => Group::Hyphenation,
        _ => return Err(USAGE.into()),
    };
    let mut from = None;
    let mut check = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--from") if from.is_none() => {
                let path = args
                    .next()
                    .filter(|s| !s.is_empty() && !s.as_encoded_bytes().starts_with(b"--"))
                    .ok_or(USAGE)?;
                from = Some(PathBuf::from(path));
            }
            Some("--check") if !check => check = true,
            _ => return Err(USAGE.into()),
        }
    }
    Ok(Options { group, from, check })
}

#[derive(Default)]
struct Packed {
    files: Vec<(String, Vec<u8>)>,
    notices: String,
    messages: Vec<String>,
}

impl Packed {
    fn add(&mut self, file: String, (bytes, notice, message): (Vec<u8>, String, String)) {
        self.files.push((file, bytes));
        self.notices.push_str(&notice);
        self.messages.push(message);
    }

    fn finish(mut self, out: &Path, check: bool) -> Result<Vec<String>> {
        self.files
            .push(("LICENSES.txt".into(), self.notices.into_bytes()));
        if !check {
            fs::create_dir_all(out)?;
        }
        let mut stale = Vec::new();
        for (name, bytes) in self.files {
            let path = out.join(name);
            let same = match fs::read(&path) {
                Ok(current) => current == bytes,
                Err(e) if e.kind() == ErrorKind::NotFound => false,
                Err(e) => return Err(format!("{}: {e}", path.display()).into()),
            };
            if !same {
                if check {
                    stale.push(path.display().to_string());
                } else {
                    fs::write(path, bytes)?;
                }
            }
        }
        if !stale.is_empty() {
            return Err(format!("missing or stale text data: {}", stale.join(", ")).into());
        }
        Ok(self.messages)
    }
}

fn generate(options: Options, root: &Path) -> Result<Vec<String>> {
    let inputs = Inputs::new(options.from);
    let mut data = Packed::default();
    // Validate the complete selected group before changing any checked-in file.
    let directory = match options.group {
        Group::Words => {
            data.notices = format!(
                "The word lists in this folder are made from the ICU of Chromium ({},\n\
                 Unicode-3.0, https://www.unicode.org/license.txt) by tools/check/examples/text-data.\n\
                 The notices at the start of each source file follow.\n",
                pins::ICU
            );
            for &(name, block, hash) in pins::WORDS {
                let text = inputs.read(&format!("{name}dict.txt"), hash)?;
                data.add(format!("{name}.bin"), words::pack(name, block, &text)?);
            }
            "words"
        }
        Group::Hyphenation => {
            data.notices = format!(
                "The hyphenation patterns in this folder are made from the hyph-utf8 collection\n\
                 (https://github.com/hyphenation/tex-hyphen, {}) by tools/check/examples/text-data.\n\
                 The notices at the start of each source file follow. Of a file under more than one license,\n\
                 this project uses the MIT license.\n",
                pins::TEX
            );
            for &(tag, name, hash) in pins::PATTERNS {
                let text = inputs.read(&format!("hyph-{name}.tex"), hash)?;
                data.add(format!("{tag}.txt"), hyphenation::pack(tag, name, &text)?);
            }
            "hyphenation"
        }
    };
    data.finish(&root.join(directory), options.check)
}

fn run() -> Result {
    let options = parse(env::args_os().skip(1))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/text");
    for line in generate(options, &root)? {
        println!("{line}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
