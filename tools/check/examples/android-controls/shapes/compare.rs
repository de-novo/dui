use super::*;
fn bounds(image: &Image) -> V {
    let (mut left, mut top, mut right, mut bottom) = (image.w, image.h, 0, 0);
    let pixels = image.pixels.as_chunks::<4>().0;
    for (i, p) in pixels.iter().enumerate() {
        if p == &pixels[0] {
            continue;
        }
        let (x, y) = (i % image.w, i / image.w);
        left = left.min(x);
        right = right.max(x + 1);
        top = top.min(y);
        bottom = bottom.max(y + 1);
    }
    if right == 0 {
        V::Null
    } else {
        json!([left, top, right, bottom])
    }
}
pub(super) fn measure(dir: &Path, screen: Screen, renderer: &Renderer) -> Result<Vec<V>> {
    let key = key(screen);
    let sdk = dir.join("sdk").join(&key);
    let out = dir.join("dui").join(&key);
    let mut docs = Docs::new();
    for c in cases() {
        let doc = document(&c, screen)?;
        if c.arm() {
            let off = remove(&doc, c.property, "length:dp");
            let mut auto = off.clone();
            styles(field_mut(&mut auto))?.push(keyword(c.property, "auto"));
            docs.insert(format!("{}_removed", c.name), off);
            docs.insert(format!("{}_auto", c.name), auto);
        }
        docs.insert(c.name, doc);
    }
    renderer.draw(&out, screen, &docs)?;
    let mut rows = vec![];
    for c in cases() {
        let target = image(&sdk, &c.name)?;
        target.screen(screen)?;
        let actual = image(&out, &c.name)?;
        let omitted = format!("{}_omitted", c.kind);
        let other = format!("{}_{}", c.kind, c.other());
        let fallback = image(&sdk, &omitted)?;
        let off = image(&out, &omitted)?;
        let control = |name: &str| -> Result<V> {
            let img = image(&out, name)?;
            Ok(
                json!({"pixels":img.diff(&fallback)?,"issues":issues(&report(&out,name)?)?,"vsOmitted":img.diff(&off)?}),
            )
        };
        let mut row = json!({"key":key,"direct":actual.diff(&target)?,"sdkBounds":bounds(&target),"modelBounds":bounds(&actual),
"sdkEffect":target.diff(&fallback)?,"modelEffect":actual.diff(&off)?,
"alternate":target.diff(&image(&sdk,&other)?)?,"modelAlternate":actual.diff(&image(&out,&other)?)?,
"issues":issues(&report(&out,&c.name)?)?});
        if c.arm() {
            for suffix in ["removed", "auto"] {
                row[suffix] = control(&format!("{}_{suffix}", c.name))?;
            }
        }
        row.as_object_mut()
            .ok_or("invalid row")?
            .append(json!(c).as_object_mut().ok_or("invalid case")?);
        rows.push(row);
    }
    Ok(rows)
}
