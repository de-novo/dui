//! Offline build measurements and evidence for the opt-in viewer gates.
use super::{Result, Value, json};
use flate2::{Compression, read::GzEncoder};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn bundle(dist: &Path) -> Result<Value> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dist)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Ok(name) = entry.file_name().into_string()
        {
            files.push(name);
        }
    }
    let unique = |prefix: &str, suffix: &str| -> Result<&str> {
        let mut matches = files
            .iter()
            .filter(|s| s.starts_with(prefix) && s.ends_with(suffix));
        let name = matches
            .next()
            .ok_or_else(|| format!("missing {prefix}*{suffix} in {}", dist.display()))?;
        if matches.next().is_some() {
            return Err(format!("ambiguous {prefix}*{suffix} in {}", dist.display()).into());
        }
        Ok(name)
    };
    let measure = |name: &str| -> Result<Value> {
        let path = dist.join(name);
        let input = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let raw = input.metadata()?.len();
        let mut encoder = GzEncoder::new(input, Compression::best());
        let gzip = io::copy(&mut encoder, &mut io::sink())?;
        Ok(json!({"file":name,"raw":raw,"gzip":gzip}))
    };
    Ok(json!({
        "wasm": measure(unique("",".wasm")?)?,
        "js": measure(unique("dui-render-gpui-web",".js")?)?,
        "bridge": measure("bridge.js")?,
        "html": measure("index.html")?,
    }))
}

type Frame = (u32, String, PathBuf);
const SIZES: [(u32, u32); 2] = [(1440, 920), (390, 844)];

fn validate(viewports: &[Value], frames: &[Frame]) -> Result<()> {
    let names = [
        "ime-composing",
        "static-compare",
        "theme-",
        "live-compare",
        "live-comment",
        "live-reload",
    ];
    if viewports.len() != SIZES.len() || frames.len() != SIZES.len() * names.len() {
        return Err("expected desktop and mobile with six frames each".into());
    }
    for ((width, height), (viewport, group)) in SIZES
        .into_iter()
        .zip(viewports.iter().zip(frames.chunks_exact(names.len())))
    {
        if viewport["width"] != width || viewport["height"] != height {
            return Err(format!("expected viewport {width}x{height}").into());
        }
        for ((w, name, _), expected) in group.iter().zip(names) {
            let valid = if expected == "theme-" {
                name.starts_with(expected) && name.len() > expected.len()
            } else {
                name == expected
            };
            if *w != width || !valid {
                return Err(format!("expected {width}:{expected}, got {w}:{name}").into());
            }
        }
    }
    Ok(())
}

fn run(dir: &Path, program: &str, args: &[&str]) -> Result<String> {
    super::output(Command::new(program).args(args).current_dir(dir))
}

fn video(dir: &Path, frames: &[Frame]) -> Result<()> {
    let mut list = String::new();
    for (i, (_, _, path)) in frames.iter().enumerate() {
        fs::copy(path, dir.join("input.png"))
            .map_err(|e| format!("reading {}: {e}", path.display()))?;
        let file = format!("norm-{i:02}.png");
        run(
            dir,
            "ffmpeg",
            &[
                "-nostdin",
                "-loglevel",
                "error",
                "-f",
                "image2",
                "-c:v",
                "png",
                "-i",
                "input.png",
                "-frames:v",
                "1",
                "-vf",
                "scale=1440:920:force_original_aspect_ratio=decrease,pad=1440:920:(ow-iw)/2:(oh-ih)/2:color=#171717",
                &file,
            ],
        )?;
        list.push_str(&format!("file '{file}'\nduration 1.4\n"));
        // The concat demuxer needs a following timestamp for the final hold.
        if i + 1 == frames.len() {
            list.push_str(&format!("file '{file}'\n"));
        }
    }
    fs::write(dir.join("frames.txt"), list)?;
    run(
        dir,
        "ffmpeg",
        &[
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-safe",
            "1",
            "-i",
            "frames.txt",
            "-vf",
            "fps=15,format=yuv420p",
            "-c:v",
            "libx264",
            "-crf",
            "26",
            "-movflags",
            "+faststart",
            "gpui-gates.mp4",
        ],
    )?;
    if fs::metadata(dir.join("gpui-gates.mp4"))?.len() == 0 {
        return Err("empty gate video".into());
    }
    Ok(())
}

pub(super) fn write(
    out: &Path,
    bundle: Value,
    viewports: Vec<Value>,
    frames: &[Frame],
) -> Result<()> {
    validate(&viewports, frames)?;
    fs::create_dir_all(out)?;
    let temp = tempfile::Builder::new()
        .prefix(".dui-gates-")
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .tempdir_in(out)?;
    let dir = temp.path();
    let _on_interrupt = crate::interrupt::remove_on_interrupt(dir);
    video(dir, frames)?;
    let mut outputs = Vec::new();
    for ((width, height), (_, _, path)) in SIZES
        .into_iter()
        .zip(frames.iter().filter(|(_, name, _)| name == "live-reload"))
    {
        let file = format!("gpui-gates-{width}x{height}.png");
        fs::copy(path, dir.join(&file))?;
        outputs.push(file);
    }
    let labels: Vec<_> = frames
        .iter()
        .map(|(w, name, _)| format!("{w}:{name}"))
        .collect();
    let report = json!({"bundle":bundle,"viewports":viewports,"frames":labels,"environment":{
        "date":run(dir,"date",&["-u","+%Y-%m-%d"])?,
        "platform":format!("{} {} {}",std::env::consts::OS,run(dir,"uname",&["-r"])?,std::env::consts::ARCH),
        "dui":env!("DUI_VERSION"),
    }});
    fs::write(
        dir.join("gates.json"),
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    outputs.extend(["gpui-gates.mp4".to_owned(), "gates.json".to_owned()]);
    for name in outputs {
        fs::rename(dir.join(&name), out.join(&name))?;
    }
    println!(
        "{}",
        json!({"bundle":bundle,"frames":frames.len(),"out":out.display().to_string()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_build_and_rejects_stale_wasm() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for name in [
            "a.wasm",
            "dui-render-gpui-web-abc.js",
            "bridge.js",
            "index.html",
        ] {
            fs::write(dir.path().join(name), [42; 1024])?;
        }
        let result = bundle(dir.path())?;
        assert_eq!(result["js"]["file"], "dui-render-gpui-web-abc.js");
        assert_eq!(result["wasm"]["raw"], 1024);
        assert!(matches!(result["html"]["gzip"].as_u64(), Some(1..1024)));
        fs::write(dir.path().join("b.wasm"), [])?;
        assert!(bundle(dir.path()).is_err());
        Ok(())
    }

    #[test]
    fn requires_both_final_reload_frames() -> Result<()> {
        let views = SIZES.map(|(width, height)| json!({"width":width,"height":height}));
        let mut frames: Vec<_> = SIZES
            .into_iter()
            .flat_map(|(width, _)| {
                [
                    "ime-composing",
                    "static-compare",
                    "theme-dark",
                    "live-compare",
                    "live-comment",
                    "live-reload",
                ]
                .map(|name| (width, name.to_owned(), PathBuf::new()))
            })
            .collect();
        validate(&views, &frames)?;
        frames.swap(5, 11);
        assert!(validate(&views, &frames).is_err());
        frames.pop();
        assert!(validate(&views, &frames).is_err());
        Ok(())
    }
}
