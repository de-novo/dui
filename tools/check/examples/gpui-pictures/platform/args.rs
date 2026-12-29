//! The options of a comparison with a platform host.
use super::Result;
use std::{ffi::OsString, path::PathBuf};

pub const USAGE: &str = "gpui-pictures platform [--host NAME] [--filter A,B] [--look NAME] \
[--color N] [--pixels N] [--near N] [--scale N] [--json FILE] [--out DIR] [--proofs [FILE]] \
[--seed #RRGGBB] [--tool FILE]";

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub host: String,
    pub filters: Option<Vec<String>>,
    pub look: Option<String>,
    pub color: u8,
    pub pixels: i64,
    pub near: f64,
    pub scale: Option<usize>,
    pub json: Option<PathBuf>,
    pub out: Option<PathBuf>,
    pub tool: Option<PathBuf>,
    pub seed: Option<String>,
    /// Whether to record proofs, and in which file if not the committed one.
    pub proofs: Option<Option<PathBuf>>,
    /// The options that a record of proofs keeps, as they were given.
    pub kept: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            host: "appkit".into(),
            filters: None,
            look: None,
            color: 24,
            pixels: 8,
            near: 2.0,
            scale: None,
            json: None,
            out: None,
            tool: None,
            seed: None,
            proofs: None,
            kept: Vec::new(),
        }
    }
}

pub fn parse(args: &[OsString]) -> Result<Options> {
    let mut options = Options::default();
    let mut kept = Vec::new();
    let mut args = args.iter().peekable();
    let is_option = |arg: &OsString| arg.to_string_lossy().starts_with("--");
    while let Some(arg) = args.next() {
        let key = arg.to_str().ok_or("expected a UTF-8 option")?;
        let value = args.next_if(|arg| !is_option(arg));
        if key == "--proofs" {
            options.proofs = Some(value.map(std::path::absolute).transpose()?);
            continue;
        }
        let value = value.ok_or_else(|| format!("missing value for {key}\n{USAGE}"))?;
        let text = || -> Result<String> {
            let text = value.to_str().ok_or("expected a UTF-8 option")?;
            Ok(text.into())
        };
        let path = || std::path::absolute(value).map(Some);
        match key {
            "--host" => options.host = text()?,
            "--filter" => {
                let parts = text()?;
                let parts = parts.split(',').filter(|part| !part.is_empty());
                options.filters = Some(parts.map(str::to_owned).collect());
            }
            "--look" => options.look = Some(text()?),
            "--color" => options.color = text()?.parse()?,
            "--pixels" => options.pixels = text()?.parse()?,
            "--near" => options.near = text()?.parse()?,
            "--scale" => {
                let scale: usize = text()?.parse()?;
                if scale == 0 {
                    return Err("expected a positive --scale".into());
                }
                options.scale = Some(scale);
            }
            "--json" => options.json = path()?,
            "--out" => options.out = path()?,
            "--tool" => options.tool = path()?,
            "--seed" => options.seed = Some(text()?),
            _ => return Err(format!("unknown option {key}\n{USAGE}").into()),
        }
        if ["--color", "--pixels", "--near", "--scale"].contains(&key) {
            kept.push((key.to_owned(), text()?));
        }
    }
    if !options.near.is_finite() {
        return Err("expected a finite --near".into());
    }
    if options.proofs.is_some() && (options.filters.is_some() || options.look.is_some()) {
        return Err("proofs are recorded from a whole run in the host's own look".into());
    }
    for name in ["--color", "--pixels", "--near", "--scale"] {
        if let Some((_, value)) = kept.iter().rev().find(|(key, _)| key == name) {
            options.kept.extend([name.to_owned(), value.clone()]);
        }
    }
    Ok(options)
}
