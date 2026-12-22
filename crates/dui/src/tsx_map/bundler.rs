//! Owns recognising a bundler command and its entry files.

use super::scripts::{command_basename, unwrap_runner_prefix};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Bundler {
    Browserify,
    Esbuild,
    Parcel,
    Rollup,
    Webpack,
}

pub(super) fn identify_bundler(tokens: &[String]) -> Option<(Bundler, &[String])> {
    let rest = unwrap_runner_prefix(tokens);
    let first = rest.first()?;
    let classify = |raw: &str| -> Option<Bundler> {
        let lower_path = raw.replace('\\', "/").to_ascii_lowercase();
        let base = command_basename(raw);
        match base.as_str() {
            "browserify" | "watchify" => return Some(Bundler::Browserify),
            "esbuild" => return Some(Bundler::Esbuild),
            "parcel" => return Some(Bundler::Parcel),
            "rollup" => return Some(Bundler::Rollup),
            "webpack" => return Some(Bundler::Webpack),
            _ => {}
        }
        if lower_path.contains("node_modules/browserify/")
            || lower_path.contains("node_modules/watchify/")
        {
            Some(Bundler::Browserify)
        } else if lower_path.contains("node_modules/esbuild/") {
            Some(Bundler::Esbuild)
        } else if lower_path.contains("node_modules/parcel/") {
            Some(Bundler::Parcel)
        } else if lower_path.contains("node_modules/rollup/") {
            Some(Bundler::Rollup)
        } else if lower_path.contains("node_modules/webpack/")
            || lower_path.contains("node_modules/webpack-cli/")
        {
            Some(Bundler::Webpack)
        } else {
            None
        }
    };
    if let Some(bundler) = classify(first) {
        return Some((bundler, &rest[1..]));
    }
    if command_basename(first) == "node" {
        let mut idx = 1;
        while idx < rest.len() {
            let tok = &rest[idx];
            if matches!(tok.as_str(), "-r" | "--require" | "--loader" | "--import") {
                idx += 2;
            } else if tok.starts_with('-') {
                idx += 1;
            } else {
                break;
            }
        }
        let script = rest.get(idx)?;
        let bundler = classify(script)?;
        return Some((bundler, &rest[idx + 1..]));
    }
    None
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

fn bundler_skip_value_flag(bundler: Bundler, flag: &str) -> bool {
    match bundler {
        Bundler::Browserify => matches!(
            flag,
            "-o" | "--outfile"
                | "-t"
                | "--transform"
                | "-g"
                | "--global-transform"
                | "-p"
                | "--plugin"
                | "-r"
                | "--require"
                | "-x"
                | "--external"
                | "-i"
                | "--ignore"
                | "-u"
                | "--exclude"
                | "-s"
                | "--standalone"
                | "--extension"
                | "--basedir"
                | "--paths"
                | "--im"
                | "--insert-global-vars"
                | "--igv"
        ),
        Bundler::Esbuild => matches!(
            flag,
            "--outfile"
                | "--outdir"
                | "--outbase"
                | "--format"
                | "--platform"
                | "--target"
                | "--loader"
                | "--define"
                | "--alias"
                | "--external"
                | "--inject"
                | "--tsconfig"
                | "--jsx"
                | "--jsx-factory"
                | "--jsx-fragment"
                | "--jsx-import-source"
                | "--banner"
                | "--footer"
                | "--public-path"
                | "--entry-names"
                | "--chunk-names"
                | "--asset-names"
                | "--main-fields"
                | "--conditions"
                | "--resolve-extensions"
                | "--node-paths"
                | "--out-extension"
                | "--sourcemap"
                | "--log-level"
                | "--charset"
                | "--supported"
                | "--drop"
                | "--pure"
                | "--global-name"
                | "--metafile"
                | "--servedir"
                | "--serve"
        ),
        Bundler::Parcel => matches!(
            flag,
            "--dist-dir"
                | "--public-url"
                | "--port"
                | "--host"
                | "--target"
                | "--cache-dir"
                | "--config"
                | "--reporter"
                | "--log-level"
        ),
        Bundler::Rollup => matches!(
            flag,
            "-o" | "--file"
                | "-d"
                | "--dir"
                | "-f"
                | "--format"
                | "-c"
                | "--config"
                | "-p"
                | "--plugin"
                | "-e"
                | "--external"
                | "-n"
                | "--name"
                | "-g"
                | "--globals"
                | "-m"
                | "--sourcemap"
                | "--banner"
                | "--footer"
                | "--intro"
                | "--outro"
                | "--chunkFileNames"
                | "--entryFileNames"
                | "--assetFileNames"
                | "--environment"
        ),
        Bundler::Webpack => matches!(
            flag,
            "-o" | "--output-path"
                | "-c"
                | "--config"
                | "--config-name"
                | "-m"
                | "--mode"
                | "-t"
                | "--target"
                | "-d"
                | "--devtool"
                | "--env"
                | "--name"
                | "--node-env"
                | "--output-filename"
                | "--output-public-path"
                | "--stats"
                | "--progress"
                | "--port"
                | "--host"
        ),
    }
}

pub(super) fn extract_bundler_inputs(bundler: Bundler, args: &[String]) -> Vec<String> {
    let mut inputs = Vec::new();
    let mut i = 0;
    if let Some(first) = args.first() {
        let is_subcommand = match bundler {
            Bundler::Parcel => matches!(first.as_str(), "build" | "serve" | "watch"),
            Bundler::Webpack => matches!(
                first.as_str(),
                "build" | "bundle" | "b" | "serve" | "s" | "watch" | "w"
            ),
            Bundler::Browserify | Bundler::Esbuild | Bundler::Rollup => false,
        };
        if is_subcommand {
            i = 1;
        }
    }
    while i < args.len() {
        let arg = &args[i];
        let explicit_entry = match bundler {
            Bundler::Browserify => {
                if matches!(arg.as_str(), "-e" | "--entry") {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--entry=")
                }
            }
            Bundler::Rollup => {
                if matches!(arg.as_str(), "-i" | "--input") {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--input=")
                }
            }
            Bundler::Webpack => {
                if arg == "--entry" {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--entry=")
                }
            }
            Bundler::Esbuild => arg.strip_prefix("--entry-points="),
            Bundler::Parcel => None,
        };
        if let Some(entry) = explicit_entry {
            inputs.push(entry.to_owned());
            i += 1;
            continue;
        }
        if arg == "--" {
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            if !arg.contains('=') && bundler_skip_value_flag(bundler, arg) {
                i += 1;
                if matches!(bundler, Bundler::Browserify)
                    && args.get(i).map(String::as_str) == Some("[")
                {
                    i = skip_subarg_group(args, i);
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        if matches!(bundler, Bundler::Esbuild)
            && let Some((_, rhs)) = arg.split_once('=')
            && !rhs.is_empty()
        {
            inputs.push(rhs.to_owned());
        } else {
            inputs.push(arg.clone());
        }
        i += 1;
    }
    inputs
}
