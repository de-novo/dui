//! Owns recognising a bundler command and its entry files.

use super::scripts::{command_basename, node_script, unwrap_runner_prefix};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Bundler {
    Browserify,
    Esbuild,
    Parcel,
    Rollup,
    Webpack,
}

/// The bundler that a command starts, directly or through `node`, and its arguments.
pub(super) fn identify_bundler(tokens: &[String]) -> Option<(Bundler, &[String])> {
    let command = unwrap_runner_prefix(tokens);
    let first = command.first()?;
    if let Some(bundler) = bundler_of(first) {
        return Some((bundler, &command[1..]));
    }
    if command_basename(first) != "node" {
        return None;
    }
    let (script, args) = node_script(command)?;
    Some((bundler_of(script)?, args))
}

fn bundler_of(program: &str) -> Option<Bundler> {
    const PACKAGES: [(&str, Bundler); 7] = [
        ("browserify", Bundler::Browserify),
        ("watchify", Bundler::Browserify),
        ("esbuild", Bundler::Esbuild),
        ("parcel", Bundler::Parcel),
        ("rollup", Bundler::Rollup),
        ("webpack", Bundler::Webpack),
        ("webpack-cli", Bundler::Webpack),
    ];
    let name = command_basename(program);
    let path = program.replace('\\', "/").to_ascii_lowercase();
    PACKAGES
        .iter()
        .find(|(package, _)| *package == name && *package != "webpack-cli")
        .or_else(|| {
            PACKAGES
                .iter()
                .find(|(package, _)| path.contains(&format!("node_modules/{package}/")))
        })
        .map(|(_, bundler)| *bundler)
}

fn skip_subarg_group(args: &[String], start: usize) -> usize {
    if args.get(start).map(String::as_str) != Some("[") {
        return start;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < args.len() {
        match args[i].as_str() {
            "[" => depth += 1,
            "]" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    args.len()
}

const BROWSERIFY_VALUE_FLAGS: &[&str] = &[
    "-o",
    "--outfile",
    "-t",
    "--transform",
    "-g",
    "--global-transform",
    "-p",
    "--plugin",
    "-r",
    "--require",
    "-x",
    "--external",
    "-i",
    "--ignore",
    "-u",
    "--exclude",
    "-s",
    "--standalone",
    "--extension",
    "--basedir",
    "--paths",
    "--im",
    "--insert-global-vars",
    "--igv",
];

const ESBUILD_VALUE_FLAGS: &[&str] = &[
    "--outfile",
    "--outdir",
    "--outbase",
    "--format",
    "--platform",
    "--target",
    "--loader",
    "--define",
    "--alias",
    "--external",
    "--inject",
    "--tsconfig",
    "--jsx",
    "--jsx-factory",
    "--jsx-fragment",
    "--jsx-import-source",
    "--banner",
    "--footer",
    "--public-path",
    "--entry-names",
    "--chunk-names",
    "--asset-names",
    "--main-fields",
    "--conditions",
    "--resolve-extensions",
    "--node-paths",
    "--out-extension",
    "--sourcemap",
    "--log-level",
    "--charset",
    "--supported",
    "--drop",
    "--pure",
    "--global-name",
    "--metafile",
    "--servedir",
    "--serve",
];

const PARCEL_VALUE_FLAGS: &[&str] = &[
    "--dist-dir",
    "--public-url",
    "--port",
    "--host",
    "--target",
    "--cache-dir",
    "--config",
    "--reporter",
    "--log-level",
];

const ROLLUP_VALUE_FLAGS: &[&str] = &[
    "-o",
    "--file",
    "-d",
    "--dir",
    "-f",
    "--format",
    "-c",
    "--config",
    "-p",
    "--plugin",
    "-e",
    "--external",
    "-n",
    "--name",
    "-g",
    "--globals",
    "-m",
    "--sourcemap",
    "--banner",
    "--footer",
    "--intro",
    "--outro",
    "--chunkFileNames",
    "--entryFileNames",
    "--assetFileNames",
    "--environment",
];

const WEBPACK_VALUE_FLAGS: &[&str] = &[
    "-o",
    "--output-path",
    "-c",
    "--config",
    "--config-name",
    "-m",
    "--mode",
    "-t",
    "--target",
    "-d",
    "--devtool",
    "--env",
    "--name",
    "--node-env",
    "--output-filename",
    "--output-public-path",
    "--stats",
    "--progress",
    "--port",
    "--host",
];

/// Flags whose value is the next word.
fn value_flags(bundler: Bundler) -> &'static [&'static str] {
    match bundler {
        Bundler::Browserify => BROWSERIFY_VALUE_FLAGS,
        Bundler::Esbuild => ESBUILD_VALUE_FLAGS,
        Bundler::Parcel => PARCEL_VALUE_FLAGS,
        Bundler::Rollup => ROLLUP_VALUE_FLAGS,
        Bundler::Webpack => WEBPACK_VALUE_FLAGS,
    }
}

/// The files that the arguments name as entries.
pub(super) fn extract_bundler_inputs(bundler: Bundler, args: &[String]) -> Vec<String> {
    let mut inputs = Vec::new();
    let mut i = usize::from(
        args.first()
            .is_some_and(|first| is_subcommand(bundler, first)),
    );
    while let Some(arg) = args.get(i) {
        i += 1;
        let entry_value = match bundler {
            Bundler::Browserify if matches!(arg.as_str(), "-e" | "--entry") => Some(args.get(i)),
            Bundler::Rollup if matches!(arg.as_str(), "-i" | "--input") => Some(args.get(i)),
            Bundler::Webpack if arg == "--entry" => Some(args.get(i)),
            _ => None,
        };
        if let Some(entry) = entry_value {
            // Without a value the flag is the last word.
            inputs.extend(entry.cloned());
            i += 1;
        } else if let Some(entry) = entry_prefix(bundler).and_then(|flag| arg.strip_prefix(flag)) {
            inputs.push(entry.to_owned());
        } else if arg.starts_with('-') {
            if value_flags(bundler).contains(&arg.as_str()) {
                i = match args.get(i).map(String::as_str) {
                    Some("[") if bundler == Bundler::Browserify => skip_subarg_group(args, i),
                    _ => i + 1,
                };
            }
        } else if bundler == Bundler::Esbuild
            && let Some((_, file)) = arg.split_once('=')
            && !file.is_empty()
        {
            inputs.push(file.to_owned());
        } else {
            inputs.push(arg.clone());
        }
    }
    inputs
}

fn is_subcommand(bundler: Bundler, word: &str) -> bool {
    match bundler {
        Bundler::Parcel => matches!(word, "build" | "serve" | "watch"),
        Bundler::Webpack => matches!(
            word,
            "build" | "bundle" | "b" | "serve" | "s" | "watch" | "w"
        ),
        Bundler::Browserify | Bundler::Esbuild | Bundler::Rollup => false,
    }
}

/// The flag that names an entry in the same word.
fn entry_prefix(bundler: Bundler) -> Option<&'static str> {
    match bundler {
        Bundler::Browserify | Bundler::Webpack => Some("--entry="),
        Bundler::Rollup => Some("--input="),
        Bundler::Esbuild => Some("--entry-points="),
        Bundler::Parcel => None,
    }
}
