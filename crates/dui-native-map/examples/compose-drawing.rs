//! Compare the Compose application's bitmaps with replays of their model commands.
//! Run from the workspace root. --stored prints the conversion with the recorded pixel counts.
#[path = "platforms/bitmaps.rs"]
mod bitmaps;
#[path = "../../../tools/check/examples/motion/host.rs"]
mod host;
use dui_native_map::FactValue as F;
use std::{env, fmt::Write, fs, io::BufReader, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const RECORD: &str = "fixtures/native-drawing/compose-bitmaps.json";

/// DrawnBitmaps.kt accepts solid fills and the two kinds of bitmap used by these cases.
fn replay(out: &mut String, commands: &F) -> Result<()> {
    for c in commands.items() {
        let image = c.at("image");
        let paint = c.at("paint");
        let number = |key: &str| c.at(key).number().ok_or_else(|| format!("missing {key}"));
        match (c.string("op"), image.string("kind")) {
            (Some("image"), Some("asset")) => writeln!(
                out,
                "asset {} {} {}",
                number("x")?,
                number("y")?,
                image.string("asset").ok_or("missing asset")?
            )?,
            (Some("image"), Some("drawing")) => {
                let d = image.at("drawing");
                let w = d.at("width").number().ok_or("missing width")?;
                let h = d.at("height").number().ok_or("missing height")?;
                writeln!(
                    out,
                    "image {} {} {} {} {w} {h} {}",
                    number("x")?,
                    number("y")?,
                    c.at("width").number().unwrap_or(w),
                    c.at("height").number().unwrap_or(h),
                    image.at("pixelsPerUnit").number().unwrap_or(1.)
                )?;
                replay(out, d.at("commands"))?;
                writeln!(out, "end")?;
            }
            (Some("fill"), _)
                if paint.string("blend") == Some("source-over")
                    && paint.at("opacity").number() == Some(1.)
                    && paint.at("source").string("kind") == Some("color") =>
            {
                let color = paint
                    .at("source")
                    .string("color")
                    .and_then(|v| v.strip_prefix('#'))
                    .filter(|v| v.len() == 8 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or("expected #rrggbbaa")?;
                write!(out, "fill {}{}", &color[6..], &color[..6])?;
                for segment in c.at("path").at("segments").items() {
                    let n = |key: &str| {
                        segment
                            .at(key)
                            .number()
                            .ok_or_else(|| format!("missing {key}"))
                    };
                    match segment.string("kind") {
                        Some("move") => write!(out, " M {} {}", n("x")?, n("y")?)?,
                        Some("line") => write!(out, " L {} {}", n("x")?, n("y")?)?,
                        Some("close") => out.push_str(" Z"),
                        Some("arc")
                            if n("rx")? == n("ry")?
                                && n("start")? == 0.
                                && n("end")? == std::f64::consts::TAU =>
                        {
                            write!(out, " O {} {} {}", n("cx")?, n("cy")?, n("rx")?)?
                        }
                        kind => return Err(format!("unsupported replay segment {kind:?}").into()),
                    }
                }
                out.push('\n');
            }
            other => return Err(format!("unsupported replay command {other:?}").into()),
        }
    }
    Ok(())
}

fn pixels(file: &Path) -> Result<Vec<u8>> {
    let mut reader = png::Decoder::new(BufReader::new(fs::File::open(file)?)).read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut bytes)?;
    if (info.width, info.height, info.color_type, info.bit_depth)
        != (
            bitmaps::SIZE.width as u32,
            bitmaps::SIZE.height as u32,
            png::ColorType::Rgba,
            png::BitDepth::Eight,
        )
    {
        return Err(format!("unexpected bitmap format in {}", file.display()).into());
    }
    Ok(bytes)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let stored = args == ["--stored"];
    let write = args == ["--write"];
    if !args.is_empty() && !write && !stored {
        return Err("expected --write or --stored".into());
    }
    let root = env::current_dir()?;
    let out = root.join("target/compose-host/bitmaps");
    let mut blocks = String::new();
    let mut cases = bitmaps::converted()?;
    for (name, row) in &cases {
        if !blocks.is_empty() {
            blocks.push('\n')
        }
        writeln!(blocks, "{name}")?;
        replay(&mut blocks, row.at("commands"))?;
    }
    let old: F = if stored {
        serde_json::from_slice(&fs::read(RECORD)?)?
    } else {
        F::Null
    };
    let source = if stored {
        old.string("source")
            .ok_or("missing recording source")?
            .to_owned()
    } else {
        fs::create_dir_all(&out)?;
        let file = out.join("commands.txt");
        fs::write(&file, blocks)?;
        let host = host::compose(&root, "DrawnBitmapsKt", &[&file, &out])?;
        format!("{host}, DrawnBitmapsKt")
    };
    for (name, row) in &mut cases {
        let count = if stored {
            old.at("cases")
                .at(name)
                .at("differentPixels")
                .number()
                .ok_or("missing pixel count")? as usize
        } else {
            let own = pixels(&out.join(format!("{name}-own.png")))?;
            let replayed = pixels(&out.join(format!("{name}-replayed.png")))?;
            let (own, own_tail) = own.as_chunks::<4>();
            let (replayed, replayed_tail) = replayed.as_chunks::<4>();
            if !own_tail.is_empty() || !replayed_tail.is_empty() || own.len() != replayed.len() {
                return Err(format!("{name}: incomplete or mismatched RGBA buffers").into());
            }
            let count = own.iter().zip(replayed).filter(|(a, b)| a != b).count();
            println!("{name}: {count} pixels differ");
            count
        };
        row.put("differentPixels", F::numeric(count as f64));
    }
    let document = bitmaps::document(&source, cases)?;
    if stored {
        print!("{document}")
    } else if write {
        fs::create_dir_all("fixtures/native-drawing")?;
        fs::write(RECORD, document)?;
    }
    Ok(())
}
