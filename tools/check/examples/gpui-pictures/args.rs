use super::{Path, PathBuf, Result};
use std::{env, ffi::OsString};

pub struct Options {
    pub out: PathBuf,
    pub dirs: Option<Vec<PathBuf>>,
    pub filters: Option<Vec<String>>,
    pub line_height: Option<String>,
    pub width: String,
    pub height: String,
    pub tool: PathBuf,
    pub color: u8,
    pub pixels: i64,
    pub json: Option<PathBuf>,
    pub verdicts: Option<PathBuf>,
}

pub const USAGE: &str = "gpui-pictures [--dir DIR,...] [--filter NAME,...] [--width W --height H] \
[--line-height PX] [--color N] [--pixels N] [--json FILE] [--out DIR] [--tool FILE] [--verdicts [FILE]]";

fn text(arg: OsString) -> Result<String> {
    arg.into_string()
        .map_err(|_| "expected a UTF-8 option".into())
}

pub fn parse(repo: &Path, args: impl IntoIterator<Item = OsString>) -> Result<Options> {
    let adapter = repo.join("adapters/render-gpui");
    let cwd = env::current_dir()?;
    let mut options = Options {
        out: adapter.join("target/chrome-pictures"),
        dirs: None,
        filters: None,
        line_height: None,
        width: "390".into(),
        height: "844".into(),
        tool: adapter.join("target/debug/draw-models"),
        color: 24,
        pixels: 8,
        json: None,
        verdicts: None,
    };
    let mut args = args.into_iter().peekable();
    while let Some(option) = args.next() {
        let key = text(option)?;
        if key == "--verdicts" {
            options.verdicts = Some(
                if args
                    .peek()
                    .is_some_and(|s| !s.to_string_lossy().starts_with("--"))
                {
                    cwd.join(args.next().ok_or("missing verdicts file")?)
                } else {
                    adapter.join("fixtures/picture-verdicts.json")
                },
            );
            continue;
        }
        let value = args
            .next()
            .filter(|s| !s.to_string_lossy().starts_with("--"))
            .ok_or_else(|| format!("missing value for {key}\n{USAGE}"))?;
        match key.as_str() {
            "--dir" => options.dirs = Some(text(value)?.split(',').map(|s| cwd.join(s)).collect()),
            "--filter" => {
                options.filters = Some(
                    text(value)?
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect(),
                )
            }
            "--width" | "--height" => {
                let length = text(value)?;
                if length.parse::<u32>()? == 0 {
                    return Err(format!("expected a positive {key}").into());
                }
                if key == "--width" {
                    options.width = length
                } else {
                    options.height = length
                }
            }
            "--line-height" => {
                let length = text(value)?;
                if !length.parse::<f64>()?.is_finite() {
                    return Err("expected a finite line height".into());
                }
                options.line_height = Some(length);
            }
            "--tool" => options.tool = cwd.join(value),
            "--out" => options.out = cwd.join(value),
            "--color" => options.color = text(value)?.parse()?,
            "--pixels" => options.pixels = text(value)?.parse()?,
            "--json" => options.json = Some(cwd.join(value)),
            _ => return Err(format!("unknown option {key}\n{USAGE}").into()),
        }
    }
    if options.verdicts.is_some() && options.line_height.as_deref() != Some("24") {
        return Err("verdicts are recorded with --line-height 24".into());
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_and_optional_verdict_path() -> Result<()> {
        let repo = Path::new("/fixture");
        let options = parse(
            repo,
            ["--verdicts", "--line-height", "24", "--filter", "a,,b"].map(OsString::from),
        )?;
        assert_eq!(
            (options.width.as_str(), options.height.as_str()),
            ("390", "844")
        );
        assert_eq!((options.color, options.pixels), (24, 8));
        assert_eq!(options.filters, Some(vec!["a".into(), "b".into()]));
        assert_eq!(
            options.verdicts,
            Some(repo.join("adapters/render-gpui/fixtures/picture-verdicts.json"))
        );
        Ok(())
    }

    #[test]
    fn bad_values_fail_before_drawing() {
        for args in [
            vec!["--dir"],
            vec!["--tool", "--filter"],
            vec!["--width", "0"],
            vec!["--height", "NaN"],
            vec!["--pixels", "NaN"],
            vec!["--color", "256"],
            vec!["--verdicts", "data.json"],
            vec!["--line-height", "inf"],
        ] {
            assert!(parse(Path::new("/fixture"), args.into_iter().map(OsString::from)).is_err());
        }
    }
}
