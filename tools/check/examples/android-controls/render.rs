use super::*;
#[derive(Default)]
pub struct Renderer {
    pub tool: Option<PathBuf>,
    pub fonts: Option<PathBuf>,
}
impl Renderer {
    pub fn draw(&self, out: &Path, (w, h, z): Screen, docs: &Docs) -> Result<()> {
        ensure!(!docs.is_empty(), "no drawing jobs");
        fs::create_dir_all(out)?;
        let out = out.canonicalize()?;
        let mut expand = Command::new(root().join("target/debug/examples/expand_controls"));
        let mut jobs = String::new();
        for (name, doc) in docs {
            let file = out.join(format!("{name}.json"));
            exclusive(&file, &serde_json::to_vec(doc)?)?;
            let expanded = out.join(format!("{name}.expanded"));
            expand.arg(file).arg(&expanded);
            jobs.push_str(&format!(
                "{}\t{}\t{w}\t{h}\t{z}\t{z}\n",
                expanded.display(),
                out.join(format!("{name}.png")).display()
            ));
        }
        run(&mut expand)?;
        let path = out.join("jobs.tsv");
        fs::write(&path, jobs)?;
        let tool = self
            .tool
            .clone()
            .unwrap_or_else(|| root().join(GPUI).join("target/debug/draw-models"));
        #[cfg(target_os = "macos")]
        let tool = {
            use std::os::unix::fs::MetadataExt;
            let plain = PathBuf::from(format!("{}-plain", tool.display()));
            let ino = tool.metadata()?.ino();
            if plain.metadata().is_ok_and(|m| m.ino() != ino) {
                fs::remove_file(&plain)?;
            }
            if !plain.exists() {
                fs::hard_link(&tool, &plain)?;
            }
            run(Command::new("defaults")
                .arg("write")
                .arg(plain.file_name().ok_or("missing tool name")?)
                .args(["AppleFontSmoothing", "-int", "0"]))?;
            plain
        };
        let mut cmd = Command::new(tool);
        if let Some(fonts) = &self.fonts {
            cmd.env("DUI_DRAW_FONTS", fonts)
                .env("DUI_DRAW_BOXES", "1")
                .env("DUI_DRAW_FONT_UNITS", "1");
        }
        run(cmd.arg(path))
    }
}

pub fn report(dir: &Path, name: &str) -> Result<V> {
    read(dir.join(format!("{name}.png.json")))
}

pub fn ready(r: &V) -> Result<()> {
    ensure!(
        r.get("error").is_none()
            && ["open", "unresolved", "unrenderable"]
                .iter()
                .all(|k| r[*k] == json!([]))
            && !list(&r["boxes"])?.is_empty()
            && r["fontUnits"].is_object(),
        "incomplete report"
    );
    Ok(())
}

pub fn restored(a: &V, b: &V) -> Result<()> {
    ready(a)?;
    ready(b)?;
    for field in ["boxes", "texts", "fontUnits"] {
        ensure!(a[field] == b[field], "changed {field}");
    }
    Ok(())
}
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}

pub fn image(dir: &Path, name: &str) -> Result<Image> {
    let path = dir.join(format!("{name}.png"));
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?)).read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("oversized PNG")?];
    let info = reader.next_frame(&mut data)?;
    ensure!(info.bit_depth == png::BitDepth::Eight, "expected 8-bit PNG");
    data.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Rgba => data,
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha | png::ColorType::Indexed => {
            return Err("expected RGB or RGBA".into());
        }
    };
    Ok(Image {
        w: info.width as usize,
        h: info.height as usize,
        pixels,
    })
}
impl Image {
    pub fn screen(&self, (w, h, z): Screen) -> Result<()> {
        ensure!(
            (self.w, self.h) == ((w * z) as usize, (h * z) as usize),
            "wrong screen size"
        );
        Ok(())
    }
    pub fn retained(&self, old: &Self) -> Result<()> {
        ensure!(self.w >= old.w && self.h >= old.h, "crop too large");
        for (a, b) in self
            .pixels
            .chunks_exact(self.w * 4)
            .zip(old.pixels.chunks_exact(old.w * 4))
        {
            ensure!(&a[..b.len()] == b, "retained SDK crop changed");
        }
        Ok(())
    }
    pub fn diff(&self, other: &Self) -> Result<usize> {
        ensure!(
            (self.w, self.h) == (other.w, other.h),
            "different dimensions"
        );
        let mut count = 0;
        for (a, b) in self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(other.pixels.as_chunks::<4>().0.iter())
        {
            ensure!(a[3] == 255 && b[3] == 255, "expected opaque windows");
            count += usize::from(a != b);
        }
        Ok(count)
    }
    pub fn same(&self, other: &Self) -> Result<()> {
        ensure!(
            (self.w, self.h) == (other.w, other.h) && self.pixels == other.pixels,
            "different RGBA pixels"
        );
        Ok(())
    }
    // Reject anti-aliasing alone. A channel must escape the other image's
    // three-by-three neighborhood by more than 24 in at least one direction.
    fn outside(&self, index: usize, pixel: &[u8]) -> bool {
        let (x, y) = (index % self.w, index / self.w);
        for (c, v) in pixel.iter().take(3).enumerate() {
            let (mut low, mut high) = (255u8, 0u8);
            for row in y.saturating_sub(1)..=(y + 1).min(self.h - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(self.w - 1) {
                    let channel = self.pixels[(row * self.w + col) * 4 + c];
                    low = low.min(channel);
                    high = high.max(channel);
                }
            }
            if *v < low.saturating_sub(24) || *v > high.saturating_add(24) {
                return true;
            }
        }
        false
    }
    pub fn effect(&self, other: &Self) -> Result<usize> {
        ensure!(
            (self.w, self.h) == (other.w, other.h),
            "different dimensions"
        );
        let n = self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(other.pixels.as_chunks::<4>().0.iter())
            .enumerate()
            .filter(|(i, (a, b))| {
                a[..3] != b[..3] && (self.outside(*i, *b) || other.outside(*i, *a))
            })
            .count();
        ensure!(n > 8, "no visible effect");
        Ok(n)
    }
}
