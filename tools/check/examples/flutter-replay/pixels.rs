use super::*;
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}
pub fn png(path: &Path) -> Result<Image> {
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?)).read_info()?;
    let info = reader.info();
    require!(
        !info.interlaced
            && info.bit_depth == png::BitDepth::Eight
            && info.color_type == png::ColorType::Rgba,
        "expected non-interlaced RGBA8"
    );
    let mut data = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let frame = reader.next_frame(&mut data)?;
    Ok(Image {
        w: frame.width as usize,
        h: frame.height as usize,
        data,
    })
}
impl Image {
    pub fn outside(&self, i: usize, p: &[u8]) -> bool {
        let x = i % self.w;
        let y = i / self.w;
        (0..3).any(|c| {
            let mut lo = 255;
            let mut hi = 0;
            for row in y.saturating_sub(1)..=(y + 1).min(self.h - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(self.w - 1) {
                    let v = self.data[4 * (row * self.w + col) + c];
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            p[c] < lo.saturating_sub(24) || p[c] > hi.saturating_add(24)
        })
    }
    pub fn same(&self, b: &Self) -> Result {
        require!(
            self.w == b.w && self.h == b.h && self.data == b.data,
            "different RGBA pixels"
        );
        Ok(())
    }
    pub fn diff(&self, b: &Self) -> Result<(V, usize)> {
        require!((self.w, self.h) == (b.w, b.h), "the sizes differ");
        let (mut count, mut gt2, mut peak, mut visible) = (0usize, 0usize, 0u8, 0usize);
        for (i, (a, p)) in self
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.data.as_chunks::<4>().0.iter())
            .enumerate()
        {
            require!(a[3] == 255 && p[3] == 255, "expected opaque windows");
            if a == p {
                continue;
            }
            let gap = a[0]
                .abs_diff(p[0])
                .max(a[1].abs_diff(p[1]))
                .max(a[2].abs_diff(p[2]));
            count += 1;
            gt2 += usize::from(gap > 2);
            peak = peak.max(gap);
            visible += usize::from(self.outside(i, p) || b.outside(i, a));
        }
        Ok((json!({"count":count,"gt2":gt2,"peak":peak}), visible))
    }
    pub fn count(&self, b: &Self) -> Result<u64> {
        self.diff(b)?.0["count"]
            .as_u64()
            .ok_or_else(|| "missing count".into())
    }
}
