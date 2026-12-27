//! Resource APIs on detached elements and in-memory values only.
use crate::{call, construct, get, json_value, record, set};
use js_sys::{Array, Object, global};
use serde_json::{Map, Value, json};
use wasm_bindgen::JsValue;

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    record(
        cases,
        "media.empty-buffered-start",
        detached("video", buffered_start),
    );
    record(
        cases,
        "media.invalid-volume",
        detached("video", invalid_volume),
    );
    record(cases, "file.relative-path", relative_path());
    record(cases, "url.object-lifecycle", object_lifecycle());
    record(cases, "request.inherited-method", inherited_method());
    record(
        cases,
        "canvas.same-width-reset",
        canvas(|c, x| same_width_reset(c, x, false)),
    );
    record(
        cases,
        "canvas.same-width-attribute",
        canvas(|c, x| same_width_reset(c, x, true)),
    );
    record(cases, "canvas.negative-arc", canvas(negative_arc));
    record(cases, "canvas.pixel-readback", canvas(pixel_readback));
}

fn unavailable(api: &str) -> Observation {
    Ok(json!({"unavailable":api}))
}

fn detached(tag: &str, test: impl FnOnce(&JsValue) -> Observation) -> Observation {
    let document = get(&global(), "document")?;
    if !document.is_object() || !get(&document, "createElement")?.is_function() {
        return unavailable("Document.createElement");
    }
    let element = call(&document, "createElement", &[tag.into()])?;
    test(&element)
}

fn buffered_start(video: &JsValue) -> Observation {
    let ranges = get(video, "buffered")?;
    if !ranges.is_object() {
        return unavailable("HTMLMediaElement.buffered");
    }
    if !get(&ranges, "start")?.is_function() {
        return unavailable("TimeRanges.start");
    }
    json_value(&call(&ranges, "start", &[0.into()])?)
}

fn invalid_volume(video: &JsValue) -> Observation {
    if get(video, "volume")?.is_undefined() {
        return unavailable("HTMLMediaElement.volume");
    }
    set(video, "volume", &0.5.into())?;
    let before = get(video, "volume")?;
    let exception = match set(video, "volume", &2.into()) {
        Ok(()) => JsValue::NULL,
        Err(e) => get(&e, "name")?,
    };
    json_value(&Array::of3(&before, &exception, &get(video, "volume")?))
}

fn relative_path() -> Observation {
    if !get(&global(), "File")?.is_function() {
        return unavailable("File");
    }
    let file = construct("File", &[Array::new().into(), "example.txt".into()])?;
    let path = get(&file, "webkitRelativePath")?;
    if path.is_undefined() {
        return unavailable("File.webkitRelativePath");
    }
    json_value(&path)
}

fn object_lifecycle() -> Observation {
    if !get(&global(), "Blob")?.is_function() {
        return unavailable("Blob");
    }
    let url = get(&global(), "URL")?;
    if !url.is_function() || !get(&url, "createObjectURL")?.is_function() {
        return unavailable("URL.createObjectURL");
    }
    if !get(&url, "revokeObjectURL")?.is_function() {
        return unavailable("URL.revokeObjectURL");
    }
    let address = call(&url, "createObjectURL", &[construct("Blob", &[])?])?;
    // Never record the nondeterministic URL or load it.
    let blob_scheme = address.as_string().is_some_and(|s| s.starts_with("blob:"));
    let first = call(&url, "revokeObjectURL", std::slice::from_ref(&address))?;
    let second = call(&url, "revokeObjectURL", &[address])?;
    Ok(json!([
        blob_scheme,
        first.is_undefined(),
        second.is_undefined()
    ]))
}

fn inherited_method() -> Observation {
    if !get(&global(), "Request")?.is_function() {
        return unavailable("Request");
    }
    let prototype = Object::new();
    set(&prototype, "method", &"POST".into())?;
    set(&prototype, "body", &"x".into())?;
    let init = Object::create(&prototype);
    let request = construct("Request", &["https://example.invalid/".into(), init.into()])?;
    let method = get(&request, "method")?;
    if method.is_undefined() {
        return unavailable("Request.method");
    }
    json_value(&method)
}

fn canvas(test: fn(&JsValue, &JsValue) -> Observation) -> Observation {
    detached("canvas", |canvas| {
        if !get(canvas, "getContext")?.is_function() {
            return unavailable("HTMLCanvasElement.getContext");
        }
        let context = call(canvas, "getContext", &["2d".into()])?;
        if !context.is_object() {
            return unavailable("CanvasRenderingContext2D");
        }
        test(canvas, &context)
    })
}

fn same_width_reset(canvas: &JsValue, context: &JsValue, attribute: bool) -> Observation {
    let width = get(canvas, "width")?;
    if width.is_undefined() {
        return unavailable("HTMLCanvasElement.width");
    }
    if get(context, "lineWidth")?.is_undefined() {
        return unavailable("CanvasRenderingContext2D.lineWidth");
    }
    set(context, "lineWidth", &7.into())?;
    let before = get(context, "lineWidth")?;
    if attribute {
        call(canvas, "setAttribute", &["width".into(), width])?;
    } else {
        set(canvas, "width", &width)?;
    }
    json_value(&Array::of2(&before, &get(context, "lineWidth")?))
}

fn negative_arc(_: &JsValue, context: &JsValue) -> Observation {
    if !get(context, "arc")?.is_function() {
        return unavailable("CanvasRenderingContext2D.arc");
    }
    let result = call(
        context,
        "arc",
        &[0.into(), 0.into(), (-1).into(), 0.into(), 1.into()],
    )?;
    Ok(json!({"returnedUndefined":result.is_undefined()}))
}

fn pixel_readback(_: &JsValue, context: &JsValue) -> Observation {
    if !get(context, "fillRect")?.is_function() {
        return unavailable("CanvasRenderingContext2D.fillRect");
    }
    if !get(context, "getImageData")?.is_function() {
        return unavailable("CanvasRenderingContext2D.getImageData");
    }
    if get(context, "fillStyle")?.is_undefined() {
        return unavailable("CanvasRenderingContext2D.fillStyle");
    }
    set(context, "fillStyle", &"#ff0000".into())?;
    let rect = [0.into(), 0.into(), 1.into(), 1.into()];
    call(context, "fillRect", &rect)?;
    let image = call(context, "getImageData", &rect)?;
    if !image.is_object() {
        return unavailable("ImageData");
    }
    let rgba = get(&image, "data")?;
    if !rgba.is_object() {
        return unavailable("ImageData.data");
    }
    json_value(&Array::of4(
        &get(&rgba, "0")?,
        &get(&rgba, "1")?,
        &get(&rgba, "2")?,
        &get(&rgba, "3")?,
    ))
}
